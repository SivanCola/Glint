use super::colors::*;
use super::*;
use glint_metrics::{Sample, rate};
use rune::{Align, Color, Cx, El, TextStyle, el, text};
fn surface((w, h): (f32, f32), radius: f32, opacity: f32) -> El {
    el().size(w, h)
        .fill(bg().alpha(opacity))
        .radius(radius)
        .border(1., ink().alpha(0.1))
}
// Native materials replace the fallback fill. Keep the palette wash in a
// separate child so it also works with the CPU renderer's transparent layer.
fn native_surface((w, h): (f32, f32), radius: f32, effect: Effect) -> El {
    let native = if effect == Effect::Frosted {
        rune::SystemMaterial::Popover
    } else {
        rune::SystemMaterial::Glass
    };
    // Clear glass can sample nearly black content even with Aqua selected.
    // Give dark ink a light floor while keeping the system refraction visible.
    let wash = match (effect, colors().light) {
        (Effect::Clear, true) => 0.62,
        (Effect::Clear, false) => 0.36,
        (Effect::Regular, _) => 0.48,
        _ => 0.38,
    };
    el().size(w, h)
        .radius(radius)
        .fill(bg())
        .system_material(native)
        .child(
            rect(0., 0., w, h, bg().alpha(wash))
                .radius(radius)
                .border(1., ink().alpha(0.12)),
        )
}

// Only the interactive band exposes the native backdrop. The title (settings)
// and everything below the toolbar are opaque, including the chart grid.
fn panel_surface((w, h): (f32, f32), top: f32, bottom: f32) -> El {
    let effect = colors().effect;
    if !effect.native() {
        return surface(
            (w, h),
            18.,
            if top == 0. && effect != Effect::Opaque {
                0.985
            } else {
                1.
            },
        );
    }
    let mut panel = el().size(w, h);
    if top > 0. {
        panel = panel
            .child(rect(0., 0., w, top, bg()).radius(18.))
            .child(rect(0., top - 18., w, 18., bg()));
    }
    let radius = if top == 0. { 18. } else { 0. };
    panel
        .child(native_surface((w, bottom - top + radius), radius, effect).absolute(0., top))
        .child(rect(0., bottom, w, h - bottom, bg()).radius(18.))
        .child(rect(0., bottom, w, 18., bg()))
        .child(rect(0., bottom - 1., w, 1., divider()))
        .child(
            rect(0., 0., w, h, Color::TRANSPARENT)
                .border(1., ink().alpha(0.1))
                .radius(18.),
        )
}

fn rect(x: f32, y: f32, w: f32, h: f32, c: Color) -> El {
    el().absolute(x, y).size(w, h).fill(c)
}
fn txt(t: impl Into<String>, size: f32, color: Color) -> El {
    let glyphs = text(t.into())
        .font(TextStyle::new(size, 490.).features("'tnum' 1"))
        .color(color);
    if colors().minimal {
        glyphs.text_stroke(0.9, bg().alpha(0.88))
    } else {
        glyphs
    }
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
        Some(1) => ("正常", healthy()),
        Some(2) => ("警告", warning()),
        Some(4) => ("严重", critical()),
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
pub(super) fn view(s: &Model, cx: &mut Cx<Model>) -> El {
    let region = cx
        .window_key()
        .and_then(|key| key.strip_prefix("copy-"))
        .and_then(|n| n.parse::<u32>().ok())
        .map_or(s.role as u32, |n| n + 2);
    let mut colors = Colors::for_window(&s.prefs, s.light, s.role == 0);
    colors.effect = s.effects.resolve(region, &s.prefs);
    colors.minimal = colors.effect == Effect::Minimal && s.role == 0;
    if colors.effect == Effect::Clear && s.role == 0 {
        colors.muted = colors.fg;
    }
    events::material(
        region,
        if colors.effect.native() {
            colors.effect as u8
        } else {
            0
        },
        colors.light,
    );
    with_colors(colors, || {
        let empty = Sample::default();
        let sample = s.history.0.back().unwrap_or(&empty);
        match s.role {
            0 => window::hud(s, sample),
            1 => panel::detail(s, sample),
            _ => preferences::settings(s),
        }
    })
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
