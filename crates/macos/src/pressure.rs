use std::{
    ffi::c_void,
    ptr::NonNull,
    sync::atomic::{AtomicU32, Ordering},
};
unsafe extern "C" {
    fn mon_watch(callback: extern "C" fn(*mut c_void, u32), context: *mut c_void) -> *mut c_void;
    fn mon_unwatch(handle: *mut c_void);
    fn mon_subscriptions() -> u32;
}
pub fn subscriptions() -> u32 {
    // SAFETY: native atomic load, no pointers.
    unsafe { mon_subscriptions() }
}
pub struct Watch {
    handle: Option<NonNull<c_void>>,
    level: Box<AtomicU32>,
}
extern "C" fn changed(context: *mut c_void, value: u32) {
    // SAFETY: Box allocation stays live until the source cancellation barrier.
    let level = unsafe { &*context.cast::<AtomicU32>() };
    level.store(value, Ordering::Release);
}
impl Watch {
    pub fn start() -> Self {
        let level = Box::new(AtomicU32::new(0));
        // SAFETY: stable address and static callback. Drop drains the queue.
        let handle =
            NonNull::new(unsafe { mon_watch(changed, (&raw const *level).cast_mut().cast()) });
        let initial = crate::probe::pressure_level().unwrap_or_default();
        let _ = level.compare_exchange(0, initial, Ordering::AcqRel, Ordering::Acquire);
        Self { handle, level }
    }
    pub fn level(&self) -> Option<u32> {
        if self.handle.is_none() {
            return crate::probe::pressure_level().ok();
        }
        match self.level.load(Ordering::Acquire) {
            v @ (1 | 2 | 4) => Some(v),
            _ => crate::probe::pressure_level().ok(),
        }
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        if let Some(h) = self.handle.take() {
            // SAFETY: unique retained handle. Called outside its private queue.
            unsafe { mon_unwatch(h.as_ptr()) }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repeated_start_and_cancel() {
        let n = subscriptions();
        for _ in 0..50 {
            let w = Watch::start();
            assert_eq!(subscriptions(), n + 1);
            for v in [1, 2, 4, 1] {
                changed((&raw const *w.level).cast_mut().cast(), v);
                assert_eq!(w.level(), Some(v));
            }
            drop(w);
            assert_eq!(subscriptions(), n);
        }
    }
}
