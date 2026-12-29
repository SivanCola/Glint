mod config;
mod sources;
#[cfg(feature = "validation")]
mod validation;
use glint_macos::{
    counters, displays,
    events::{self, Event},
};
use glint_metrics::{History, Sampler};
use glint_ui::v2;
use std::{
    io::Write,
    sync::mpsc,
    time::{Duration, Instant},
};

fn resolve(p: &mut v2::Preferences, screens: &[displays::Screen]) {
    if let Some(s) = displays::selected(screens, p.display) {
        let size = v2::layout::size(p);
        let point = s.place(p, size);
        if p.display == 0 || p.relative.is_none() {
            s.remember(p, size, point);
        }
    }
}
fn main() -> std::io::Result<()> {
    let dir = config::directory()?;
    let (tx, rx) = mpsc::channel();
    let Some(_lock) = config::claim(&dir, tx.clone())? else {
        return Ok(());
    };
    let (preferences, notice) = config::load(&dir);
    // Recover or migrate in one write, after resolving the initial placement.
    let rewrite =
        (preferences.position.is_some() && !notice.is_empty()) || config::needs_migration(&dir);
    v2::run(tx.clone(), preferences, move |mut ui| {
        #[cfg(feature = "validation")]
        let mut check = validation::Run::default();
        let mut sources = sources::Sources::new(tx);
        let mut config = preferences;
        let mut sampler = Sampler::default();
        let mut history = History::default();
        let mut visible = true;
        let mut asleep = false;
        let mut next = Instant::now();
        let mut notice_until = Instant::now() + Duration::from_secs(5);
        let mut hint = notice.to_string();
        let mut trace = std::env::var_os("GLINT_TRACE")
            .or_else(|| std::env::var_os("RUNE_MONITOR_TRACE"))
            .and_then(|p| std::fs::File::create_new(p).ok());
        resolve(&mut config, &ui.screens);
        if (rewrite || config != preferences)
            && let Err(e) = config::save(&dir, &config)
        {
            eprintln!("configuration: {e}");
            hint = "未写入设置 · 请检查目录权限".into();
        }
        if events::bind(config.keys) != 0 {
            hint = "快捷键冲突 · 请右键设置".into();
        }
        let mut draft = None;
        let mut suspended = 0u8;
        ui.apply(&config);
        ui.show(true);
        #[cfg(feature = "validation")]
        println!("READY {}", counters::now().as_nanos());

        let mut paint_at: Option<Instant> = None;
        loop {
            let active = visible && !asleep;
            #[cfg(feature = "validation")]
            let active = active && !check.frozen;
            let event = if active {
                match rx.recv_timeout(
                    sources.delay(
                        paint_at
                            .map_or(next, |p| p.min(next))
                            .saturating_duration_since(Instant::now()),
                    ),
                ) {
                    Ok(e) => Some(e),
                    Err(mpsc::RecvTimeoutError::Timeout) => None,
                    Err(_) => break,
                }
            } else {
                match rx.recv() {
                    Ok(e) => Some(e),
                    _ => break,
                }
            };
            let now = Instant::now();
            if now >= notice_until {
                hint.clear();
            }
            let before = config;
            if let Some(e) = event {
                if trace.is_some() {
                    eprintln!("event {e:?}");
                }
                use Event::*;
                let previous = draft.unwrap_or(config);
                let mut apply = false;
                let mut saved = false;
                let mut message = None;
                match e {
                    Quit => break,
                    Diagnostic(code) => {
                        #[cfg(feature = "validation")]
                        {
                            if code == 0 {
                                check.suspended = suspended;
                                check.report(&history, ui.draws(), sources.active(), visible);
                                continue;
                            }
                            check.command(code);
                        }
                        #[cfg(not(feature = "validation"))]
                        {
                            let _ = code;
                            continue;
                        }
                    }
                    Measured(m, id, p) => {
                        #[cfg(feature = "validation")]
                        check.measured(m, p);
                        sources.received(&mut history, m, id, p);
                    }
                    DetailDown(x, y) => ui.detail_down(x, y),
                    Detail(x, y) => ui.detail_click(x, y),
                    Click(x, y) if visible && !config.pass => {
                        hint.clear();
                        ui.select(x, y);
                    }
                    Click(..) => {}
                    Dismiss => ui.close_detail(),
                    More => ui.overview(),
                    ToggleMini | Fixed | Pass | TogglePass | Shortcut | ToggleVisible | Hide
                    | Reopen => {
                        ui.cancel_settings();
                        ui.close_detail();
                        draft = None;
                        apply = true;
                        hint.clear();
                        match e {
                            ToggleMini => config.mini = !config.mini,
                            Fixed => {
                                config.fixed = !config.fixed;
                                message = Some(if config.fixed {
                                    "位置已固定 · 点击仍可查看"
                                } else {
                                    "现在可以拖动小窗"
                                });
                            }
                            Pass | TogglePass => {
                                if matches!(e, TogglePass) {
                                    visible = true;
                                }
                                config.pass = matches!(e, Pass) || !config.pass;
                                message = Some(if config.pass {
                                    "已穿透 · 重新打开应用可恢复"
                                } else {
                                    "已恢复点击"
                                });
                            }
                            Hide => visible = false,
                            ToggleVisible => visible = !visible,
                            Reopen | Shortcut => {
                                visible = true;
                                config.pass = false;
                                if matches!(e, Reopen) {
                                    ui.theme_changed();
                                    let status = events::login(None);
                                    config.login = matches!(status, 1 | 2);
                                    draft = Some(config);
                                    ui.settings(&config, status);
                                } else {
                                    message = Some("已恢复显示与点击");
                                }
                            }
                            _ => unreachable!(),
                        }
                        ui.show(visible && !asleep);
                    }
                    FixedHint => message = Some("位置已固定 · 右键允许拖动"),
                    Moved(x, y) => {
                        let current = draft.unwrap_or(config);
                        let (w, h) = v2::layout::size(&current);
                        if let Some(screen) = displays::containing(
                            &ui.screens,
                            (x + w as f64 / 2., y + h as f64 / 2.),
                        ) {
                            let mut moved = if current.display == screen.id {
                                current
                            } else {
                                config::profile(&dir, screen.id, current)
                            };
                            let size = v2::layout::size(&moved);
                            screen.remember(&mut moved, size, (x, y));
                            if draft.is_some() {
                                draft = Some(moved);
                                ui.set_draft(moved);
                            } else {
                                config = moved;
                            }
                            apply = true;
                        }
                    }
                    Settings => {
                        hint.clear();
                        let status = events::login(None);
                        config.login = matches!(status, 1 | 2);
                        draft = Some(config);
                        ui.settings(&config, status);
                        apply = true;
                    }
                    Screen(id) if draft.is_some() => {
                        let p = config::profile(&dir, id, previous);
                        draft = Some(p);
                        ui.set_draft(p);
                        apply = true;
                    }
                    Recorded(i, key) => ui.recorded(i, key),
                    Preview(p) if draft.is_some() => {
                        draft = Some(p);
                        apply = true;
                    }
                    Save(mut p) if draft.is_some() => {
                        let conflict = events::bind(p.keys);
                        if conflict != 0 {
                            ui.note("快捷键已被占用，请在交互页重新录入或清除");
                            continue;
                        }
                        if p.login != config.login {
                            let result = events::login(Some(p.login));
                            if !matches!((p.login, result), (true, 1 | 2) | (false, 0)) {
                                events::bind(config.keys);
                                ui.note("登录项变更失败，仍可手动启动。请检查系统设置。");
                                continue;
                            }
                            if result == 2 {
                                message = Some("请在系统设置中允许登录项");
                            }
                        }
                        if p.position.is_none() {
                            resolve(&mut p, &ui.screens);
                        }
                        if let Err(err) = config::save(&dir, &p) {
                            eprintln!("save preferences: {err}");
                            events::bind(config.keys);
                            if p.login != config.login {
                                events::login(Some(config.login));
                            }
                            ui.note("保存失败。请检查目录权限，重试或取消。");
                            continue;
                        }
                        config = p;
                        draft = None;
                        ui.cancel_settings();
                        saved = true;
                        apply = true;
                        if config.pass {
                            message = Some("已穿透 · 重新打开应用可恢复");
                        }
                    }
                    Save(_) | Preview(_) | Screen(_) => {}
                    Escape | Cancel => {
                        if draft.take().is_some() {
                            ui.cancel_settings();
                            apply = true;
                        } else {
                            ui.close_detail();
                        }
                    }
                    Sleep(bit) | Wake(bit) => {
                        if matches!(e, Sleep(_)) {
                            suspended |= 1 << bit;
                        } else {
                            suspended &= !(1 << bit);
                        }
                        asleep = suspended != 0;
                        ui.close_detail();
                        if asleep {
                            draft = None;
                        } else {
                            ui.resized();
                        }
                        ui.show(visible && !asleep);
                        apply = true;
                    }
                    Resize => {
                        ui.close_detail();
                        ui.resized();
                        apply = true;
                    }
                    Space => {
                        ui.close_detail();
                    }
                    MaterialFailure(region, effect) => ui.material_failure(region, effect),
                    SystemAppearance => ui.theme_changed(),
                }
                let current = draft.unwrap_or(config);
                if previous.interface != current.interface || previous.interval != current.interval
                {
                    sampler.reset();
                    if previous.interval != current.interval {
                        history = History::default();
                    } else {
                        history.clear_metric(glint_metrics::Metric::Network);
                    }
                    next = Instant::now();
                }
                if previous.metrics != current.metrics {
                    for m in glint_metrics::ALL {
                        if m.enabled(previous.metrics ^ current.metrics) {
                            history.clear_metric(m);
                        }
                    }
                    next = Instant::now();
                }
                if apply {
                    // Don't disable a user's only mouse recovery path during preview.
                    let preview = if draft.is_some() {
                        v2::Preferences {
                            pass: false,
                            ..current
                        }
                    } else {
                        current
                    };
                    ui.apply(&preview);
                }
                if !saved
                    && config != before
                    && let Err(e) = config::save(&dir, &config)
                {
                    eprintln!("save preferences: {e}");
                    message = Some("设置未保存，请检查目录权限");
                }
                if let Some(text) = message {
                    hint = text.to_owned();
                    notice_until = now + Duration::from_secs(4);
                }
                if active != (visible && !asleep) {
                    sampler.reset();
                    history = History::default();
                    next = Instant::now();
                }
            }
            let current = draft.unwrap_or(config);
            sources.resident = current.shown;
            #[cfg(feature = "validation")]
            if check.all {
                sources.resident = u8::MAX;
            }
            #[cfg(feature = "validation")]
            if check.frozen {
                sources.sync(&mut history, 0, false, false, Duration::ZERO);
                continue;
            }
            let mask = if visible && !asleep {
                current.metrics
            } else {
                0
            };
            sources.sync(
                &mut history,
                mask,
                ui.expanded(),
                trace.is_some(),
                next.saturating_duration_since(Instant::now()),
            );
            if !visible || asleep {
                paint_at = None;
                continue;
            }
            if Instant::now() >= next {
                let raw = counters::selected(mask, sources.pressure(), current.interface);
                #[cfg(feature = "validation")]
                let raw = if check.offline {
                    glint_metrics::Raw { net: None, ..raw }
                } else {
                    raw
                };
                let t = counters::now();
                let sample = sampler.timed_sample(t, raw, current.interval);
                history.2 = Duration::from_secs(current.interval.into());
                if let Some(file) = trace.as_mut() {
                    let time = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_secs_f64();
                    let cpu = sample.cpu.unwrap_or(-1.);
                    let mem = sample.memory.map_or(-1., |m| m.percent());
                    let [down, up] = sample.net.unwrap_or([-1.; 2]);
                    let _ = writeln!(
                        file,
                        "{time:.4},{cpu:.4},{mem:.4},{down:.1},{up:.1},{}",
                        ui.draws()
                    );
                }
                #[cfg(feature = "validation")]
                check.tick(&sample);
                history.push(sample);
                next += history.2;
                if next <= Instant::now() {
                    next = Instant::now() + history.2;
                }
            }
            // Render bursts of completions once, but never delay user input.
            if ui.expanded() && matches!(event, None | Some(Event::Measured(..))) {
                let deadline = paint_at.get_or_insert(now + Duration::from_millis(40));
                if Instant::now() < *deadline {
                    continue;
                }
            }
            paint_at = None;
            ui.refresh(&history, &hint);
        }
        sources.sync(&mut history, 0, false, trace.is_some(), Duration::ZERO);
        events::bind([0; 3]);
        ui.quit();
    });
    Ok(())
}
