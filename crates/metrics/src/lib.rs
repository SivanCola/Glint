//! Counter arithmetic uses the real sampling interval, independent of rendering.
mod history;
pub use history::*;
use std::{
    collections::{BTreeMap, VecDeque},
    time::Duration,
};

pub type Cpu = Vec<[u32; 4]>; // user, system, idle, nice
pub type Network = BTreeMap<(u32, String), [u64; 2]>; // index + name, rx and tx
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Memory {
    pub used: u64,
    pub total: u64,
    pub components: [u64; 3],
}
impl Memory {
    pub fn from_pages(total: u64, page: u64, pages: [u64; 3]) -> Option<Self> {
        let used = pages
            .into_iter()
            .try_fold(0_u64, u64::checked_add)?
            .checked_mul(page)?;
        (page > 0 && total > 0 && used <= total).then(|| Self {
            used,
            total,
            components: pages.map(|v| v * page),
        })
    }
    pub fn percent(self) -> f64 {
        100. * self.used as f64 / self.total as f64
    }
}

#[derive(Default)]
pub struct Raw {
    pub cpu: Option<Cpu>,
    pub net: Option<Network>,
    pub memory: Option<Memory>,
    pub pressure: Option<u32>,
}
#[derive(Default, Clone, Debug)]
pub struct Sample {
    pub time: Duration,
    pub cpu: Option<f64>,
    pub net: Option<[f64; 2]>,
    pub memory: Option<Memory>,
    pub pressure: Option<u32>,
}
#[derive(Clone, Default)]
pub struct History(pub VecDeque<Sample>, [Series; 4], pub Duration);
impl History {
    pub fn push(&mut self, s: Sample) {
        self.trim(s.time);
        if self.0.len() >= 64 {
            self.0.pop_front();
        }
        self.0.push_back(s);
    }
}

fn cpu_usage(old: &Cpu, new: &Cpu, dt: f64) -> Option<f64> {
    if old.len() != new.len() || dt <= 0. {
        return None;
    }
    let (mut busy, mut total) = (0u64, 0u64);
    for (a, b) in old.iter().zip(new) {
        for i in 0..4 {
            let ticks = b[i].wrapping_sub(a[i]) as u64;
            // Reject counter resets while permitting a real 32-bit rollover.
            if ticks > (dt * 10000.).ceil() as u64 + 10 {
                return None;
            }
            total += ticks;
            if i != 2 {
                busy += ticks
            }
        }
    }
    (total != 0).then(|| 100. * busy as f64 / total as f64)
}

pub fn physical(name: &str) -> bool {
    name.strip_prefix("en")
        .is_some_and(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()))
}
// Some macOS interfaces expose only the low 32 bits even through if_data64.
// Keep full-width counters intact. Only infer one wrap near the boundary,
// on the same interface, while the opposite direction remains monotonic.
// A link replacement, simultaneous reset or implausible drop needs a new baseline.
fn counter_delta(old: [u64; 2], new: [u64; 2], i: usize) -> Option<u64> {
    if let Some(delta) = new[i].checked_sub(old[i]) {
        return Some(delta);
    }
    const GIB: u64 = 1 << 30;
    if !(3 * GIB..4 * GIB).contains(&old[i]) || new[i] >= GIB || new[1 - i] < old[1 - i] {
        return None;
    }
    Some(4 * GIB - old[i] + new[i])
}
fn traffic(old: &Network, new: &Network, dt: f64) -> Option<[f64; 2]> {
    if dt <= 0. || new.is_empty() || !new.keys().eq(old.keys()) {
        return None;
    }
    let mut sum = [0u64; 2];
    for (key, b) in new {
        let a = old.get(key)?;
        for (i, bytes) in sum.iter_mut().enumerate() {
            *bytes = bytes.checked_add(counter_delta(*a, *b, i)?)?;
        }
    }
    Some(sum.map(|v| v as f64 / dt))
}

#[derive(Default)]
pub struct Sampler {
    previous: Option<(Duration, Raw)>,
}
impl Sampler {
    pub fn reset(&mut self) {
        self.previous = None;
    }
    pub fn sample(&mut self, time: Duration, raw: Raw) -> Sample {
        self.timed_sample(time, raw, 1)
    }
    pub fn timed_sample(&mut self, time: Duration, raw: Raw, interval: u8) -> Sample {
        let mut s = Sample {
            time,
            memory: raw.memory,
            pressure: raw.pressure,
            ..Sample::default()
        };
        if let Some((t, a)) = &self.previous {
            let dt = time.saturating_sub(*t).as_secs_f64();
            if dt > 0. && dt <= 1.5 + f64::from(interval) {
                s.cpu = a
                    .cpu
                    .as_ref()
                    .zip(raw.cpu.as_ref())
                    .and_then(|(x, y)| cpu_usage(x, y, dt));
                s.net = a
                    .net
                    .as_ref()
                    .zip(raw.net.as_ref())
                    .and_then(|(x, y)| traffic(x, y, dt));
            }
        }
        self.previous = Some((time, raw));
        s
    }
}
pub fn rate(value: Option<f64>) -> (String, &'static str) {
    let Some(mut v) = value.filter(|v| v.is_finite() && *v >= 0.) else {
        return ("—".into(), "");
    };
    let units = ["B/s", "KB/s", "MB/s", "GB/s", "TB/s"];
    let mut i = 0;
    while v >= 999.5 && i < units.len() - 1 {
        v /= 1000.;
        i += 1;
    }
    let n = if v >= 99.95 || i == 0 {
        format!("{v:.0}")
    } else {
        format!("{v:.1}")
    };
    (n, units[i])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ticks() {
        let a = vec![[0; 4]; 2];
        assert_eq!(cpu_usage(&a, &vec![[0, 0, 100, 0]; 2], 1.), Some(0.));
        assert_eq!(
            cpu_usage(&a, &vec![[50, 25, 0, 25], [0, 0, 100, 0]], 1.),
            Some(50.)
        );
        assert_eq!(cpu_usage(&a, &vec![[50, 30, 0, 20]; 2], 1.), Some(100.));
        assert_eq!(cpu_usage(&a, &a, 0.), None);
        assert_eq!(
            cpu_usage(&vec![[u32::MAX - 1, 0, 0, 0]], &vec![[1, 0, 3, 0]], 1.),
            Some(50.)
        );
        assert_eq!(
            cpu_usage(&vec![[200, 0, 0, 0]], &vec![[1, 0, 3, 0]], 1.),
            None
        );
    }
    #[test]
    fn pages() {
        for size in [4096, 16384] {
            let m = Memory::from_pages(10 * size, size, [2, 1, 2]).unwrap();
            assert_eq!(m.percent(), 50.);
        }
        assert!(Memory::from_pages(1, 4096, [2, 0, 0]).is_none());
        assert!(Memory::from_pages(1, 1, [u64::MAX, 1, 0]).is_none());
    }
    fn iface(id: u32, n: u64) -> Network {
        Network::from([((id, "en0".into()), [n, n * 2])])
    }
    #[test]
    fn network_deltas() {
        assert_eq!(traffic(&iface(1, 1), &iface(1, 3), 2.), Some([1., 2.]));
        assert_eq!(traffic(&iface(1, 1), &iface(1, 1), 1.), Some([0., 0.]));
        assert_eq!(traffic(&iface(1, 100), &iface(1, 1), 1.), None);
        assert_eq!(traffic(&iface(1, 1), &iface(2, 100), 1.), None);
        for name in ["utun0", "lo0", "awdl0", "bridge0", "vmenet0", "en", "en0:1"] {
            assert!(!physical(name));
        }
        assert!(physical("en10"));
    }
    #[test]
    fn resume() {
        let mut s = Sampler::default();
        for (n, valid) in [
            (0, false),
            (1, true),
            (601, false),
            (602, true),
            (602, false),
        ] {
            let raw = Raw {
                cpu: Some(vec![[n, 0, 0, 0]]),
                net: Some(iface(1, n.into())),
                ..Raw::default()
            };
            let result = s.sample(Duration::from_secs(n.into()), raw);
            assert_eq!(result.net.is_some(), valid);
            assert_eq!(result.cpu.is_some(), valid);
        }
    }
    #[test]
    fn units() {
        assert_eq!(rate(Some(0.)), ("0".into(), "B/s"));
        assert_eq!(rate(Some(999999.)), ("1.0".into(), "MB/s"));
        assert_eq!(rate(Some(79000.)), ("79.0".into(), "KB/s"));
        assert_eq!(rate(None), ("—".into(), ""));
    }
    #[test]
    fn bounded_time() {
        let mut history = History::default();
        for n in 0..86400 {
            history.push(Sample {
                time: Duration::from_secs(n),
                ..Sample::default()
            });
        }
        assert_eq!(history.0.len(), 61);
    }
}
