//! On macOS the overlay renderer requires Metal. A transparent click-through
//! Rune window supports CpuFirst::Only and presents through Core Animation.
use crate::panel::{self, Panel};
use rune::{Cx, El, WindowOptions};
use std::sync::atomic::{AtomicBool, Ordering};

static IS_CPU: AtomicBool = AtomicBool::new(false);

pub fn view(state: &Panel, cx: &mut Cx<Panel>) -> El {
    IS_CPU.store(cx.renderer_kind().is_cpu(), Ordering::Relaxed);
    panel::view(state, cx)
}

pub fn backend() -> &'static str {
    if IS_CPU.load(Ordering::Relaxed) {
        "Cpu"
    } else {
        "Gpu"
    }
}

pub fn options() -> WindowOptions {
    WindowOptions::default()
        .visible(false)
        .borderless(true)
        .transparent(true)
        .always_on_top(true)
        .click_through(true)
        .resizable(false)
        .min_size((0., 0.))
        .macos(|m| m.shadow(false).level(25))
}
