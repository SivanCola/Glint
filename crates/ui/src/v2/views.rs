use super::*;
use monitor_metrics::{Sample, rate};
use rune::{Align, Color, Cx, El, TextStyle, el, text};
thread_local! {static LIGHT:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
fn tone(dark: [f32; 3], light: [f32; 3]) -> Color {
    let [r, g, b] = if LIGHT.get() { light } else { dark };
    Color { r, g, b, a: 1. }
}
fn white() -> Color {
    tone([0.96, 0.98, 1.], [0.008, 0.022, 0.041])
}
fn muted() -> Color {
    tone([0.465, 0.565, 0.63], [0.069, 0.11, 0.16])
}
fn mint() -> Color {
    tone([0.23, 0.84, 0.65], [0.002, 0.18, 0.137])
}
fn lilac() -> Color {
    tone([0.66, 0.74, 1.], [0.07, 0.12, 0.53])
}
fn amber() -> Color {
    tone([1., 0.73, 0.33], [0.40, 0.10, 0.002])
}
fn bg() -> Color {
    tone([0.007, 0.014, 0.024], [0.95, 0.975, 1.])
}
fn surface((w, h): (f32, f32), radius: f32, opacity: f32) -> El {
    el().size(w, h)
        .fill(bg().alpha(opacity))
        .radius(radius)
        .border(1., white().alpha(0.1))
}
fn rect(x: f32, y: f32, w: f32, h: f32, c: Color) -> El {
    el().absolute(x, y).size(w, h).fill(c)
}
fn txt(t: impl Into<String>, size: f32, color: Color) -> El {
    text(t.into())
        .font(TextStyle::new(size, 490.).features("'tnum' 1"))
        .color(color)
}
fn center(x: f32, y: f32, w: f32, h: f32, t: impl Into<String>, size: f32, c: Color) -> El {
    el().absolute(x, y)
        .size(w, h)
        .center()
        .child(txt(t, size, c))
}
fn left(x: f32, y: f32, t: impl Into<String>, size: f32, c: Color) -> El {
    txt(t, size, c).absolute(x, y)
}
fn right(x: f32, y: f32, w: f32, t: impl Into<String>, size: f32, c: Color) -> El {
    txt(t, size, c).absolute(x, y).w(w).align(Align::End)
}
fn pct(n: Option<f64>) -> String {
    n.map_or_else(|| "—".into(), |v| format!("{v:.0}%"))
}
fn pressure(s: &Sample) -> (&'static str, Color) {
    match s.pressure {
        Some(1) => ("正常", mint()),
        Some(2) => ("警告", amber()),
        Some(4) => ("严重", tone([1., 0.39, 0.37], [0.57, 0.01, 0.025])),
        _ => ("未知", muted()),
    }
}
fn values(s: &Sample) -> [String; 4] {
    let net = |i: usize| {
        let (v, u) = rate(s.net.map(|a| a[i]));
        format!("{v} {u}")
    };
    [
        pct(s.cpu),
        pct(s.memory.map(|m| m.percent())),
        net(0),
        net(1),
    ]
}
#[path = "detail.rs"]
mod panel;
#[path = "settings.rs"]
pub(super) mod preferences;
#[path = "hud.rs"]
mod window;
pub(super) use window::fingerprint;
pub(super) fn view(s: &Model, _: &mut Cx<Model>) -> El {
    LIGHT.with(|b| b.set(s.prefs.theme == 1 || (s.prefs.theme == 2 && s.light)));
    let empty = Sample::default();
    let sample = s.history.0.back().unwrap_or(&empty);
    match s.role {
        0 => window::hud(s, sample),
        1 => panel::detail(s, sample),
        _ => preferences::settings(s),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pressure_labels_and_colors() {
        let states = [Some(1), Some(2), Some(4), None].map(|value| {
            pressure(&Sample {
                pressure: value,
                ..Default::default()
            })
        });
        assert_eq!(states.map(|s| s.0), ["正常", "警告", "严重", "未知"]);
        for (i, (_, a)) in states.iter().enumerate() {
            for (_, b) in &states[..i] {
                assert_ne!((a.r, a.g, a.b), (b.r, b.g, b.b));
            }
        }
        assert_eq!(
            pressure(&Sample {
                pressure: Some(3),
                ..Default::default()
            })
            .0,
            "未知"
        );
    }
}
