//! Read-only resource accounting, run outside the product process.
use monitor_macos::{pressure, sensors};
use monitor_metrics::EXTRA;
fn main() {
    let initial = sensors::resources();
    for i in 1..=50 {
        let w = pressure::Watch::start();
        assert_eq!(pressure::subscriptions(), 1);
        let readings = EXTRA.map(sensors::read);
        if i == 1 || i == 50 {
            println!("cycle {i} pressure {:?} readings {readings:?}", w.level());
        }
        let open = sensors::resources();
        drop(w);
        let closed = sensors::resources();
        println!("{i} open {open:?} closed {closed:?}");
        assert_eq!(open, [0, 0, 0, 1]);
        assert_eq!(closed, initial);
    }
}
