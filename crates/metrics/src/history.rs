//! The HUD and panel use the same monotonic timeline. Only real observations
//! are stored: a 30 s volume sample is never repeated at the 1 s CPU cadence.
use super::History;
use std::{collections::VecDeque, time::Duration};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Metric {
    Cpu,
    Memory,
    Network,
    Pressure,
    Gpu,
    Temperature,
    Fan,
    Disk,
}
use Metric::*;
pub const ALL: [Metric; 8] = [Cpu, Memory, Network, Pressure, Gpu, Temperature, Fan, Disk];
pub const EXTRA: [Metric; 4] = [Gpu, Temperature, Fan, Disk];
impl Metric {
    pub fn name(self) -> &'static str {
        match self {
            Cpu => "CPU",
            Memory => "内存",
            Network => "网络",
            Pressure => "内存压力",
            Gpu => "GPU",
            Temperature => "CPU 温度",
            Fan => "风扇转速",
            Disk => "磁盘空间",
        }
    }
    pub fn enabled(self, mask: u8) -> bool {
        mask & self.bit() != 0
    }
    pub fn bit(self) -> u8 {
        1 << self as u8
    }
    pub fn period(self) -> Duration {
        Duration::from_secs(match self {
            Temperature | Fan => 3,
            Disk => 30,
            _ => 1,
        })
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Issue {
    Unsupported,
    Missing,
    Invalid,
    Denied,
    Timeout,
    Unavailable,
}
impl Issue {
    pub fn label(self) -> &'static str {
        match self {
            Self::Unsupported => "机型未适配",
            Self::Missing => "缺少读数",
            Self::Invalid => "读数异常",
            Self::Denied => "访问受限",
            Self::Timeout => "读取超时",
            Self::Unavailable => "读取失败",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fans {
    pub count: u8,
    pub rpm: [Option<f32>; 10],
}
impl Fans {
    pub fn max(&self) -> Option<f32> {
        self.rpm.iter().flatten().copied().reduce(f32::max)
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reading {
    Gpu {
        percent: f64,
        id: u64,
        field: &'static str,
    },
    Temperature {
        mean: f64,
        max: f32,
        count: usize,
    },
    Fan(Fans),
    Disk {
        total: u64,
        available: u64,
    },
}
pub type Observation = Result<Reading, Issue>;
impl Reading {
    pub fn number(self) -> Option<f64> {
        match self {
            Self::Gpu { percent, .. } => Some(percent),
            Self::Temperature { mean, .. } => Some(mean),
            Self::Fan(f) => f.max().map(f64::from),
            Self::Disk { total, available } => {
                Some(total.checked_sub(available)? as f64 * 100. / total as f64)
                    .filter(|v| v.is_finite())
            }
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Point {
    pub time: Duration,
    pub value: Observation,
}
#[derive(Clone, Default, Debug)]
pub struct Series {
    points: VecDeque<Point>,
    // Closing the panel ends the segment, even for a sub-second absence.
    paused: bool,
    device: Option<(u64, &'static str)>,
}
const WINDOW: Duration = Duration::from_secs(60);
impl Series {
    pub fn len(&self) -> usize {
        self.points.len()
    }
    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }
    fn prune(&mut self, now: Duration) {
        while self
            .points
            .front()
            .is_some_and(|p| now.saturating_sub(p.time) > WINDOW)
        {
            self.points.pop_front();
        }
    }
    fn append(&mut self, p: Point) {
        if self.points.len() == 128 {
            self.points.pop_front();
        }
        self.points.push_back(p);
    }
    pub fn push(&mut self, p: Point) {
        if let Ok(Reading::Gpu { id, field, .. }) = p.value {
            if self.device.is_some_and(|d| d != (id, field)) {
                self.points.clear();
            }
            self.device = Some((id, field));
        }
        self.prune(p.time);
        if self.paused && !self.points.is_empty() {
            self.append(Point {
                time: p.time,
                value: Err(Issue::Missing),
            });
        }
        self.paused = false;
        self.append(p);
    }
    pub fn current(&self) -> Option<Observation> {
        if self.paused {
            None
        } else {
            self.points.back().map(|p| p.value)
        }
    }
    pub fn pause(&mut self) {
        self.paused = true;
    }
}
impl History {
    pub fn series(&self, m: Metric) -> &Series {
        &self.1[m as usize - Gpu as usize]
    }
    pub fn series_mut(&mut self, m: Metric) -> &mut Series {
        &mut self.1[m as usize - Gpu as usize]
    }
    pub fn trim(&mut self, now: Duration) {
        while self
            .0
            .front()
            .is_some_and(|s| now.saturating_sub(s.time) > WINDOW)
        {
            self.0.pop_front();
        }
        for s in &mut self.1 {
            s.prune(now);
        }
    }
    pub fn clear_metric(&mut self, m: Metric) {
        match m {
            Cpu => self.0.iter_mut().for_each(|s| s.cpu = None),
            Memory => self.0.iter_mut().for_each(|s| s.memory = None),
            Network => self.0.iter_mut().for_each(|s| s.net = None),
            Pressure => self.0.iter_mut().for_each(|s| s.pressure = None),
            _ => *self.series_mut(m) = Series::default(),
        }
    }
    pub fn now(&self) -> Duration {
        self.1
            .iter()
            .filter_map(|s| s.points.back().map(|p| p.time))
            .chain(self.0.back().map(|s| s.time))
            .max()
            .unwrap_or_default()
    }
    /// A missing value or an overdue sample splits the polyline.
    pub fn plot(&self, m: Metric, channel: usize) -> Vec<(Duration, Option<f64>)> {
        let mut out = vec![];
        let mut last = None;
        let period = if EXTRA.contains(&m) {
            m.period()
        } else {
            m.period().max(self.2)
        };
        let mut add = |time: Duration, v: Option<f64>| {
            if last.is_some_and(|t| time.saturating_sub(t) > period + Duration::from_millis(750)) {
                out.push((time, None));
            }
            out.push((time, v));
            last = Some(time);
        };
        if EXTRA.contains(&m) {
            for p in &self.series(m).points {
                add(p.time, p.value.ok().and_then(Reading::number));
            }
        } else {
            for s in &self.0 {
                add(
                    s.time,
                    match m {
                        Cpu => s.cpu,
                        Memory => s.memory.map(|v| v.percent()),
                        Network => s.net.and_then(|a| a.get(channel).copied()),
                        Pressure => match s.pressure {
                            Some(1) => Some(1.),
                            Some(2) => Some(2.),
                            Some(4) => Some(3.),
                            _ => None,
                        },
                        _ => None,
                    },
                );
            }
        }
        out
    }
    pub fn peak(&self, m: Metric) -> Option<f64> {
        self.plot(m, 0)
            .iter()
            .filter_map(|(_, v)| *v)
            .reduce(f64::max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Sample;
    fn gpu(id: u64, percent: f64) -> Observation {
        Ok(Reading::Gpu {
            id,
            percent,
            field: "GPU",
        })
    }
    #[test]
    fn endpoints_gaps_and_device_switch() {
        let mut h = History::default();
        let mut put = |n, v| {
            h.series_mut(Gpu).push(Point {
                time: Duration::from_secs(n),
                value: v,
            })
        };
        put(0, gpu(1, 100.));
        put(1, Err(Issue::Missing));
        put(2, gpu(1, 0.));
        put(6, gpu(1, 4.));
        assert_eq!(
            h.plot(Gpu, 0).iter().map(|p| p.1).collect::<Vec<_>>(),
            [Some(100.), None, Some(0.), None, Some(4.)]
        );
        h.series_mut(Gpu).pause();
        assert!(h.series(Gpu).current().is_none());
        h.series_mut(Gpu).push(Point {
            time: Duration::from_secs(7),
            value: gpu(1, 2.),
        });
        assert!(h.plot(Gpu, 0)[5].1.is_none());
        h.trim(Duration::from_secs(61));
        assert_eq!(h.peak(Gpu), Some(4.));
        h.series_mut(Gpu).push(Point {
            time: Duration::from_secs(62),
            value: gpu(2, 1.),
        });
        assert_eq!(h.peak(Gpu), Some(1.));
    }
    #[test]
    fn day_of_multirate_data() {
        let mut h = History::default();
        for sec in 0..=86400 {
            let time = Duration::from_secs(sec);
            h.push(Sample {
                time,
                pressure: Some(1),
                ..Default::default()
            });
            for m in EXTRA {
                if sec % m.period().as_secs() == 0 {
                    h.series_mut(m).push(Point {
                        time,
                        value: Err(Issue::Missing),
                    });
                }
            }
        }
        for (m, n) in [
            (Gpu, 61),
            (Pressure, 61),
            (Temperature, 21),
            (Fan, 21),
            (Disk, 3),
        ] {
            let v = h.plot(m, 0);
            assert_eq!(v.len(), n);
            assert_eq!(v.last().unwrap().0 - v[0].0, WINDOW);
        }
        h.trim(Duration::from_secs(86461));
        assert!(ALL.into_iter().all(|m| h.plot(m, 0).is_empty()));
    }
}
