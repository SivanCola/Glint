mod input;
mod locked;
mod panel;

pub use input::Mode;
use panel::{Panel, SIZE, view};
use rune::{
    AppHandle, AppSpec, CpuFirst, DisplayTarget, KeyPolicy, OverlayHandle, OverlayOptions,
    OverlayPlacement, OverlaySpec, RunOptions, WindowHandle, WindowSpec,
};
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
    mpsc,
};
use std::time::{Duration, Instant};

pub enum Command {
    Set(Mode),
    Status,
    Quit,
}

struct Controller {
    window: WindowHandle,
    app: AppHandle<Panel>,
    overlay: OverlayHandle<Panel>,
    frames: Arc<AtomicU64>,
    mode: Mode,
    position: (f32, f32),
    metal_only: bool,
}

impl Controller {
    fn use_window(&self, mode: Mode) -> bool {
        !self.metal_only && matches!(mode, Mode::Locked | Mode::Demo)
    }

    fn change(&mut self, next: Mode) {
        let was_overlay = !self.use_window(self.mode) && self.mode != Mode::Hidden;
        if was_overlay
            && let Some(point) = self
                .overlay
                .window_number()
                .and_then(monitor_macos::panel_origin)
        {
            self.position = point;
        }
        let (x, y) = self.position;
        if self.use_window(next) {
            self.app.update(move |s, tx| {
                tx.instant();
                s.mode = next;
                s.tick = 0;
            });
            if !self.use_window(self.mode) {
                self.window.set_logical_position((x as f64, y as f64));
                self.window.show();
                self.overlay.hide();
            }
        } else if next == Mode::Hidden {
            self.overlay.hide();
            self.window.hide();
        } else {
            self.overlay.set_input(next.input());
            self.overlay.update(move |s, tx| {
                tx.instant();
                s.mode = next;
                s.tick = 0;
            });
            if !was_overlay {
                self.overlay.set_placement(Some(placement(x, y)));
                self.overlay.show();
                self.window.hide();
            }
        }
        self.mode = next;
    }

    fn status(&self) {
        let (id, backend) = if self.use_window(self.mode) {
            (self.window.window_number(), locked::backend().to_string())
        } else {
            (
                self.overlay.window_number(),
                format!("{:?}", self.overlay.surface_description()),
            )
        };
        println!(
            "M0 {:?} {} {} {}",
            self.mode,
            self.frames.load(Ordering::Relaxed),
            id.unwrap_or(0),
            backend
        );
    }

    fn listen(mut self, rx: mpsc::Receiver<Command>) {
        let period = Duration::from_secs(1);
        let mut deadline = Instant::now() + period;
        loop {
            let cmd = if self.mode == Mode::Demo {
                match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                    Ok(c) => c,
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        if self.use_window(self.mode) {
                            self.app.update(tick)
                        } else {
                            self.overlay.update(tick)
                        }
                        deadline += period;
                        if deadline <= Instant::now() {
                            deadline = Instant::now() + period;
                        }
                        continue;
                    }
                    Err(_) => break,
                }
            } else if let Ok(c) = rx.recv() {
                c
            } else {
                break;
            };
            match cmd {
                Command::Set(next) => {
                    self.change(next);
                    deadline = Instant::now() + period;
                }
                Command::Status => self.status(),
                Command::Quit => break,
            }
        }
        self.app.quit();
    }
}

fn tick(s: &mut Panel, tx: &mut rune::Tx) {
    // Do not interpolate one sample over dozens of animation frames.
    tx.instant();
    s.tick = s.tick.wrapping_add(1);
}

fn placement(x: f32, y: f32) -> OverlayPlacement {
    OverlayPlacement::Rect {
        x,
        y,
        width: SIZE.0,
        height: SIZE.1,
    }
}

pub fn run(x: f32, y: f32, tx: mpsc::Sender<Command>, rx: mpsc::Receiver<Command>) {
    let metal_only = std::env::var_os("MONITOR_METAL_ONLY").is_some();
    rune::run_windows_with_args(RunOptions { accessory: true }, [], move |_| {
        let frames = Arc::new(AtomicU64::new(0));
        let count = frames.clone();
        let mut spec = AppSpec::without_init("Monitor M0", SIZE, locked::view);
        spec.families = ("sans-serif", "monospace");
        let mut app = spec
            .with_state(Panel {
                mode: Mode::Locked,
                tick: 0,
                commands: tx.clone(),
            })
            .cpu_first(CpuFirst::Only)
            .on_reopen(|s, _, _| s.commands.send(Command::Set(Mode::Edit)).is_ok())
            .on_frame_drawn(move |_| {
                count.fetch_add(1, Ordering::Relaxed);
            });
        let count = frames.clone();
        let overlay = app.overlay(
            OverlaySpec::new("Monitor editor", SIZE, view)
                .options(OverlayOptions {
                    display: DisplayTarget::Primary,
                    placement: Some(placement(x, y)),
                    keys: KeyPolicy::None,
                    input: Mode::Edit.input(),
                    exclude_from_capture: false,
                    // Also disables the AppKit order-out animation. Otherwise the old
                    // grip can absorb clicks briefly after the locked panel appears.
                    prewarm: true,
                    ..Default::default()
                })
                .on_frame_drawn(move |_| {
                    count.fetch_add(1, Ordering::Relaxed);
                }),
            Panel {
                mode: Mode::Edit,
                tick: 0,
                commands: tx,
            },
        );
        let handle = app.handle();
        overlay.show();
        vec![
            WindowSpec::from_app("monitor", app)
                .options(locked::options())
                .on_created(move |window| {
                    let controller = Controller {
                        window,
                        app: handle,
                        overlay,
                        frames,
                        mode: Mode::Edit,
                        position: (x, y),
                        metal_only,
                    };
                    std::thread::spawn(move || controller.listen(rx));
                }),
        ]
    });
}
pub mod v2;
