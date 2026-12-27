//! M1 transition fixtures. No system network settings are changed.
use monitor_metrics::{History, Raw, Sampler, physical};
use std::time::Duration;

fn sample(links: &[(&str, u64, u64)]) -> Raw {
    Raw {
        net: Some(
            links
                .iter()
                .enumerate()
                .filter(|(_, (name, _, _))| physical(name))
                .map(|(id, (name, rx, tx))| ((id as u32, name.to_string()), [*rx, *tx]))
                .collect(),
        ),
        cpu: Some(vec![[12, 10, 40, 0]]),
        ..Raw::default()
    }
}

#[test]
fn tunnel_and_virtual_bridges_do_not_duplicate_physical_traffic() {
    let mut samples = Sampler::default();
    let nic = |t: u64| ("en0", 100 * t, 200 * t);
    let offline = sample(&[nic(1), ("lo0", 300, 450)]);
    let on = sample(&[
        nic(2),
        ("lo0", 500, 550),
        ("utun4", 100, 200),
        ("bridge100", 200, 400),
        ("vmenet1", 200, 400),
    ]);
    let off = sample(&[nic(3)]);
    assert_eq!(samples.sample(Duration::ZERO, offline).net, None);
    assert_eq!(
        samples.sample(Duration::from_secs(1), on).net,
        Some([100., 200.])
    );
    assert_eq!(
        samples.sample(Duration::from_secs(2), off).net,
        Some([100., 200.])
    );
}

#[test]
fn both_directions_restart_on_link_change() {
    let mut s = Sampler::default();
    for (t, ports, expected) in [
        (0, vec![("en0", 500, 250)], None),
        (1, vec![("en0", 600, 270), ("en6", 800, 0)], None),
        (
            2,
            vec![("en0", 700, 300), ("en6", 850, 90)],
            Some([150., 120.]),
        ),
        (3, vec![], None),
        (4, vec![("en0", 700, 350)], None),
        (5, vec![("en0", 700, 350)], Some([0., 0.])),
    ] {
        assert_eq!(
            s.sample(Duration::from_secs(t), sample(&ports)).net,
            expected
        );
    }
}

#[test]
fn suspended_and_slow_observers_never_replay_bytes() {
    let mut s = Sampler::default();
    let mut h = History::default();
    for (t, expected) in [
        (0, None),
        (1, Some([10., 0.])),
        (8, None),
        (9, Some([10., 0.])),
        (609, None),
        (610, Some([10., 0.])),
    ] {
        if t == 609 {
            s.reset();
        }
        let reading = s.sample(Duration::from_secs(t), sample(&[("en0", t * 10, 0)]));
        assert_eq!(reading.net, expected);
        h.push(reading);
    }
    assert_eq!(h.0.len(), 2);
}

#[test]
fn missing_cpu_and_interface_have_independent_recovery() {
    let mut s = Sampler::default();
    s.sample(Duration::ZERO, sample(&[("en0", 100, 0)]));
    let one = s.sample(
        Duration::from_secs(1),
        Raw {
            cpu: Some(vec![[112, 10, 40, 0]]),
            ..Raw::default()
        },
    );
    assert_eq!(one.cpu, Some(100.));
    assert!(one.net.is_none());
    let mut next = sample(&[("en0", 420, 0)]);
    next.cpu = None;
    let two = s.sample(Duration::from_secs(2), next);
    assert!(two.net.is_none() && two.cpu.is_none());
    let three = s.sample(Duration::from_secs(3), sample(&[("en0", 440, 0)]));
    assert_eq!(three.net, Some([20., 0.]));
    assert_eq!(three.cpu, None);
}

#[test]
fn measured_macos_wrap_keeps_both_directions() {
    // Three adjacent BSD reference samples during the M4 Max download.
    let rows = [
        (4280190976, 316107776),
        (37291008, 317585408),
        (100455424, 319544320),
    ];
    let mut sampler = Sampler::default();
    let trace: Vec<_> = rows
        .into_iter()
        .enumerate()
        .map(|(i, (rx, tx))| {
            sampler
                .sample(Duration::from_secs(i as u64), sample(&[("en0", rx, tx)]))
                .net
        })
        .collect();
    assert_eq!(
        trace,
        [
            None,
            Some([52_067_328., 1_477_632.]),
            Some([63_164_416., 1_958_912.])
        ]
    );
}

#[test]
fn stable_minute_with_timer_jitter_and_independent_rollovers() {
    // 60 s at 80 MB/s down and 20 MB/s up. Each direction wraps once,
    // at different times. An alternating timer must not bias the rates.
    let mut sampler = Sampler::default();
    let mut totals = [0., 0.];
    for i in 0_u64..=60 {
        let ms = i * 1000 + (i % 2) * 125;
        let rx = (100_000_000 + ms * 80_000) % (1 << 32);
        let tx = (4_000_000_000 + ms * 20_000) % (1 << 32);
        let raw = sample(&[("en0", rx, tx), ("utun4", rx, tx)]);
        let net = sampler.sample(Duration::from_millis(ms), raw).net;
        if i == 0 {
            assert!(net.is_none());
            continue;
        }
        let rates = net.unwrap();
        assert_eq!(rates, [80_000_000., 20_000_000.]);
        let dt = if i % 2 == 1 { 1.125 } else { 0.875 };
        for (bytes, rate) in totals.iter_mut().zip(rates) {
            *bytes += rate * dt;
        }
    }
    assert_eq!(totals, [4_800_000_000., 1_200_000_000.]);
}

#[test]
fn never_truncate_real_64_bit_counters_or_accept_joint_reset() {
    let mut s = Sampler::default();
    let window = [
        (4_200_000_000, 5_000_000_000),
        (4_500_000_000, 5_100_000_000),
        (100, 0),
        (4_200_000_000, 42),
        (12, 2),
    ];
    let values: Vec<_> = window
        .into_iter()
        .enumerate()
        .map(|(i, (rx, tx))| {
            s.sample(Duration::from_secs(i as u64), sample(&[("en0", rx, tx)]))
                .net
        })
        .collect();
    assert_eq!(values[1], Some([300_000_000., 100_000_000.]));
    assert_eq!(values[2], None);
    assert_eq!(values[4], None);
}
