//! A single worker per source, at most one request in flight. IOKit calls
//! cannot be forcibly interrupted. After a deadline, discard the reply
//! and never spawn a replacement behind a blocked call.
use glint_macos::{counters, events::Event, pressure, sensors};
use glint_metrics::{EXTRA, History, Issue, Metric, Observation, Point};
use std::{
    sync::mpsc::{self, Sender, SyncSender},
    time::Duration,
};
const LIMIT: Duration = Duration::from_millis(1500);

#[derive(Default)]
struct Slot {
    worker: Option<SyncSender<u64>>,
    enabled: bool,
    next: Duration,
    serial: u64,
    pending: Option<(u64, Duration)>,
    failures: u32,
}
impl Slot {
    fn accept(&mut self, token: u64, p: Point) -> Option<Point> {
        let (id, start) = self.pending?;
        if token != id {
            return None;
        }
        self.pending = None;
        if !self.enabled || token != self.serial {
            return None;
        }
        let mut p = p;
        if p.time > start + LIMIT {
            p.value = Err(Issue::Timeout);
        }
        if p.value.is_err() {
            self.failures = (self.failures + 1).min(5);
            self.next = self
                .next
                .max(p.time + Duration::from_secs(1 << self.failures));
        } else {
            self.failures = 0;
        }
        Some(p)
    }
    fn update(
        &mut self,
        m: Metric,
        enabled: bool,
        now: Duration,
        h: &mut History,
        tx: &Sender<Event>,
        read: fn(Metric) -> Observation,
    ) {
        if self.enabled != enabled {
            self.enabled = enabled;
            self.serial += 1;
            self.failures = 0;
            self.next = now;
            h.series_mut(m).pause();
        }
        if !enabled {
            return;
        }
        if let Some((_, start)) = self.pending {
            if now >= start + LIMIT
                && (self.pending.is_some_and(|(id, _)| id == self.serial)
                    || !matches!(h.series(m).current(), Some(Err(Issue::Timeout))))
            {
                self.serial += 1;
                h.series_mut(m).push(Point {
                    time: now,
                    value: Err(Issue::Timeout),
                });
            }
            return;
        }
        if now < self.next {
            return;
        }
        if self.worker.is_none() {
            let (sender, rx) = mpsc::sync_channel(1);
            let tx = tx.clone();
            if std::thread::Builder::new()
                .name(format!("sensor-{m:?}"))
                .spawn(move || {
                    while let Ok(id) = rx.recv() {
                        let value = read(m);
                        let point = Point {
                            time: counters::now(),
                            value,
                        };
                        if tx.send(Event::Measured(m, id, point)).is_err() {
                            break;
                        }
                    }
                })
                .is_ok()
            {
                self.worker = Some(sender);
            }
        }
        self.serial += 1;
        self.next += m.period();
        if self.next <= now {
            self.next = now + m.period();
        }
        if self
            .worker
            .as_ref()
            .is_some_and(|s| s.try_send(self.serial).is_ok())
        {
            self.pending = Some((self.serial, now));
        } else {
            self.worker = None;
            h.series_mut(m).push(Point {
                time: now,
                value: Err(Issue::Unavailable),
            });
        }
    }
}

pub struct Sources {
    tx: Sender<Event>,
    slots: [Slot; 4],
    watch: Option<pressure::Watch>,
    active: u8,
    pub resident: u8,
    read: fn(Metric) -> Observation,
}
impl Sources {
    pub fn new(tx: Sender<Event>) -> Self {
        Self {
            tx,
            slots: Default::default(),
            watch: None,
            active: 0,
            resident: 0,
            #[cfg(not(feature = "validation"))]
            read: sensors::read,
            #[cfg(feature = "validation")]
            read: crate::validation::read,
        }
    }
    #[cfg(feature = "validation")]
    pub fn active(&self) -> u8 {
        self.active
    }
    pub fn pressure(&self) -> Option<u32> {
        self.watch.as_ref().and_then(pressure::Watch::level)
    }
    pub fn sync(
        &mut self,
        h: &mut History,
        mask: u8,
        detail: bool,
        log: bool,
        until_tick: Duration,
    ) {
        let now = counters::now();
        let watch = Metric::Pressure.enabled(mask);
        if watch != self.watch.is_some() {
            self.watch = watch.then(pressure::Watch::start);
        }
        let mut active = mask;
        for (slot, m) in self.slots.iter_mut().zip(EXTRA) {
            if !detail && !m.enabled(self.resident) {
                active &= !m.bit();
            }
            let opening = !slot.enabled && m.enabled(active);
            slot.update(m, m.enabled(active), now, h, &self.tx, self.read);
            if opening && slot.pending.is_some_and(|(id, _)| id == slot.serial) {
                // Read immediately on open, then phase-lock to the nearest HUD
                // tick. Independent I/O still runs on separate workers.
                let period = Duration::from_secs(1);
                slot.next = now + m.period() + until_tick.min(period);
                if until_tick > period / 2 {
                    slot.next -= period;
                }
            }
        }
        if self.active != active {
            if log {
                eprintln!(
                    "sources mask={active:02x} cf/io/smc/pressure={:?}",
                    sensors::resources()
                );
            }
            self.active = active;
        }
    }
    pub fn received(&mut self, h: &mut History, m: Metric, id: u64, p: Point) {
        let Some(idx) = EXTRA.iter().position(|&k| k == m) else {
            return;
        };
        if let Some(point) = self.slots[idx].accept(id, p) {
            h.trim(point.time);
            h.series_mut(m).push(point);
        }
    }
    pub fn delay(&self, base: Duration) -> Duration {
        let now = counters::now();
        self.slots
            .iter()
            .filter(|s| s.enabled)
            .filter_map(|s| {
                if let Some((id, start)) = s.pending {
                    (id == s.serial).then_some(start + LIMIT)
                } else {
                    Some(s.next)
                }
            })
            .map(|d| d.saturating_sub(now))
            .fold(base, Duration::min)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glint_metrics::{Metric::*, Reading};
    #[test]
    fn late_sample_and_reopen_are_isolated() {
        let mut slot = Slot {
            enabled: true,
            serial: 2,
            pending: Some((2, Duration::ZERO)),
            ..Default::default()
        };
        let p = Point {
            time: LIMIT + Duration::from_millis(1),
            value: Err(Issue::Missing),
        };
        assert_eq!(slot.accept(2, p).unwrap().value, Err(Issue::Timeout));
        slot.pending = Some((4, LIMIT));
        slot.serial = 6;
        assert!(slot.accept(4, p).is_none());
        assert!(slot.pending.is_none());
    }
    #[test]
    fn blocked_fan_does_not_block_other_sources() {
        let (tx, rx) = mpsc::channel();
        let mut pool = Sources::new(tx);
        pool.read = |m| {
            if m == Fan {
                std::thread::sleep(Duration::from_millis(1800));
            }
            Ok(Reading::Gpu {
                id: 1,
                field: "test",
                percent: 45.,
            })
        };
        let mut h = History::default();
        let mask = Fan.bit() | Gpu.bit();
        pool.sync(&mut h, mask, false, false, Duration::ZERO);
        assert!(pool.slots.iter().all(|s| s.worker.is_none()));
        pool.sync(&mut h, mask, true, false, Duration::ZERO);
        for _ in 0..2 {
            let Event::Measured(m, id, p) = rx.recv_timeout(Duration::from_secs(1)).unwrap() else {
                panic!()
            };
            assert_eq!(m, Gpu);
            pool.received(&mut h, m, id, p);
            let core = counters::read(Cpu.bit() | Network.bit(), None);
            assert!(core.cpu.is_some() && core.net.is_some() && core.memory.is_none());
            if h.plot(Gpu, 0).len() == 1 {
                std::thread::sleep(Duration::from_millis(1010));
                pool.sync(&mut h, mask, true, false, Duration::ZERO);
            }
        }
        std::thread::sleep(Duration::from_millis(510));
        pool.sync(&mut h, mask, true, false, Duration::ZERO);
        assert_eq!(h.series(Fan).current(), Some(Err(Issue::Timeout)));
        let Event::Measured(Fan, id, p) = rx.recv_timeout(Duration::from_secs(1)).unwrap() else {
            panic!()
        };
        pool.received(&mut h, Fan, id, p);
        assert_eq!(h.series(Fan).current(), Some(Err(Issue::Timeout)));
        pool.sync(&mut h, 0, false, false, Duration::ZERO);
        assert!(pool.slots.iter().all(|s| !s.enabled));
    }
}
