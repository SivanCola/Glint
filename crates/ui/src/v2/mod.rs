//! All three surfaces share a single sampler. No continuous animation or cursor polling.
mod colors;
mod effects;
use effects::{Effect, Effects};
mod views;
pub use glint_macos::appearance::{GlassStyle, Material, Palette};
pub use glint_macos::events::Preferences;
use glint_macos::events::{self, Event};
use glint_metrics::{History, Metric, Metric::*};
use rune::{
    AppHandle, AppSpec, CloseResponse, CpuFirst, RunOptions, WindowHandle, WindowOptions,
    WindowSpec,
};
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
    mpsc::{self, Sender},
};
pub mod layout;
use glint_macos::displays::{self, Screen};
const DETAIL: (f32, f32) = (370., 468.);
const PREFS: (f32, f32) = (500., 572.);
#[derive(Clone)]
struct Model {
    role: usize,
    tx: Sender<Event>,
    prefs: Preferences,
    history: History,
    metric: Metric,
    draft: views::preferences::Draft,
    light: bool,
    effects: Effects,
    hint: String,
}
struct Surface {
    window: WindowHandle,
    app: AppHandle<Model>,
}
pub struct Desktop {
    hud: Surface,
    detail: Surface,
    settings: Surface,
    selection: Option<Metric>,
    modal: bool,
    pressed: Option<DetailTarget>,
    tx: Sender<Event>,
    frames: Arc<AtomicU64>,
    last: Option<String>,
    pub screens: Vec<Screen>,
    light: bool,
    effects: Effects,
    effective: Preferences,
    copies: Vec<WindowHandle>,
    copy_target: Option<u32>,
    serial: u64,
    visible: bool,
}
impl Desktop {
    pub fn expanded(&self) -> bool {
        self.selection.is_some()
    }
    pub fn draws(&self) -> u64 {
        self.frames.load(Ordering::Relaxed)
    }
    fn sync_effects(&mut self) {
        self.last = None;
        let effects = self.effects.clone();
        self.settings.app.update(move |s, tx| {
            tx.instant();
            s.effects = effects;
        });
    }
    pub fn material_failure(&mut self, region: u32, effect: u8) {
        if self.effects.resolve(region, &self.effective) as u8 == effect
            && self.effects.fail(region, effect)
        {
            self.sync_effects();
        }
    }
    pub fn theme_changed(&mut self) {
        self.effects = Effects::current();
        self.sync_effects();
        self.light = events::light();
        let light = self.light;
        self.settings.app.update(move |s, tx| {
            tx.instant();
            s.light = light;
        });
    }
    pub fn resized(&mut self) {
        self.effects = Effects::current();
        self.sync_effects();
        self.copy_target = None;
        self.screens = displays::screens();
        let screens = self.screens.clone();
        self.settings.app.update(move |s, tx| {
            tx.instant();
            s.draft.screens = screens;
        });
    }
    pub fn apply(&mut self, p: &Preferences) {
        let Some(screen) = displays::selected(&self.screens, p.display) else {
            return;
        };
        let displayed = layout::fit(*p, (screen.w, screen.h));
        let size = layout::size(&displayed);
        events::configure(screen.place(&displayed, size), &displayed, size);
        if self.modal
            && (p.layout != displayed.layout
                || p.mini != displayed.mini
                || p.font != displayed.font)
        {
            self.note("当前屏幕空间有限，小窗已临时缩小");
        }
        let old = self.effective;
        self.effective = displayed;
        if old.material != displayed.material || old.glass != displayed.glass {
            self.effects = Effects::current();
            self.sync_effects();
        }
        // Preserve the shared surfaces when only data, position, opacity or
        // colors change. Rebuild only for a different target, size or policy.
        if self.copy_target == Some(screen.id)
            && old.mirror == displayed.mirror
            && old.level == displayed.level
            && old.full == displayed.full
            && old.spaces == displayed.spaces
            && layout::size(&old) == size
        {
            return;
        }
        if self.effects.forget_copies() {
            self.sync_effects();
        }
        self.copy_target = Some(screen.id);
        for copy in self.copies.drain(..) {
            copy.close();
        }
        if !p.mirror {
            return;
        }
        for other in self.screens.iter().copied().filter(|o| o.id != screen.id) {
            self.serial += 1;
            let at = other.place(
                &Preferences {
                    corner: 2,
                    ..displayed
                },
                size,
            );
            let opts = WindowOptions::default()
                .visible(false)
                .click_through(true)
                .resizable(false)
                .min_size((0., 0.))
                .borderless(true)
                .transparent(true)
                .always_on_top(true)
                .macos(|m| m.nonactivating_panel(true).shadow(false).level(3));
            let region = self.serial as u32 + 2;
            let spec = rune::SharedWindowSpec::new(
                format!("copy-{}", self.serial),
                "灵犀 · Glint 副本",
                size,
                views::view,
            )
            .options(opts)
            .on_created(move |w| {
                if let Some(id) = w.window_number() {
                    events::register_surface(id, region);
                    events::mirror(id, at, &displayed);
                }
            });
            let copy = self.hud.app.open_shared_window(spec);
            copy.set_visible(self.visible);
            self.copies.push(copy);
        }
    }
    pub fn note(&self, msg: &'static str) {
        self.settings.app.update(move |s, tx| {
            tx.instant();
            s.draft.note = msg.into();
        });
    }
    pub fn recorded(&self, i: usize, key: u32) {
        self.settings.app.update(move |s, tx| {
            tx.instant();
            views::preferences::recorded(s, i, key);
        });
    }
    pub fn set_draft(&self, p: Preferences) {
        self.settings.app.update(move |s, tx| {
            tx.instant();
            s.prefs = p;
        });
    }
    pub fn show(&mut self, visible: bool) {
        if !visible {
            self.close_detail();
            self.cancel_settings();
            self.last = None;
        }
        self.visible = visible;
        self.hud.window.set_visible(visible);
        for copy in &self.copies {
            copy.set_visible(visible);
        }
    }
    pub fn select(&mut self, x: f64, y: f64) {
        let Some(index) = layout::hit(x, y, &self.effective) else {
            return;
        };
        if self.selection == Some(index) {
            self.close_detail()
        } else {
            self.open(index)
        }
    }
    fn open(&mut self, index: Metric) {
        if self.selection.replace(index).is_none() {
            self.detail.window.show();
            events::detail(true);
        }
    }
    pub fn overview(&mut self) {
        self.open(Cpu)
    }
    pub fn close_detail(&mut self) {
        self.pressed = None;
        if self.selection.take().is_some() {
            events::detail(false);
            self.detail.window.hide();
        }
    }
    pub fn detail_down(&mut self, x: f64, y: f64) {
        self.pressed = detail_target(x, y);
    }
    pub fn detail_click(&mut self, x: f64, y: f64) {
        let Some(target) = self.pressed.take() else {
            return;
        };
        if self.selection.is_none() || Some(target) != detail_target(x, y) {
            return;
        }
        match target {
            DetailTarget::Fixed => {
                let _ = self.tx.send(Event::Fixed);
            }
            DetailTarget::More => events::menu(),
            DetailTarget::Close => self.close_detail(),
            DetailTarget::Tab(n) => self.selection = Some(n),
            DetailTarget::Settings => {
                let _ = self.tx.send(Event::Settings);
            }
        }
    }
    pub fn settings(&mut self, p: &Preferences, status: i32) {
        self.close_detail();
        self.modal = true;
        let p = *p;
        let light = self.light;
        let screens = self.screens.clone();
        let interfaces = glint_macos::counters::interfaces();
        let effects = self.effects.clone();
        self.settings.app.update(move |s, tx| {
            tx.instant();
            s.prefs = p;
            s.light = light;
            s.effects = effects;
            s.draft = views::preferences::Draft {
                screens,
                interfaces,
                login_status: status,
                ..Default::default()
            };
        });
        self.settings.window.show();
        events::settings();
    }
    pub fn cancel_settings(&mut self) {
        if self.modal {
            events::record(-1);
            self.modal = false;
            self.settings.window.hide();
        }
    }
    pub fn escape(&mut self) {
        if self.modal {
            self.cancel_settings()
        } else {
            self.close_detail()
        }
    }
    pub fn refresh(&mut self, h: &History, hint: &str) {
        let prefs = self.effective;
        let light = self.light;
        let key = views::fingerprint(h, &prefs, hint, light);
        if self.last.as_ref() != Some(&key) {
            self.last = Some(key);
            let message = hint.to_owned();
            let snapshot = h.clone();
            let effects = self.effects.clone();
            self.hud.app.update(move |s, tx| {
                tx.instant();
                s.effects = effects;
                s.history = snapshot;
                s.light = light;
                s.prefs = prefs;
                s.hint = message;
            });
        }
        if let Some(index) = self.selection {
            let history = h.clone();
            let effects = self.effects.clone();
            self.detail.app.update(move |s, tx| {
                tx.instant();
                s.effects = effects;
                s.history = history;
                s.light = light;
                s.prefs = prefs;
                s.metric = index;
            });
        }
    }
    pub fn quit(&self) {
        self.hud.app.quit();
    }
}

pub fn run(
    tx: Sender<Event>,
    prefs: Preferences,
    controller: impl FnOnce(Desktop) + Send + 'static,
) {
    rune::run_windows_with_args(RunOptions { accessory: true }, [], move |_| {
        let frames = Arc::new(AtomicU64::new(0));
        let (ready, windows) = mpsc::channel();
        let mut all = vec![];
        for (role, (title, size)) in [
            ("灵犀 · Glint", layout::size(&prefs)),
            ("灵犀 · 系统概览", DETAIL),
            ("灵犀 · Glint 设置", PREFS),
        ]
        .into_iter()
        .enumerate()
        {
            let state = Model {
                role,
                tx: tx.clone(),
                prefs,
                history: History::default(),
                metric: Cpu,
                draft: Default::default(),
                light: false,
                effects: Effects::default(),
                hint: String::new(),
            };
            let mut spec = AppSpec::without_init(title, size, views::view);
            // Explicit SC family lets Rune map the shared system font instead of
            // copying the large private UI fallback into each process.
            spec.families = ("PingFang SC", "monospace");
            let counter = frames.clone();
            let app = spec
                .with_state(state)
                .cpu_first(CpuFirst::Only)
                .keep_running()
                .on_frame_drawn(move |_| {
                    counter.fetch_add(1, Ordering::Relaxed);
                })
                .on_reopen(|s, _, _| {
                    if s.role == 0 {
                        let _ = s.tx.send(Event::Reopen);
                    }
                    true
                })
                .on_close_request(|s, _| {
                    let _ = s.tx.send(match s.role {
                        0 => Event::Hide,
                        1 => Event::Dismiss,
                        _ => Event::Cancel,
                    });
                    CloseResponse::Defer
                });
            let app_handle = app.handle();
            let opts = WindowOptions::default()
                .visible(false)
                .click_through(role == 0 && prefs.pass)
                .resizable(false)
                .min_size((0., 0.))
                .borderless(true)
                .transparent(true)
                .always_on_top(true)
                .macos(move |m| {
                    m.nonactivating_panel(role != 2)
                        .shadow(false)
                        .level(3 + role as isize)
                });
            let (sender, events) = (ready.clone(), tx.clone());
            all.push(
                WindowSpec::from_app(title, app)
                    .options(opts)
                    .on_created(move |window| {
                        if let Some(id) = window.window_number() {
                            events::attach(role, id, events);
                        }
                        let _ = sender.send((
                            role,
                            Surface {
                                window,
                                app: app_handle,
                            },
                        ));
                    }),
            );
        }
        std::thread::spawn(move || {
            let mut surfaces: Vec<_> = windows.iter().take(3).collect();
            surfaces.sort_by_key(|(role, _)| *role);
            let mut it = surfaces.into_iter().map(|(_, s)| s);
            if let (Some(hud), Some(detail), Some(settings)) = (it.next(), it.next(), it.next()) {
                controller(Desktop {
                    hud,
                    detail,
                    settings,
                    selection: None,
                    modal: false,
                    pressed: None,
                    tx,
                    frames,
                    last: None,
                    screens: displays::screens(),
                    light: events::light(),
                    effects: Effects::current(),
                    effective: prefs,
                    copies: vec![],
                    copy_target: None,
                    serial: 0,
                    visible: false,
                });
            }
        });
        all
    });
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum DetailTarget {
    Fixed,
    More,
    Close,
    Tab(Metric),
    Settings,
}

const TABS: [Metric; 4] = [Cpu, Memory, Gpu, Network];
const ROWS: [Metric; 4] = [Pressure, Temperature, Fan, Disk];
fn detail_target(x: f64, y: f64) -> Option<DetailTarget> {
    if !(0.0..DETAIL.0 as f64).contains(&x) || !(0.0..DETAIL.1 as f64).contains(&y) {
        return None;
    }
    if (8.0..45.0).contains(&y) {
        return match x as i32 {
            244..=282 => Some(DetailTarget::Fixed),
            283..=315 => Some(DetailTarget::More),
            316..=354 => Some(DetailTarget::Close),
            _ => None,
        };
    }
    if (52.0..=90.).contains(&y) && (17.0..353.).contains(&x) {
        return Some(DetailTarget::Tab(TABS[((x - 17.) / 84.) as usize]));
    }
    if (267.0..419.).contains(&y) && (17.0..353.).contains(&x) {
        return Some(DetailTarget::Tab(ROWS[((y - 267.) / 38.) as usize]));
    }
    if (426.0..=461.).contains(&y) && (226.0..=353.).contains(&x) {
        return Some(DetailTarget::Settings);
    }
    None
}
#[cfg(feature = "snapshots")]
pub fn snapshot() {
    use glint_metrics::{Fans, Memory, Point, Reading, Sample};
    let mut args = std::env::args().skip(1);
    let layout = args.next().unwrap().parse().unwrap();
    let theme = args.next().unwrap().parse().unwrap();
    let case = args.next().unwrap();
    let palette = std::env::var("GLINT_SNAP_PALETTE")
        .map(|id| Palette::from_id(&id).expect("palette"))
        .unwrap_or_default();
    let material = std::env::var("GLINT_SNAP_MATERIAL")
        .map(|id| Material::from_id(&id).expect("material"))
        .unwrap_or_default();
    let prefs = Preferences {
        layout,
        theme,
        palette,
        material,
        mini: case.starts_with("mini"),
        font: if case.ends_with("large") {
            2
        } else if case.ends_with("small") {
            0
        } else {
            1
        },
        opacity: if case == "missing" { 42 } else { 94 },
        shown: if case == "fanless" {
            0x43
        } else if case.ends_with("large") {
            0xe4
        } else {
            7
        },
        ..Default::default()
    };
    let size = layout::size(&prefs);
    let mut history = History::default();
    if case != "missing" {
        history.push(Sample {
            cpu: Some(100.),
            memory: Memory::from_pages(100, 1, [50, 48, 2]),
            pressure: Some(if case == "mini-small" { 4 } else { 2 }),
            net: Some([999_000_000., 99_700_000.]),
            ..Default::default()
        });
        let mut fans = Fans {
            count: 1,
            rpm: [None; 10],
        };
        if case == "fanless" {
            fans.count = 0;
        } else {
            fans.rpm[0] = Some(12345.);
        }
        for (m, r) in [
            (Fan, Reading::Fan(fans)),
            (
                Temperature,
                Reading::Temperature {
                    mean: 110.,
                    max: 119.,
                    count: 9,
                },
            ),
            (
                Disk,
                Reading::Disk {
                    total: 100,
                    available: 0,
                },
            ),
        ] {
            history.series_mut(m).push(Point {
                time: Default::default(),
                value: Ok(r),
            });
        }
    }
    rune::run_windows_with_args(RunOptions { accessory: true }, args, move |_| {
        let state = Model {
            role: 0,
            tx: mpsc::channel().0,
            prefs,
            history,
            metric: Cpu,
            draft: Default::default(),
            light: false,
            effects: Effects::default(),
            hint: String::new(),
        };
        let mut spec = AppSpec::without_init("hud", size, views::view);
        spec.families = ("PingFang SC", "monospace");
        vec![
            WindowSpec::from_app("hud", spec.with_state(state).cpu_first(CpuFirst::Only))
                .options(WindowOptions::default().borderless(true).transparent(true)),
        ]
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hit_zones_match_both_sizes() {
        for (mini, a, b, c) in [(false, 69., 142., 259.), (true, 48., 100., 189.)] {
            let hit = |x, mini| {
                layout::hit(
                    x,
                    10.,
                    &Preferences {
                        mini,
                        ..Default::default()
                    },
                )
                .unwrap()
            };
            assert_eq!(hit(a, mini), Cpu);
            assert_eq!(hit(a + 1., mini), Memory);
            assert_eq!(hit(b, mini), Memory);
            assert_eq!(hit(b + 1., mini), Network);
            assert_eq!(hit(c, mini), Network);
        }
    }
    #[test]
    fn reject_drag_outside() {
        for (x, y) in [
            (481.9, -41.2),
            (300., DETAIL.1 as f64 + 1.),
            (-1., 7.),
            (360., 275.),
            (f64::NAN, 70.),
        ] {
            assert_eq!(detail_target(x, y), None)
        }
        for (i, m) in ROWS.into_iter().enumerate() {
            assert_eq!(
                detail_target(160., 286. + i as f64 * 38.),
                Some(DetailTarget::Tab(m))
            );
        }
        assert_eq!(detail_target(300., 357.), Some(DetailTarget::Tab(Fan)));
        assert_eq!(detail_target(300., 445.), Some(DetailTarget::Settings));
        assert_ne!(detail_target(262., 26.), detail_target(333., 26.));
        for (index, x) in [59., 143., 227., 311.].into_iter().enumerate() {
            assert_eq!(detail_target(x, 70.), Some(DetailTarget::Tab(TABS[index])));
        }
    }
}
