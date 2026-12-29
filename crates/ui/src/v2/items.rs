//! Only visible HUD metrics participate in reordering.
use super::*;
use rune::{Anim, Cursor, Key, Phase, Spring};

const STEP: f32 = 44.;
const TOP: f32 = 187.; // Centre of the first row.

#[derive(Clone, Copy)]
pub(in crate::v2) struct Sorting {
    original: [u8; 7],
    metric: Metric,
    start: usize,
    offset: f32,
}

// Old preferences can interleave hidden metrics with visible ones. Keep the
// visible subsequence intact and restore the others to their catalog order.
fn grouped(p: &Preferences) -> [u8; 7] {
    let mut order = p.order;
    order.sort_by_key(|&id| {
        if ALL[id as usize].enabled(p.shown) {
            0
        } else {
            id + 1
        }
    });
    order
}

fn toggle_metric(s: &mut Model, m: Metric) {
    let shown = s.prefs.shown ^ m.bit();
    if !(1..=4).contains(&shown.count_ones()) {
        s.draft.note = "常驻小窗至少 1 项，最多 4 项".into();
        return;
    }
    let p = &mut s.prefs;
    // Group first so a newly enabled metric always joins at the end.
    p.order = grouped(p);
    p.shown = shown;
    p.order = grouped(p);
    if m.enabled(shown) {
        p.metrics |= m.bit();
    }
}

fn move_to(s: &mut Model, m: Metric, target: usize) {
    let mut order = grouped(&s.prefs);
    let visible = &mut order[..s.prefs.shown.count_ones() as usize];
    let Some(from) = visible.iter().position(|&id| id == m as u8) else {
        return;
    };
    if target == from || target >= visible.len() {
        return;
    }
    if target < from {
        visible[target..=from].rotate_right(1);
    } else {
        visible[from..=target].rotate_left(1);
    }
    s.prefs.order = order;
    let _ = s.tx.send(Event::Preview(s.prefs));
}

fn sortable(mut row: El, m: Metric, index: usize, count: usize, held: bool) -> El {
    for x in [12., 17.] {
        for y in [13., 18., 23.] {
            let color = if held { accent() } else { muted().alpha(0.65) };
            row = row.child(rect(x, y, 2.5, 2.5, color).radius(1.25));
        }
    }
    let key = format!("sort-{}", m as u8);
    row.key(key.clone())
        .hit()
        .cursor(if held { Cursor::Grabbing } else { Cursor::Grab })
        .hover_fill(accent().alpha(if held { 0. } else { 0.07 }))
        .focusable(true)
        .focus_ring(1.5, -1., accent())
        .label(format!(
            "{}，第 {} 项，共 {count} 项，按上下键排序",
            m.name(),
            index + 1
        ))
        .on_key(move |s: &mut Model, e, tx| {
            if s.draft.sorting.is_some() || e.mods != rune::Mods::NONE {
                return false;
            }
            let target = match e.key {
                Key::Up => index.saturating_sub(1),
                Key::Down => index + 1,
                _ => return false,
            };
            s.draft.note.clear();
            move_to(s, m, target);
            tx.animated();
            true
        })
        .on_drag(move |s: &mut Model, d, tx| {
            tx.animated();
            if d.phase == Phase::Down {
                tx.focus(key.clone(), false);
                s.draft.note.clear();
                s.draft.sorting = Some(Sorting {
                    original: s.prefs.order,
                    metric: m,
                    start: index,
                    offset: index as f32 * STEP,
                });
                return;
            }
            let Some(drag) = s.draft.sorting.as_mut().filter(|drag| drag.metric == m) else {
                return;
            };
            if d.cancelled() {
                if s.prefs.order != drag.original {
                    s.prefs.order = drag.original;
                    let _ = s.tx.send(Event::Preview(s.prefs));
                }
            } else {
                drag.offset =
                    (drag.start as f32 * STEP + d.dy).clamp(0., (count - 1) as f32 * STEP);
                let target = (drag.offset / STEP).round() as usize;
                move_to(s, m, target);
            }
            if d.phase == Phase::Up {
                s.draft.sorting = None;
            }
        })
}

pub(super) fn list(mut root: El, s: &Model) -> El {
    let p = &s.prefs;
    let count = p.shown.count_ones() as usize;
    root = root
        .child(left(24., 144., format!("已启用 {count} / 4"), 12., muted()))
        .child(left(438., 144., "显示", 12., muted()))
        .child(rect(
            24.,
            TOP + (count as f32 - 0.5) * STEP,
            452.,
            1.,
            divider(),
        ));
    for (i, id) in grouped(p).into_iter().enumerate() {
        let m = ALL[id as usize];
        let on = m.enabled(p.shown);
        let drag = s.draft.sorting.filter(|d| d.metric == m);
        let held = drag.is_some();
        let offset = drag.map_or(i as f32 * STEP, |d| d.offset);
        // Keep each row's identity and layout origin stable. Only the lifted
        // row tracks the pointer directly. Neighbours spring to their slots.
        let mut row = el()
            .key(format!("metric-{id}"))
            .absolute(16., TOP - 19.)
            .size(468., 38.)
            .radius(9.)
            .offset(0., offset)
            .offset_motion(Spring::new(0.20, 0.))
            .fill(if held { bg() } else { bg().alpha(0.) });
        if held {
            row = row
                .raise()
                .offset_motion(Anim::INSTANT)
                .border(1., accent().alpha(0.5))
                .child(rect(0., 0., 468., 38., accent().alpha(0.07)).radius(9.))
                .shadow(3., 10., Color::BLACK.alpha(0.18));
        }
        let mut body = el().absolute(0., 0.).size(416., 38.).radius(9.).child(left(
            32.,
            9.,
            m.name(),
            13.5,
            if on { ink() } else { muted() },
        ));
        if !m.enabled(p.metrics) {
            body = body.child(left(138., 11., "采集已关", 11., muted()));
        }
        if on && count > 1 {
            body = sortable(body, m, i, count, held);
        }
        root = root.child(
            row.child(body)
                .child(toggle(416., 3., on, m.name(), move |s| toggle_metric(s, m))),
        );
    }
    root
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    fn settings_window() -> (Runtime<Model>, mpsc::Receiver<Event>) {
        let (tx, rx) = mpsc::channel();
        let state = Model {
            role: 2,
            tx,
            prefs: Preferences::default(),
            history: History::default(),
            metric: Cpu,
            draft: Draft {
                tab: 1,
                ..Default::default()
            },
            light: false,
            effects: Effects::default(),
            hint: String::new(),
        };
        let mut rt = Runtime::new(state, views::view, PREFS, Env::new(true, 1.));
        rt.frame(0.);
        (rt, rx)
    }

    #[test]
    fn legacy_order_and_toggles_preserve_visible_order_and_reset_hidden_order() {
        let (mut rt, _) = settings_window();
        let s = &mut rt.state;
        s.prefs.order = [7, 2, 6, 0, 5, 1, 4];
        assert_eq!(grouped(&s.prefs), [2, 0, 1, 4, 5, 6, 7]);
        s.prefs.metrics &= !Fan.bit();
        toggle_metric(s, Fan);
        assert!(Fan.enabled(s.prefs.metrics));
        assert_eq!(s.prefs.order, [2, 0, 1, 6, 4, 5, 7]);
        let full = s.prefs;
        toggle_metric(s, Disk);
        assert_eq!(s.prefs, full);
        toggle_metric(s, Cpu);
        assert_eq!(s.prefs.order, [2, 1, 6, 0, 4, 5, 7]);
        toggle_metric(s, Cpu);
        assert_eq!(s.prefs.order, [2, 1, 6, 0, 4, 5, 7]);
        for m in [Cpu, Fan, Network, Memory] {
            toggle_metric(s, m);
        }
        assert_eq!(s.prefs.shown, Memory.bit());
        assert_eq!(s.prefs.order, [1, 0, 2, 4, 5, 6, 7]);
    }

    #[test]
    fn drag_previews_only_slot_changes_and_can_be_cancelled() {
        let (mut rt, rx) = settings_window();
        let initial = rt.state.prefs;
        rt.pointer_down(32., TOP);
        rt.pointer_move(32., TOP + 8.);
        rt.frame(0.016);
        assert!(rx.try_recv().is_err());
        rt.pointer_move(32., TOP + 80.);
        rt.frame(0.016);
        let preview = rt.state.prefs;
        assert_eq!(preview.order, [1, 2, 0, 4, 5, 6, 7]);
        assert!(matches!(rx.try_recv(), Ok(Event::Preview(p)) if p == preview));
        rt.pointer_move(32., TOP + 200.);
        rt.frame(0.016);
        assert_eq!(rt.state.prefs, preview);
        assert!(rx.try_recv().is_err());
        rt.cancel_pointer();
        rt.frame(0.016);
        assert_eq!(rt.state.prefs, initial);
        assert!(rt.state.draft.sorting.is_none());
        assert!(matches!(rx.try_recv(), Ok(Event::Preview(p)) if p == initial));
    }

    #[test]
    fn lifted_row_tracks_pointer_while_neighbours_and_drop_animate() {
        let (mut rt, _) = settings_window();
        rt.pointer_down(90., TOP);
        rt.frame(0.016);
        rt.pointer_move(90., TOP + 32.);
        rt.frame(0.016);
        rt.frame(0.016);
        let y = |rt: &Runtime<Model>, key| rt.find(key).unwrap().1;
        assert_eq!(y(&rt, "metric-0"), TOP + 32.);
        let other = y(&rt, "metric-1");
        assert!(other > TOP && other < TOP + STEP, "{other}");
        rt.pointer_up(90., TOP + 32.);
        rt.frame(0.016);
        rt.frame(0.016);
        let landing = y(&rt, "metric-0");
        assert!(landing > TOP + 32. && landing < TOP + STEP, "{landing}");
        rt.settle_all();
        rt.frame(0.016);
        assert_eq!(y(&rt, "metric-0"), TOP + STEP);
        assert_eq!(y(&rt, "metric-1"), TOP);
        assert_eq!(rt.state.prefs.order, [1, 0, 2, 4, 5, 6, 7]);
    }

    #[test]
    fn hidden_rows_ignore_drags_and_keyboard_follows_moved_metric() {
        let (mut rt, rx) = settings_window();
        rt.pointer_down(70., TOP + STEP * 3.);
        rt.pointer_move(70., TOP);
        rt.pointer_up(70., TOP);
        rt.frame(0.016);
        assert!(rx.try_recv().is_err());
        rt.pointer_down(250., TOP + STEP * 2.);
        rt.pointer_up(250., TOP + STEP * 2.);
        rt.frame(0.016);
        for _ in 0..3 {
            rt.key(Key::Up.into());
            rt.frame(0.016);
        }
        assert_eq!(rt.state.prefs.order, [2, 0, 1, 4, 5, 6, 7]);
        rt.key(Key::Down.into());
        rt.frame(0.016);
        assert_eq!(rt.state.prefs.order, [0, 2, 1, 4, 5, 6, 7]);
    }
}
