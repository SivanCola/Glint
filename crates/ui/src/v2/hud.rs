use super::*;
use glint_metrics::Reading;
fn value(s: &Model, v: &Sample, m: Metric) -> String {
    if !m.enabled(s.prefs.metrics) {
        return "关".into();
    }
    match m {
        Cpu => pct(v.cpu),
        Memory => pct(v.memory.map(|n| n.percent())),
        Network => values(v)[2..].join(" "),
        Pressure => pressure(v).0.into(),
        _ => match s.history.series(m).current() {
            Some(Ok(Reading::Fan(f))) if f.count == 0 => "无风扇".into(),
            Some(Ok(r)) => match r.number() {
                Some(n) => match m {
                    Temperature => format!("{n:.0}°C"),
                    Fan => format!("{n:.0} RPM"),
                    _ => pct(Some(n)),
                },
                None => "—".into(),
            },
            _ => "—".into(),
        },
    }
}
pub(crate) fn fingerprint(h: &History, p: &Preferences, hint: &str, light: bool) -> String {
    let v = h.0.back();
    let mut key = format!(
        "{p:?}-{hint}-{light}-{:?}",
        v.map(|s| (values(s), s.pressure))
    );
    for m in glint_metrics::EXTRA {
        if m.enabled(p.shown) {
            use std::fmt::Write;
            let _ = write!(key, "{:?}", h.series(m).current());
        }
    }
    key
}
pub(super) fn hud(s: &Model, v: &Sample) -> El {
    let p = &s.prefs;
    let (w, h) = layout::size(p);
    let z = layout::zoom(p);
    let mini = p.mini;
    let dual = p.layout == 0;
    let radius = if mini { 10. } else { 13. };
    let mut root = match colors().effect {
        Effect::Minimal => el().size(w, h),
        Effect::Opaque => surface((w, h), radius, 1.),
        Effect::Classic => surface((w, h), radius, p.opacity as f32 / 100.),
        effect => native_surface((w, h), radius, effect),
    };
    if !s.hint.is_empty() && w >= 175. && h >= 28. {
        return root.child(center(
            0.,
            0.,
            w,
            h,
            &s.hint,
            if w < 225. { 9.5 } else { 11.5 },
            accent(),
        ));
    }
    let (status, color) = pressure(v);
    let watch = Pressure.enabled(p.metrics);
    for (i, layout::Cell { m, x, y, w, h }) in layout::cells(p).into_iter().enumerate() {
        if i > 0 && !colors().minimal {
            root = root.child(if y > 0. {
                rect(x + 9., y, w - 18., 1., divider())
            } else {
                rect(x - 1., y + h * 0.21, 1., h * 0.58, divider())
            });
        }
        let n = value(s, v, m);
        let mut cell = el()
            .absolute(x, y)
            .size(w, h)
            .label(format!("{} {n}", m.name()));
        let alert = m == Memory && watch && status != "正常";
        let name = match m {
            Temperature => "温度",
            Fan => "风扇",
            Disk => "磁盘",
            Memory if alert => match status {
                "未知" => "内存未知",
                "严重" => "内存严重",
                _ => "内存警告",
            },
            _ => m.name(),
        };
        let label = if mini { 9.5 } else { 11. };
        let tone = if alert { color } else { muted() };
        if m == Network && Network.enabled(p.metrics) {
            for (j, (arrow, tint)) in [("↓", accent()), ("↑", secondary())]
                .into_iter()
                .enumerate()
            {
                let (val, unit) = rate(v.net.map(|r| r[j]));
                let (xx, yy, ww, hh) = if p.layout == 1 {
                    (j as f32 * w / 2., 0., w / 2., h)
                } else {
                    (0., h * (0.075 + j as f32 * 0.425), w, h * 0.425)
                };
                let a = ww * 0.22;
                cell = cell
                    .child(center(
                        xx,
                        yy,
                        a,
                        hh,
                        arrow,
                        if mini { 12. * z } else { 14. * z },
                        tint,
                    ))
                    .child(left(
                        xx + a,
                        yy + (hh - z * if mini { 14. } else { 17. }) / 2.,
                        val,
                        if mini { 11.5 * z } else { 14. * z },
                        ink(),
                    ))
                    .child(right(
                        xx + ww * 0.57,
                        yy + (hh - z * if mini { 11. } else { 13. }) / 2.,
                        ww * 0.36,
                        unit,
                        if mini { 9. * z } else { 10.5 * z },
                        muted(),
                    ));
            }
        } else if dual {
            let large = match (m, mini) {
                (Fan, true) => 12.,
                (Fan, false) => 16.,
                (_, true) => 14.,
                _ => 19.,
            };
            cell = cell
                .child(center(0., h * 0.08, w, h * 0.30, name, label * z, tone))
                .child(center(0., h * 0.37, w, h * 0.52, n, large * z, ink()));
            if m == Memory && watch && !alert {
                cell = cell.child(
                    rect(
                        w / 2. - (label + 9.) * z,
                        h * 0.23 - 2.5 * z,
                        5. * z,
                        5. * z,
                        color,
                    )
                    .radius(3. * z),
                );
            }
        } else {
            let size = if mini { 12. } else { 14. };
            let offset = if m == Memory && watch && !alert {
                17.
            } else {
                9.
            };
            if offset > 10. {
                cell = cell
                    .child(rect(8. * z, h / 2. - 2.5 * z, 5. * z, 5. * z, color).radius(3. * z));
            }
            cell = cell
                .child(left(
                    offset * z,
                    (h - label * z * 1.25) / 2.,
                    name,
                    label * z,
                    tone,
                ))
                .child(right(
                    w * 0.36,
                    (h - size * z * 1.25) / 2.,
                    w * 0.64 - 9. * z,
                    n,
                    size * z,
                    ink(),
                ));
        }
        root = root.child(cell);
    }
    root
}
