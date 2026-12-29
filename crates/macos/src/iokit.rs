//! Read-only hardware access for diagnostics and the live dashboard. Handles are owned
//! locally; even error paths close the connection and release CF/IO objects.
use std::{
    ffi::{CStr, c_void},
    ptr,
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
};

type CF = *const c_void;
#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOServiceMatching(name: *const i8) -> CF;
    fn IOServiceGetMatchingService(port: u32, matching: CF) -> u32;
    fn IORegistryEntryGetRegistryEntryID(entry: u32, id: *mut u64) -> i32;
    fn IOObjectRelease(object: u32) -> i32;
    fn IOServiceOpen(service: u32, task: u32, kind: u32, out: *mut u32) -> i32;
    fn IOServiceClose(port: u32) -> i32;
    fn IOConnectCallStructMethod(
        port: u32,
        method: u32,
        input: *const u8,
        len: usize,
        out: *mut u8,
        out_len: *mut usize,
    ) -> i32;
    fn IORegistryEntryCreateCFProperty(entry: u32, key: CF, allocator: CF, flags: u32) -> CF;
}
#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFStringCreateWithCString(alloc: CF, value: *const i8, enc: u32) -> CF;
    fn CFRelease(obj: CF);
    fn CFGetTypeID(obj: CF) -> usize;
    fn CFDictionaryGetTypeID() -> usize;
    fn CFDictionaryGetValue(dictionary: CF, key: CF) -> CF;
    fn CFNumberGetTypeID() -> usize;
    fn CFNumberGetValue(number: CF, ty: isize, out: *mut f64) -> u8;
}
unsafe extern "C" {
    static mach_task_self_: u32;
}

static CF_LIVE: AtomicUsize = AtomicUsize::new(0);
static IO_LIVE: AtomicUsize = AtomicUsize::new(0);
static SMC_LIVE: AtomicUsize = AtomicUsize::new(0);
pub fn resources() -> [usize; 3] {
    [
        CF_LIVE.load(Relaxed),
        IO_LIVE.load(Relaxed),
        SMC_LIVE.load(Relaxed),
    ]
}

struct Owned(CF);
impl Owned {
    fn new(raw: CF) -> Result<Self, String> {
        if raw.is_null() {
            Err("property unavailable".into())
        } else {
            CF_LIVE.fetch_add(1, Relaxed);
            Ok(Self(raw))
        }
    }
    fn string(s: &CStr) -> Result<Self, String> {
        // SAFETY: valid NUL-terminated bytes; Core Foundation copies the UTF-8 string.
        Self::new(unsafe { CFStringCreateWithCString(ptr::null(), s.as_ptr(), 0x08000100) })
    }
}
impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: one retained non-null Create result per Owned.
        unsafe { CFRelease(self.0) }
        CF_LIVE.fetch_sub(1, Relaxed);
    }
}

struct Service(u32);
impl Service {
    fn first(class: &CStr) -> Result<Self, String> {
        // SAFETY: class is NUL-terminated; GetMatchingService consumes the dictionary.
        let port = unsafe {
            let matching = IOServiceMatching(class.as_ptr());
            if matching.is_null() {
                return Err("IOServiceMatching failed".into());
            }
            IOServiceGetMatchingService(0, matching)
        };
        if port == 0 {
            Err(format!("no matching {:?}", class))
        } else {
            IO_LIVE.fetch_add(1, Relaxed);
            Ok(Self(port))
        }
    }
}
impl Drop for Service {
    fn drop(&mut self) {
        // SAFETY: release our single reference to the matched service.
        unsafe {
            IOObjectRelease(self.0);
            IO_LIVE.fetch_sub(1, Relaxed);
        }
    }
}

pub fn gpu() -> Result<(&'static str, f64), String> {
    gpu_source().map(|(_, name, v)| (name, v))
}
pub fn gpu_source() -> Result<(u64, &'static str, f64), String> {
    let service = Service::first(c"IOAccelerator")?;
    let mut id = 0;
    // SAFETY: matching service lives through the call, id is writable.
    if unsafe { IORegistryEntryGetRegistryEntryID(service.0, &mut id) } != 0 {
        return Err("missing GPU ID".into());
    }
    let key = Owned::string(c"PerformanceStatistics")?;
    // SAFETY: service and key outlive the call; result retained by Owned.
    let stats =
        Owned::new(unsafe { IORegistryEntryCreateCFProperty(service.0, key.0, ptr::null(), 0) })?;
    // SAFETY: stats is a non-null retained CF object.
    if unsafe { CFGetTypeID(stats.0) != CFDictionaryGetTypeID() } {
        return Err("unexpected GPU statistics type".into());
    }
    let (field, percent) = utilization(|name| {
        let field = Owned::string(name)?;
        let mut result = 0.0_f64;
        // SAFETY: stats owns the field until after the kCFNumberFloat64Type
        // conversion. Reject a present property of the wrong CF type.
        unsafe {
            let value = CFDictionaryGetValue(stats.0, field.0);
            if value.is_null() {
                Ok(None)
            } else if CFGetTypeID(value) != CFNumberGetTypeID()
                || CFNumberGetValue(value, 6, &mut result) == 0
            {
                Err("invalid GPU field type".into())
            } else {
                #[cfg(feature = "desktop-test")]
                if std::env::var_os("GLINT_M4C_RAW").is_some() {
                    println!("GPU {} {result}", crate::counters::now().as_nanos());
                }
                Ok(Some(result))
            }
        }
    })?;
    Ok((id, field, percent))
}

fn utilization(
    lookup: impl Fn(&'static CStr) -> Result<Option<f64>, String>,
) -> Result<(&'static str, f64), String> {
    let mut error = "missing GPU utilization".to_string();
    for name in [c"Device Utilization %", c"GPU Activity(%)"] {
        match lookup(name) {
            Ok(Some(v)) if (0.0..=100.).contains(&v) => {
                return Ok((name.to_str().expect("ASCII field"), v));
            }
            Ok(Some(_)) => error = "invalid GPU range".into(),
            Err(e) => error = e,
            Ok(None) => {}
        }
    }
    Err(error)
}

pub struct Smc(u32);
impl Drop for Smc {
    fn drop(&mut self) {
        // SAFETY: the connection is created only on success and never cloned.
        unsafe {
            IOServiceClose(self.0);
            SMC_LIVE.fetch_sub(1, Relaxed);
        }
    }
}

// AppleSMC user-client layout. Explicit padding keeps every input byte initialized.
#[derive(Default)]
#[repr(C)]
struct Packet {
    key: u32,
    reserved: [u8; 24],
    size: u32,
    kind: u32,
    attributes: [u8; 4],
    result: u8,
    status: u8,
    operation: u8,
    padding: [u8; 5],
    data: [u8; 32],
}
const _: () = assert!(
    size_of::<Packet>() == 80
        && std::mem::offset_of!(Packet, operation) == 42
        && std::mem::offset_of!(Packet, data) == 48
);

impl Smc {
    pub fn open() -> Result<Self, String> {
        let service = Service::first(c"AppleSMC")?;
        let mut port = 0;
        // SAFETY: owned, valid service, current task and writable output port.
        let result = unsafe { IOServiceOpen(service.0, mach_task_self_, 0, &mut port) };
        if result != 0 || port == 0 {
            Err(format!("IOServiceOpen {result:#x}"))
        } else {
            SMC_LIVE.fetch_add(1, Relaxed);
            Ok(Self(port))
        }
    }
    fn request(&self, key: [u8; 4], size: Option<u32>) -> Result<Packet, String> {
        let input = Packet {
            key: u32::from_be_bytes(key),
            size: size.unwrap_or(0),
            operation: if size.is_some() { 5 } else { 9 },
            ..Packet::default()
        };
        let mut reply = Packet::default();
        let mut len = size_of::<Packet>();
        // SAFETY: both buffers are fixed-layout 80-byte packets. The only
        // operations are read-key-info (9) and read-bytes (5), selector 2.
        let kr = unsafe {
            IOConnectCallStructMethod(
                self.0,
                2,
                (&raw const input).cast(),
                len,
                (&raw mut reply).cast(),
                &mut len,
            )
        };
        if kr != 0 || len != size_of::<Packet>() || reply.result != 0 {
            return Err(format!(
                "SMC op {} kernel={kr:#x} result={:#x} bytes={len}",
                input.operation, reply.result
            ));
        }
        Ok(reply)
    }
    pub fn read(&self, key: [u8; 4]) -> Result<f32, String> {
        let meta = self.request(key, None)?;
        if !(1..=32).contains(&meta.size) {
            return Err(format!("invalid width {}", meta.size));
        }
        let reply = self.request(key, Some(meta.size))?;
        decode(meta.kind.to_be_bytes(), &reply.data[..meta.size as usize])
    }
}

fn decode(kind: [u8; 4], bytes: &[u8]) -> Result<f32, String> {
    let v = match (&kind, bytes) {
        (b"flt ", [a, b, c, d]) => f32::from_le_bytes([*a, *b, *c, *d]),
        (b"ui8 ", [v]) => *v as f32,
        (b"fpe2", [a, b]) => u16::from_be_bytes([*a, *b]) as f32 / 4.,
        (b"sp78", [a, b]) => i16::from_be_bytes([*a, *b]) as f32 / 256.,
        _ => {
            return Err(format!(
                "unexpected format {:?} width {}",
                String::from_utf8_lossy(&kind),
                bytes.len()
            ));
        }
    };
    if v.is_finite() {
        Ok(v)
    } else {
        Err("non-finite value".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gpu_fields() {
        assert!(utilization(|_| Ok(None)).is_err());
        assert!(utilization(|_| Err("invalid GPU field type".into())).is_err());
        for v in [f64::NAN, 101., -1.] {
            assert!(utilization(|_| Ok(Some(v))).is_err());
        }
        for v in [0., 100.] {
            assert_eq!(
                utilization(|_| Ok(Some(v))).unwrap(),
                ("Device Utilization %", v)
            );
            assert_eq!(
                utilization(|k| Ok((k == c"GPU Activity(%)").then_some(v))).unwrap(),
                ("GPU Activity(%)", v)
            );
        }
    }
    #[test]
    fn sensor_formats() {
        assert_eq!(decode(*b"flt ", &48.5_f32.to_le_bytes()), Ok(48.5));
        assert_eq!(decode(*b"sp78", &[42, 128]), Ok(42.5));
        assert_eq!(decode(*b"fpe2", &[0x1f, 0x40]), Ok(2000.));
        assert_eq!(decode(*b"ui8 ", &[0]), Ok(0.));
    }
    #[test]
    fn reject_malformed_data() {
        assert!(decode(*b"flt ", &[1, 2]).is_err());
        assert!(decode(*b"flt ", &f32::NAN.to_le_bytes()).is_err());
        assert!(decode(*b"????", &[3]).is_err());
    }
}

#[cfg(test)]
#[test]
fn fixed_gpu_matches_primary_driver_field() {
    for row in include_str!("../../../tests/fixtures/sensors.csv")
        .lines()
        .filter(|s| !s.starts_with('#'))
    {
        let percent: f64 = row.split(',').next().unwrap().parse().unwrap();
        assert_eq!(
            utilization(|key| Ok(Some(if key == c"Device Utilization %" {
                percent
            } else {
                13.
            })))
            .unwrap(),
            ("Device Utilization %", percent)
        );
    }
}
