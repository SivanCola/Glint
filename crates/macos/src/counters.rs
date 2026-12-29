use glint_metrics::{Memory, Network, Raw, physical};
use std::{ffi::CStr, time::Duration};

unsafe extern "C" {
    fn mon_time() -> u64;
    fn mon_pages(out: *mut u64) -> i32;
    fn mon_ticks(out: *mut [u32; 4], count: u32) -> u32;
    fn mon_network(
        callback: extern "C" fn(*mut std::ffi::c_void, u32, *const i8, u64, u64),
        context: *mut std::ffi::c_void,
    ) -> i32;
}
pub fn now() -> Duration {
    // SAFETY: Darwin continuous monotonic clock includes sleep.
    Duration::from_nanos(unsafe { mon_time() })
}
extern "C" fn append(map: *mut std::ffi::c_void, id: u32, name: *const i8, down: u64, up: u64) {
    // SAFETY: the synchronous callback receives a terminated if_indextoname buffer.
    if let Ok(name) = unsafe { CStr::from_ptr(name) }.to_str()
        && physical(name)
    {
        // SAFETY: caller passes a unique pointer to a live Network for this callback.
        let map = unsafe { &mut *map.cast::<Network>() };
        map.insert((id, name.to_string()), [down, up]);
    }
}
pub fn read(mask: u8, pressure: Option<u32>) -> Raw {
    use glint_metrics::Metric;
    let mut pages = [0_u64; 5];
    let mut ticks = [[0u32; 4]; 256];
    let mut net = Network::new();
    // SAFETY: storage is sized for five counters and at most 256 CPU records.
    // The callback runs synchronously on this thread and keeps no references.
    let (count, vm, network) = unsafe {
        (
            if Metric::Cpu.enabled(mask) {
                mon_ticks(ticks.as_mut_ptr(), ticks.len() as u32)
            } else {
                0
            },
            if Metric::Memory.enabled(mask) {
                mon_pages(pages.as_mut_ptr())
            } else {
                0
            },
            if Metric::Network.enabled(mask) {
                mon_network(append, (&raw mut net).cast())
            } else {
                0
            },
        )
    };
    let [total, size, a, w, c] = pages;
    #[cfg(feature = "desktop-test")]
    if std::env::var_os("GLINT_M4C_RAW").is_some() {
        println!("PAGES {} {total} {size} {a} {w} {c}", now().as_nanos());
    }
    Raw {
        cpu: (count > 0).then(|| ticks[..count as usize].to_vec()),
        memory: if vm == 1 {
            Memory::from_pages(total, size, [a, w, c])
        } else {
            None
        },
        net: (network == 1).then_some(net),
        pressure,
    }
}

pub fn interfaces() -> Vec<u32> {
    let net = read(glint_metrics::Metric::Network.bit(), None)
        .net
        .unwrap_or_default();
    let mut names = net
        .keys()
        .filter_map(|(_, name)| name.strip_prefix("en")?.parse::<u32>().ok()?.checked_add(1))
        .collect::<Vec<_>>();
    names.sort_unstable();
    names.dedup();
    names
}
pub fn selected(mask: u8, pressure: Option<u32>, interface: u32) -> Raw {
    let mut raw = read(mask, pressure);
    if interface > 0
        && let Some(map) = &mut raw.net
    {
        let name = format!("en{}", interface - 1);
        map.retain(|(_, key), _| *key == name);
    }
    raw
}
