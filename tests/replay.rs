//! Cross-platform end-to-end tests for the same counters and history as the HUD.
use glint_metrics::{EXTRA, History, Issue, Memory, Metric, Point, Raw, Reading, Sampler};
use std::time::Duration;
fn rows(data: &str) -> impl Iterator<Item = Vec<&str>> {
    data.lines()
        .filter(|s| !s.starts_with('#') && !s.is_empty())
        .map(|s| s.split(',').collect())
}
fn expected(s: &str) -> Option<f64> {
    (s != "-").then(|| s.parse().unwrap())
}
#[test]
fn tick_rate_and_pressure_recovery() {
    let mut sampler = Sampler::default();
    let mut history = History::default();
    for r in rows(include_str!("fixtures/counters.csv")) {
        let raw = Raw {
            cpu: Some(vec![std::array::from_fn(|i| r[1 + i].parse().unwrap())]),
            net: Some(
                [(
                    (1, "en0".into()),
                    [r[5].parse().unwrap(), r[6].parse().unwrap()],
                )]
                .into(),
            ),
            pressure: Some(r[7].parse().unwrap()),
            ..Default::default()
        };
        let sample = sampler.sample(Duration::from_millis(r[0].parse().unwrap()), raw);
        assert_eq!(sample.cpu, expected(r[8]));
        assert_eq!(
            sample.net,
            expected(r[9]).zip(expected(r[10])).map(|(a, b)| [a, b])
        );
        history.push(sample);
        assert_eq!(
            history.plot(Metric::Pressure, 0).last().unwrap().1,
            expected(r[11])
        );
    }
    assert_eq!(history.0.len(), 2);
}

#[test]
fn page_totals_and_display_rounding() {
    for r in rows(include_str!("fixtures/memory.csv")) {
        let input = |i: usize| r[i].parse::<u64>().unwrap();
        let m = Memory::from_pages(input(0), input(1), [input(2), input(3), input(4)]);
        assert_eq!(m.map(|v| v.used), r[5].parse().ok());
        if let Some(m) = m {
            assert_eq!(m.components.iter().sum::<u64>(), m.used);
            assert!((m.percent() - expected(r[6]).unwrap()).abs() <= 0.5);
        }
    }
}

#[test]
fn every_sensor_error_breaks_the_line_and_recovers() {
    use Issue::*;
    for (m, reading) in EXTRA.into_iter().zip([
        Reading::Gpu {
            percent: 50.,
            id: 9,
            field: "Device Utilization %",
        },
        Reading::Temperature {
            mean: 50.,
            max: 54.,
            count: 2,
        },
        Reading::Fan(glint_metrics::Fans {
            count: 1,
            rpm: std::array::from_fn(|i| (i == 0).then_some(50.)),
        }),
        Reading::Disk {
            total: 100,
            available: 50,
        },
    ]) {
        for error in [Unsupported, Missing, Invalid, Denied, Timeout, Unavailable] {
            let mut h = History::default();
            for (i, value) in [Ok(reading), Err(error), Ok(reading)]
                .into_iter()
                .enumerate()
            {
                h.series_mut(m).push(Point {
                    time: m.period() * i as u32,
                    value,
                });
                assert_eq!(h.series(m).current(), Some(value));
            }
            let values: Vec<_> = h.plot(m, 0).into_iter().map(|p| p.1).collect();
            assert_eq!(values, [Some(50.), None, Some(50.)]);
            h.clear_metric(m);
            assert!(h.series(m).is_empty());
        }
    }
}
#[test]
fn day_at_high_cadence_is_bounded() {
    let mut h = History::default();
    for i in 0..=864000 {
        let time = Duration::from_millis(i * 100);
        h.push(glint_metrics::Sample {
            time,
            ..Default::default()
        });
        h.series_mut(Metric::Fan).push(Point {
            time,
            value: Err(Issue::Missing),
        });
    }
    assert_eq!(h.0.len(), 64);
    assert_eq!(h.series(Metric::Fan).len(), 128);
    h.trim(Duration::from_secs(86461));
    assert!(h.0.is_empty() && h.series(Metric::Fan).is_empty());
}
