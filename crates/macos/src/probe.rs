//! One-shot diagnostics. No polling, fan writes or privilege escalation.
use crate::iokit::{self, Smc};
use std::{ffi::CStr, ptr};

unsafe extern "C" {
    fn sysctlbyname(
        name: *const i8,
        old: *mut u8,
        len: *mut usize,
        new: *const u8,
        new_len: usize,
    ) -> i32;
}
pub(crate) fn sysctl<const N: usize>(key: &CStr) -> Result<([u8; N], usize), String> {
    let mut out = [0; N];
    let mut len = N;
    // SAFETY: N writable bytes, NUL-terminated name, no new value supplied.
    let rc = unsafe { sysctlbyname(key.as_ptr(), out.as_mut_ptr(), &mut len, ptr::null(), 0) };
    if rc == 0 && len <= N {
        Ok((out, len))
    } else {
        Err(std::io::Error::last_os_error().to_string())
    }
}

pub(crate) fn pressure_level() -> Result<u32, String> {
    let (bytes, len) = sysctl::<4>(c"kern.memorystatus_vm_pressure_level")?;
    if len != 4 {
        return Err(format!("unexpected pressure size {len}"));
    }
    Ok(u32::from_ne_bytes(bytes))
}

fn pressure() -> Result<String, String> {
    let raw = pressure_level()?;
    let label = match raw {
        1 => "normal",
        2 => "warning",
        4 => "critical",
        _ => "unknown",
    };
    Ok(format!("{label} (raw {raw})"))
}

fn sensors(chip: &str, read: impl Fn([u8; 4]) -> Result<f32, String>) -> Vec<String> {
    let mut lines = Vec::new();
    if chip == "Apple M4 Max" {
        // Candidate keys only. The actual sensor-to-core map is not public.
        for key in [
            b"Te05", b"Te09", b"Te0H", b"Te0S", b"Tp01", b"Tp05", b"Tp09", b"Tp0D", b"Tp0V",
            b"Tp0Y", b"Tp0b", b"Tp0e",
        ] {
            let name = std::str::from_utf8(key).expect("ASCII key");
            lines.push(match read(*key) {
                Ok(v) if (1.0..=130.0).contains(&v) => format!("candidate {name} {v:.2} C"),
                Ok(v) => format!("candidate {name} invalid {v}"),
                Err(e) => format!("candidate {name} unavailable: {e}"),
            });
        }
    } else {
        lines.push("temperature unavailable: no verified chip mapping".into());
    }
    match read(*b"FNum") {
        Ok(0.0) => lines.push("FNum 0 (fanless)".into()),
        Ok(n) if n.fract() == 0. && (1.0..=10.0).contains(&n) => {
            lines.push(format!("FNum {n}"));
            for i in 0..n as u8 {
                lines.push(match read([b'F', b'0' + i, b'A', b'c']) {
                    Ok(v) if (0.0..=30000.).contains(&v) => format!("F{i}Ac {v:.1} RPM"),
                    Ok(v) => format!("F{i}Ac invalid {v}"),
                    Err(e) => format!("F{i}Ac unavailable: {e}"),
                });
            }
        }
        Ok(n) => lines.push(format!("invalid fan count {n}")),
        Err(e) => lines.push(format!("FNum unavailable: {e}")),
    }
    lines
}

pub fn report() -> Vec<String> {
    let chip = sysctl::<128>(c"machdep.cpu.brand_string")
        .map(|(buf, n)| {
            String::from_utf8_lossy(&buf[..n])
                .trim_end_matches('\0')
                .to_owned()
        })
        .unwrap_or_else(|_| "unknown".into());
    let mut lines = vec![
        format!("chip {chip}"),
        match iokit::gpu() {
            Ok((name, v)) => format!("GPU {name} = {v:.1}"),
            Err(e) => format!("GPU unavailable: {e}"),
        },
        match pressure() {
            Ok(value) => format!("memory pressure {value}"),
            Err(e) => format!("memory pressure unavailable: {e}"),
        },
    ];
    match Smc::open() {
        Ok(smc) => lines.extend(sensors(&chip, |key| smc.read(key))),
        Err(e) => lines.push(format!("SMC unavailable: {e}")),
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn denial_stays_local() {
        let result = sensors("Apple M4 Max", |_| Err("permission denied".into()));
        assert_eq!(result.len(), 13);
        assert!(result.iter().all(|s| s.contains("unavailable")));
    }
    #[test]
    fn fanless_and_stopped_are_distinct() {
        let none = sensors("unknown", |_| Ok(0.));
        assert!(none[1].contains("fanless"));
        let stopped = sensors("unknown", |k| Ok(if k == *b"FNum" { 1. } else { 0. }));
        assert_eq!(stopped[2], "F0Ac 0.0 RPM");
    }
}
