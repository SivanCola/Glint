use super::*;
use monitor_metrics::{Fans, Reading};
use std::time::Duration;

fn current(s: &Model, m: Metric) -> Option<Reading> {
    s.history.series(m).current()?.ok()
}
fn missing(s: &Model, m: Metric) -> &'static str {
    if !m.enabled(s.prefs.metrics) {
        return "已关闭";
    }
    if monitor_metrics::EXTRA.contains(&m) {
        if let Some(Err(e)) = s.history.series(m).current() {
            return e.label();
        }
        return "采集中";
    }
    "等待有效样本"
}
fn fan_value(f: Fans) -> String {
    if f.count == 0 {
        return "无风扇".into();
    }
    let missing = f.rpm[..f.count as usize].contains(&None);
    match f.max() {
        Some(0.) if !missing => "已停转".into(),
        Some(v) => format!("{v:.0} RPM{}", if missing { " · 部分缺失" } else { "" }),
        _ => "暂无读数".into(),
    }
}
fn disk(total: u64, available: u64) -> String {
    format!(
        "已用 {:.1} / {:.1} GB",
        (total - available) as f64 / 1e9,
        total as f64 / 1e9
    )
}
fn fact(s: &Model, v: &Sample, m: Metric) -> (String, Color) {
    if !m.enabled(s.prefs.metrics) {
        return ("已关闭".into(), muted());
    }
    if m == Pressure {
        let (label, color) = pressure(v);
        return (label.into(), color);
    }
    let text = match current(s, m) {
        Some(Reading::Temperature { mean, max, .. }) => {
            format!("平均 {mean:.0}°C    最高 {max:.0}°C")
        }
        Some(Reading::Fan(f)) => fan_value(f),
        Some(r @ Reading::Disk { .. }) => format!("已用 {}", pct(r.number())),
        _ => return (missing(s, m).into(), muted()),
    };
    (text, white())
}
fn legend(s: &Model, v: &Sample) -> (String, String, String) {
    let m = s.metric;
    let h = &s.history;
    let peak = h.peak(m);
    let generic = || ("—".into(), missing(s, m).into(), String::new());
    if !m.enabled(s.prefs.metrics) {
        return generic();
    }
    match m {
        Cpu if v.cpu.is_some() => (
            pct(v.cpu),
            format!("近 60 秒峰值  {}", pct(peak)),
            String::new(),
        ),
        Memory if v.memory.is_some() => {
            let mem = v.memory.unwrap();
            let [a, w, c] = mem.components.map(|n| n as f64 / 1073741824.);
            (
                pct(Some(mem.percent())),
                format!(
                    "估算 {:.1} / {:.0} GiB",
                    mem.used as f64 / 1073741824.,
                    mem.total as f64 / 1073741824.
                ),
                format!("活跃 {a:.1}   联动 {w:.1}   压缩 {c:.1} GiB"),
            )
        }
        Network if v.net.is_some() => {
            let vals = values(v);
            (
                format!("↓ {}", vals[2]),
                format!("↑ {}", vals[3]),
                String::new(),
            )
        }
        Pressure => (
            pressure(v).0.into(),
            "系统内存压力".into(),
            "正常  /  警告  /  严重".into(),
        ),
        Cpu | Memory | Network => generic(),
        _ => match current(s, m) {
            Some(Reading::Gpu { percent, field, .. }) => (
                pct(Some(percent)),
                format!("近 60 秒峰值  {}", pct(peak)),
                field.into(),
            ),
            Some(Reading::Temperature { mean, max, count }) => (
                format!("{mean:.1}°C"),
                format!("当次最高 {max:.1}°C  ·  {count} 个有效测点"),
                format!("均温峰值 {:.1}°C", peak.unwrap_or(mean)),
            ),
            Some(Reading::Fan(f)) if f.count == 0 => {
                ("无风扇".into(), "设备未配备风扇".into(), String::new())
            }
            Some(Reading::Fan(f)) => {
                let speeds = f.rpm[..f.count as usize]
                    .iter()
                    .enumerate()
                    .map(|(i, r)| format!("F{i} {}", r.map_or("—".into(), |n| format!("{n:.0}"))))
                    .collect::<Vec<_>>();
                let main = if f.max() == Some(0.) && !f.rpm[..f.count as usize].contains(&None) {
                    "已停转".into()
                } else {
                    format!("{:.0} RPM", f.max().unwrap_or_default())
                };
                (
                    main,
                    speeds[..speeds.len().min(3)].join("   "),
                    if speeds.len() > 3 {
                        speeds[3..].join("  ")
                    } else {
                        format!("峰值 {:.0} RPM", peak.unwrap_or_default())
                    },
                )
            }
            Some(r @ Reading::Disk { total, available }) => (
                pct(r.number()),
                disk(total, available),
                format!("可用 {:.1} GB", available as f64 / 1e9),
            ),
            None => generic(),
        },
    }
}
fn line(root: El, (a, b): (f32, f32), (x, y): (f32, f32), color: Color) -> El {
    let dx = x - a;
    let dy = y - b;
    let len = dx.hypot(dy);
    root.child(
        rect((a + x - len) / 2., (b + y) / 2. - 1., len + 0.65, 2., color).rotate(dy.atan2(dx)),
    )
}
fn chart(mut root: El, h: &History, m: Metric) -> El {
    let now = h.now();
    let primary = h.plot(m, 0);
    let secondary = if m == Network { h.plot(m, 1) } else { vec![] };
    let peak = primary
        .iter()
        .chain(&secondary)
        .filter_map(|p| p.1)
        .fold(1., f64::max);
    let (top, label) = match m {
        Network => {
            let top = peak * 1.12;
            let (n, u) = rate(Some(top));
            (top, format!("{n} {u}"))
        }
        Temperature => (125., "125°C".into()),
        Fan => {
            let n = (peak / 500.).ceil() * 500.;
            (n, format!("{n:.0} RPM"))
        }
        Pressure => (3., "严重".into()),
        _ => (100., "100%".into()),
    };
    root = root.child(right(244., 137., 105., label, 10., muted()));
    for j in 0..=3 {
        root = root.child(rect(
            20.,
            154. + j as f32 * 22.,
            330.,
            1.,
            white().alpha(0.105),
        ));
    }
    for (points, color) in [(primary, mint()), (secondary, lilac())] {
        let mut last = None;
        for (time, v) in points {
            let Some(value) = v else {
                last = None;
                continue;
            };
            let x = 348.
                - now
                    .saturating_sub(time)
                    .min(Duration::from_secs(60))
                    .as_secs_f32()
                    * 5.43;
            let y = 219. - (value / top).clamp(0., 1.) as f32 * 64.;
            if let Some((a, b)) = last {
                if m == Pressure {
                    root = line(root, (a, b), (x, b), color);
                    if y != b {
                        root = line(root, (x, b), (x, y), color);
                    }
                } else {
                    root = line(root, (a, b), (x, y), color);
                }
            }
            if last.is_none() || m == Disk {
                root = root.child(rect(x - 1.8, y - 1.8, 3.6, 3.6, color).radius(1.8));
            }
            last = Some((x, y));
        }
        if let Some((x, y)) = last {
            root = root.child(rect(x - 2.5, y - 2.5, 5., 5., color).radius(2.5));
        }
    }
    root.child(left(19., 229., "60 秒前", 11., muted()))
        .child(center(130., 226., 110., 20., "30 秒前", 11., muted()))
        .child(right(291., 229., 58., "现在", 11., muted()))
}
pub(super) fn detail(s: &Model, v: &Sample) -> El {
    let m = s.metric;
    let mut root = surface(DETAIL, 18., 0.985)
        .child(left(19., 15., "系统概览", 16., white()))
        .child(center(
            244.,
            9.,
            40.,
            32.,
            if s.prefs.fixed { "已固定" } else { "固定" },
            11.,
            if s.prefs.fixed { mint() } else { muted() },
        ))
        .child(center(284., 9., 32., 32., "•••", 12., muted()))
        .child(center(316., 9., 36., 32., "×", 20., muted()))
        .child(rect(17., 52., 336., 36., white().alpha(0.024)).radius(10.));
    for (i, k) in TABS.into_iter().enumerate() {
        let x = 20. + i as f32 * 83.;
        if k == m {
            root = root.child(rect(x, 55., 81., 30., white().alpha(0.07)).radius(8.));
        }
        root = root.child(center(
            x,
            55.,
            81.,
            30.,
            k.name(),
            13.,
            if k == m { white() } else { muted() },
        ));
    }
    let (main, extra, caption) = legend(s, v);
    let c = match m {
        Network => mint(),
        Pressure if m.enabled(s.prefs.metrics) => pressure(v).1,
        _ => white(),
    };
    root = root
        .child(left(
            19.,
            96.,
            main,
            if m == Network || m == Fan { 22. } else { 26. },
            c,
        ))
        .child(right(
            148.,
            107.,
            201.,
            extra,
            if m == Network { 13. } else { 11.5 },
            if m == Network { lilac() } else { muted() },
        ))
        .child(left(20., 136., caption, 10., muted()));
    if m.enabled(s.prefs.metrics) {
        root = chart(root, &s.history, m);
    } else {
        root = root.child(center(
            19.,
            150.,
            332.,
            74.,
            "在「设置 › 监控指标」中开启采集",
            12.,
            muted(),
        ));
    }
    root = root.child(rect(19., 257., 330., 1., white().alpha(0.12)));
    for (i, k) in ROWS.into_iter().enumerate() {
        let (val, tint) = fact(s, v, k);
        let y = 267. + i as f32 * 38.;
        if k == m {
            root = root.child(rect(13., y + 2., 344., 34., mint().alpha(0.09)).radius(8.));
        }
        root = root
            .child(left(
                21.,
                y + 10.,
                k.name(),
                13.,
                if m == k { mint() } else { muted() },
            ))
            .child(right(110., y + 10., 215., val, 12.5, tint))
            .child(center(
                331.,
                y,
                18.,
                36.,
                "›",
                16.,
                if m == k { mint() } else { muted() },
            ));
    }
    root.child(rect(19., 425., 330., 1., white().alpha(0.12)))
        .child(left(
            20.,
            439.,
            format!("{}  ·  最近 60 秒", m.name()),
            11.,
            muted(),
        ))
        .child(right(226., 437., 122., "悬浮窗设置  ›", 13., mint()))
}
