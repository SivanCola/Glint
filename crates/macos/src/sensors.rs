//! Read one source per request. An IOKit connection never crosses requests.
use crate::{
    iokit::{self, Smc},
    probe,
};
use glint_metrics::{Fans, Issue, Metric, Observation, Reading};

unsafe extern "C" {
    fn mon_capacity(out: *mut u64) -> i32;
}
pub fn resources() -> [usize; 4] {
    let [cf, io, smc] = iokit::resources();
    [cf, io, smc, crate::pressure::subscriptions() as usize]
}
fn volume(code: i32, [total, available]: [u64; 2]) -> Observation {
    match code {
        0 if total > 0 && available <= total => Ok(Reading::Disk { total, available }),
        2 => Err(Issue::Denied),
        0 | 3 => Err(Issue::Invalid),
        _ => Err(Issue::Unavailable),
    }
}
// M0 and repeated M2 runs on Mac16,5. Some inactive sensors return near-zero
// sentinels. No assumptions about the sensor-to-core topology.
const M4_MAX: [[u8; 4]; 9] = [
    *b"Te05", *b"Te0S", *b"Tp01", *b"Tp05", *b"Tp09", *b"Tp0D", *b"Tp0Y", *b"Tp0b", *b"Tp0e",
];
fn keys(chip: &str) -> Result<&'static [[u8; 4]], Issue> {
    match chip {
        "Apple M4 Max" => Ok(&M4_MAX),
        _ => Err(Issue::Unsupported),
    }
}
fn temperature(keys: &[[u8; 4]], read: impl Fn([u8; 4]) -> Option<f32>) -> Observation {
    let mut sum = 0.;
    let mut count = 0;
    let mut max = 0_f32;
    for key in keys {
        if let Some(v) = read(*key).filter(|v| (10.0..=125.).contains(v)) {
            sum += f64::from(v);
            count += 1;
            max = max.max(v);
        }
    }
    if count == 0 {
        Err(Issue::Missing)
    } else {
        Ok(Reading::Temperature {
            mean: sum / count as f64,
            max,
            count,
        })
    }
}
fn fans(read: impl Fn([u8; 4]) -> Option<f32>) -> Observation {
    let n = read(*b"FNum").ok_or(Issue::Missing)?;
    if !(0.0..=10.).contains(&n) || n.fract() != 0. {
        return Err(Issue::Invalid);
    }
    let mut fans = Fans {
        count: n as u8,
        rpm: [None; 10],
    };
    for i in 0..fans.count {
        fans.rpm[i as usize] =
            read([b'F', b'0' + i, b'A', b'c']).filter(|v| (0.0..=30000.).contains(v));
    }
    if n > 0. && fans.max().is_none() {
        return Err(Issue::Missing);
    }
    Ok(Reading::Fan(fans))
}
fn open_smc() -> Result<Smc, Issue> {
    Smc::open().map_err(|e| {
        if e.contains("0xe00002e2") || e.contains("0xe00002c1") {
            Issue::Denied
        } else {
            Issue::Unavailable
        }
    })
}
fn sensor(smc: &Smc, key: [u8; 4]) -> Option<f32> {
    let value = smc.read(key).ok();
    #[cfg(feature = "desktop-test")]
    if std::env::var_os("GLINT_M4C_RAW").is_some() {
        println!(
            "SMC {} {} {}",
            crate::counters::now().as_nanos(),
            String::from_utf8_lossy(&key),
            value.unwrap_or(f32::NAN)
        );
    }
    value
}
pub fn read(m: Metric) -> Observation {
    match m {
        Metric::Disk => {
            let mut bytes = [0; 2];
            // SAFETY: native method fills two u64 values synchronously on success.
            let code = unsafe { mon_capacity(bytes.as_mut_ptr()) };
            volume(code, bytes)
        }
        Metric::Gpu => {
            let (id, field, percent) = iokit::gpu_source().map_err(|e| {
                if e.contains("type") || e.contains("invalid") {
                    Issue::Invalid
                } else {
                    Issue::Missing
                }
            })?;
            Ok(Reading::Gpu { id, field, percent })
        }
        Metric::Temperature => {
            let (buf, n) = probe::sysctl::<128>(c"machdep.cpu.brand_string")
                .map_err(|_| Issue::Unsupported)?;
            let list = keys(String::from_utf8_lossy(&buf[..n]).trim_end_matches('\0'))?;
            let smc = open_smc()?;
            temperature(list, |key| sensor(&smc, key))
        }
        Metric::Fan => {
            let smc = open_smc()?;
            fans(|key| sensor(&smc, key))
        }
        _ => Err(Issue::Unsupported),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn disk_boundaries() {
        assert_eq!(volume(0, [0, 0]), Err(Issue::Invalid));
        assert_eq!(volume(2, [1, 0]), Err(Issue::Denied));
        assert_eq!(volume(0, [2, 3]), Err(Issue::Invalid));
        for (free, n) in [(0, 100.), (u64::MAX, 0.)] {
            assert_eq!(volume(0, [u64::MAX, free]).unwrap().number(), Some(n));
        }
    }
    #[test]
    fn temperature_mixed_and_missing() {
        assert_eq!(keys("Apple M4"), Err(Issue::Unsupported));
        let k = keys("Apple M4 Max").unwrap();
        assert_eq!(temperature(k, |_| None), Err(Issue::Missing));
        assert_eq!(
            temperature(k, |key| match &key {
                b"Te05" => Some(54.5),
                b"Tp01" => Some(81.),
                b"Tp05" => Some(f32::NAN),
                b"Tp0D" => Some(1.9),
                b"Tp0Y" => Some(200.),
                _ => None,
            }),
            Ok(Reading::Temperature {
                mean: 67.75,
                max: 81.,
                count: 2
            })
        );
    }
    #[test]
    fn fans_distinguish_missing_stopped_and_absent() {
        let sample = |n, a, b| {
            fans(|key| match &key {
                b"FNum" => Some(n),
                b"F0Ac" => a,
                b"F1Ac" => b,
                _ => None,
            })
        };
        assert!(matches!(
            sample(0., None, None),
            Ok(Reading::Fan(Fans { count: 0, .. }))
        ));
        assert_eq!(sample(1., Some(0.), None).unwrap().number(), Some(0.));
        assert_eq!(
            sample(2., Some(2300.4), Some(2463.)).unwrap().number(),
            Some(2463.)
        );
        assert_eq!(sample(2., Some(2300.), None).unwrap().number(), Some(2300.));
        assert_eq!(sample(2., None, None), Err(Issue::Missing));
        assert_eq!(sample(12., None, None), Err(Issue::Invalid));
    }
}

#[cfg(test)]
#[test]
fn fixed_sensors_match_aggregates_and_display_precision() {
    for row in include_str!("../../../tests/fixtures/sensors.csv")
        .lines()
        .filter(|s| !s.starts_with('#'))
    {
        let cols: Vec<_> = row.split(',').collect();
        let f = |i: usize| cols[i].parse::<f64>().unwrap();
        let list = |i: usize| {
            cols[i]
                .split('/')
                .map(|v| v.parse::<f32>().unwrap())
                .collect::<Vec<_>>()
        };
        let disk = volume(0, [cols[1].parse().unwrap(), cols[2].parse().unwrap()]).unwrap();
        assert_eq!(disk.number(), Some(f(5)));
        let samples = list(3);
        let Reading::Temperature { mean, max, .. } = temperature(&M4_MAX, |key| {
            samples.get(M4_MAX.iter().position(|k| *k == key)?).copied()
        })
        .unwrap() else {
            unreachable!()
        };
        assert_eq!((mean, f64::from(max)), (f(6), f(7)));
        assert!((mean.round() - f(6)).abs() <= 0.5);
        let rpm = list(4);
        let value = fans(|key| {
            if key == *b"FNum" {
                Some(rpm.len() as f32)
            } else {
                rpm.get((key[1] - b'0') as usize).copied()
            }
        })
        .unwrap();
        assert_eq!(value.number().unwrap().round(), f(8));
    }
}
