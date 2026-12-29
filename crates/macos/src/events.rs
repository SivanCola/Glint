//! AppKit event adapter. All window mutations are dispatched to the main queue.
use crate::appearance::{GlassStyle, Material, Palette};
use std::sync::{OnceLock, mpsc::Sender};
#[derive(Clone, Copy, Debug)]
pub enum Event {
    #[doc(hidden)]
    Diagnostic(u8),
    Measured(glint_metrics::Metric, u64, glint_metrics::Point),
    Click(f64, f64),
    Moved(f64, f64),
    Dismiss,
    Fixed,
    ToggleMini,
    Pass,
    Hide,
    Settings,
    Quit,
    Reopen,
    Sleep(u8),
    Wake(u8),
    Resize,
    SystemAppearance,
    MaterialFailure(u32, u8),
    Space,
    ToggleVisible,
    TogglePass,
    Recorded(usize, u32),
    Preview(Preferences),
    Screen(u32),
    FixedHint,
    Detail(f64, f64),
    DetailDown(f64, f64),
    Shortcut,
    Escape,
    More,
    Save(Preferences),
    Cancel,
}
static SENDER: OnceLock<Sender<Event>> = OnceLock::new();
extern "C" fn notify(code: i32, x: f64, y: f64) {
    use Event::*;
    let event = match code {
        1 => Click(x, y),
        2 => Moved(x, y),
        3 => Dismiss,
        4 => Fixed,
        5 => Pass,
        6 => Hide,
        7 => Settings,
        8 => Quit,
        9 => Reopen,
        10 => Sleep(x as u8),
        11 => Wake(x as u8),
        12 => Resize,
        13 => SystemAppearance,
        14 => FixedHint,
        15 => Detail(x, y),
        16 => Shortcut,
        17 => Escape,
        18 => More,
        19 => DetailDown(x, y),
        20 => ToggleMini,
        21 => Space,
        22 => ToggleVisible,
        23 => TogglePass,
        24 => Recorded(x as usize, y as u32),
        #[cfg(feature = "desktop-test")]
        26 => Diagnostic(x as u8),
        25 => MaterialFailure(x as u32, y as u8),
        _ => return,
    };
    if let Some(tx) = SENDER.get() {
        let _ = tx.send(event);
    }
}
unsafe extern "C" {
    fn mon_attach(role: i32, number: i32, callback: extern "C" fn(i32, f64, f64));
    fn mon_apply(x: f64, y: f64, width: f64, height: f64, flags: i32);
    fn mon_detail(active: i32);
    fn mon_preferences();
    fn mon_menu();
    fn mon_light() -> bool;
    fn mon_capabilities() -> u8;
    fn mon_material(region: u32, effect: u8, light: bool);
    fn mon_register_surface(id: u32, region: u32);
    fn mon_keys(keys: *const u32) -> i32;
    fn mon_record(slot: i32);
    fn mon_login(action: i32) -> i32;
    fn mon_mirror(window: u32, x: f64, y: f64, flags: i32);

}
pub fn attach(role: usize, number: u32, sender: Sender<Event>) {
    SENDER.get_or_init(|| sender);
    // SAFETY: Called in the Rune main thread creation callback. notify is static.
    unsafe { mon_attach(role as i32, number as i32, notify) }
}
fn flags(p: &Preferences) -> i32 {
    p.fixed as i32
        | ((p.snap as i32) << 1)
        | ((p.pass as i32) << 2)
        | ((p.spaces as i32) << 3)
        | ((p.full as i32) << 4)
        | ((p.mini as i32) << 5)
        | ((p.level as i32) << 6)
}
pub fn configure((x, y): (f64, f64), p: &Preferences, size: (f32, f32)) {
    // SAFETY: scalar inputs copied into a main-queue operation.
    unsafe { mon_apply(x, y, size.0 as f64, size.1 as f64, flags(p)) }
}
pub fn mirror(id: u32, (x, y): (f64, f64), p: &Preferences) {
    // SAFETY: AppKit resolves the window number on the main queue.
    unsafe { mon_mirror(id, x, y, flags(p)) }
}
pub fn capabilities() -> u8 {
    // SAFETY: synchronously read AppKit capabilities from the controller thread.
    unsafe { mon_capabilities() }
}
pub fn material(region: u32, effect: u8, light: bool) {
    // SAFETY: only scalar state crosses into the main-queue verifier.
    unsafe { mon_material(region, effect, light) }
}
pub fn register_surface(id: u32, region: u32) {
    // SAFETY: invoked on the main thread in Rune's window creation callback.
    unsafe { mon_register_surface(id, region) }
}
pub fn light() -> bool {
    // SAFETY: queries the effective appearance on the main thread.
    unsafe { mon_light() }
}
pub fn bind(keys: [u32; 3]) -> i32 {
    // SAFETY: three packed virtual keys, consumed synchronously.
    unsafe { mon_keys(keys.as_ptr()) }
}
pub fn record(slot: i32) {
    // SAFETY: -1 cancels recording, 0..2 select one of the three actions.
    unsafe { mon_record(slot) }
}
pub fn login(change: Option<bool>) -> i32 {
    // SAFETY: a scalar request to SMAppService. None only reads status.
    unsafe { mon_login(change.map_or(-1, i32::from)) }
}
pub fn detail(active: bool) {
    // SAFETY: the bridge accepts only a boolean and enqueues UI work.
    unsafe { mon_detail(active as i32) }
}
pub fn settings() {
    // SAFETY: no arguments, always dispatched on the main thread.
    unsafe { mon_preferences() }
}
pub fn menu() {
    // SAFETY: no arguments, always dispatched on the main thread.
    unsafe { mon_menu() }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Preferences {
    pub position: Option<(f64, f64)>,
    pub fixed: bool,
    pub snap: bool,
    pub pass: bool,
    pub keys: [u32; 3],
    pub login: bool,
    pub layout: u8,
    pub theme: u8,
    pub palette: Palette,
    pub material: Material,
    pub glass: GlassStyle,
    pub font: u8,
    pub shown: u8,
    pub order: [u8; 7],
    pub interval: u8,
    pub interface: u32,
    pub level: u8,
    pub spaces: bool,
    pub full: bool,
    pub mirror: bool,
    pub corner: u8,
    pub display: u32,
    pub relative: Option<(f64, f64)>,
    pub opacity: u8,
    pub metrics: u8,
    pub mini: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            position: None,
            fixed: false,
            snap: true,
            pass: false,
            keys: [0; 3],
            login: false,
            layout: 0,
            theme: 0,
            palette: Palette::Glint,
            material: Material::Classic,
            glass: GlassStyle::Regular,
            font: 1,
            shown: 7,
            order: [0, 1, 2, 4, 5, 6, 7],
            interval: 1,
            interface: 0,
            level: 2,
            spaces: true,
            full: true,
            mirror: false,
            corner: 0,
            display: 0,
            relative: None,
            opacity: 94,
            metrics: u8::MAX,
            mini: false,
        }
    }
}
