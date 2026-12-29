//! M0 read-only capability checks. Unsupported sources fail independently.
#[cfg(target_os = "macos")]
mod iokit;
#[cfg(target_os = "macos")]
pub mod probe;
#[cfg(target_os = "macos")]
mod window;
#[cfg(target_os = "macos")]
pub use window::panel_origin;
pub mod counters;
pub mod events;

pub mod pressure;
pub mod sensors;

pub mod displays;

pub mod appearance;
