//! Only the validation build accepts in-process commands from tools/m3/input.m.
use glint_macos::{counters, sensors};
use glint_metrics::{EXTRA, History, Issue, Metric, Observation, Sample};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

static DENIED: AtomicBool = AtomicBool::new(false);
pub fn read(m: Metric) -> Observation {
    if DENIED.load(Relaxed) {
        Err(Issue::Denied)
    } else {
        sensors::read(m)
    }
}
unsafe extern "C" {
    fn mon_test_ports() -> i32;
}

#[derive(Default)]
pub struct Run {
    pub frozen: bool,
    pub all: bool,
    pub offline: bool,
    pub samples: u64,
    pub failures: u64,
    pub recovered: u64,
    pub reads: u64,
    pub suspended: u8,
    pub fast: bool,
}
impl Run {
    pub fn command(&mut self, code: u8) {
        match code {
            1 => self.frozen = true,
            2 => self.all = true,
            3 | 4 => DENIED.store(code == 3, Relaxed),
            5 | 6 => self.offline = code == 5,
            7 => self.fast = true,
            _ => {}
        }
    }
    pub fn tick(&mut self, s: &Sample) {
        self.samples += 1;
        if self.fast {
            let (bytes, total, [a, b, c]) = s
                .memory
                .map(|v| (v.used, v.total, v.components))
                .unwrap_or_default();
            let [down, up] = s.net.unwrap_or([-1.; 2]);
            println!(
                "DATA {} {} {} {} {} {bytes} {total} {a} {b} {c} {}",
                s.time.as_nanos(),
                s.cpu.unwrap_or(-1.),
                s.memory.map_or(-1., |m| m.percent()),
                down,
                up,
                s.pressure.unwrap_or_default()
            );
        }
    }
    pub fn measured(&mut self, m: Metric, p: glint_metrics::Point) {
        self.reads += 1;
        if p.value == Err(Issue::Denied) {
            self.failures += 1;
        }
        if self.failures > 0 && p.value.is_ok() {
            self.recovered += 1;
        }
        if self.fast {
            println!("EXTRA {} {m:?} {:?}", p.time.as_nanos(), p.value);
        }
    }
    pub fn report(&self, h: &History, draws: u64, mask: u8, visible: bool) {
        // SAFETY: the diagnostic helper examines its own ports and returns a count.
        let ports = unsafe { mon_test_ports() };
        let longest = EXTRA
            .map(|m| h.series(m).len())
            .into_iter()
            .max()
            .unwrap_or_default();
        let [cf, io, smc, watch] = sensors::resources();
        let cpu = h.0.back().is_some_and(|s| s.cpu.is_some());
        let net = h.0.back().is_some_and(|s| s.net.is_some());
        println!(
            "STATE {} {draws} {} {} {} {} {} {ports} {cf} {io} {smc} {watch} {mask} {} {longest} {} {} {} {} {}",
            counters::now().as_nanos(),
            self.samples,
            self.reads,
            self.failures,
            self.recovered,
            self.suspended,
            h.0.len(),
            u8::from(visible),
            u8::from(cpu),
            u8::from(net),
            u8::from(self.frozen),
            u8::from(self.all)
        );
    }
}
