//! A palette is resolved once at the start of each Rune surface render.
use super::{Effect, Material, Palette, Preferences};
use rune::Color;
use std::cell::Cell;

#[derive(Clone, Copy)]
pub(super) struct Colors {
    pub bg: Color,
    pub fg: Color,
    pub muted: Color,
    pub accent: Color,
    pub secondary: Color,
    pub light: bool,
    pub minimal: bool,
    pub effect: Effect,
}

impl Colors {
    pub fn resolve(name: Palette, light: bool) -> Self {
        use Palette::*;
        // sRGB: surface, primary text, labels, selection/download, upload.
        let hex = match (name, light) {
            (Glint, false) => [0x14212d, 0xfafcff, 0xb6c6d0, 0x84ecd3, 0xd4dfff],
            (Glint, true) => [0xf9fcff, 0x162836, 0x4a5d6f, 0x00765e, 0x4b61c1],
            (Graphite, false) => [0x202124, 0xf9fafb, 0xc3c6cc, 0xf2f4f7, 0xb2bfca],
            (Graphite, true) => [0xf4f4f5, 0x1b1c1e, 0x535660, 0x272b31, 0x535e6b],
            (Ocean, false) => [0x0c2042, 0xf1faff, 0xadc8e4, 0x53dcff, 0xc9adff],
            (Ocean, true) => [0xecf6ff, 0x0d2547, 0x425f7e, 0x006897, 0x6741b2],
            (Sand, false) => [0x322821, 0xfff4df, 0xddc5af, 0xf1c69b, 0xa9d9d4],
            (Sand, true) => [0xfff6e5, 0x36261c, 0x72533e, 0x835124, 0x286560],
            (Iris, false) => [0x28213b, 0xfaf6ff, 0xcec1e1, 0xd3afff, 0x85e6f5],
            (Iris, true) => [0xf6f1ff, 0x241a3a, 0x61517b, 0x6540aa, 0x006e85],
            (Contrast, false) => [0x000000, 0xffffff, 0xffffff, 0x63f7ff, 0xffffff],
            (Contrast, true) => [0xffffff, 0x000000, 0x000000, 0x00449a, 0x000000],
        };
        let [bg, fg, muted, accent, secondary] = hex.map(Color::srgb);
        Self {
            bg,
            fg,
            muted,
            accent,
            secondary,
            light,
            minimal: false,
            effect: Effect::Classic,
        }
    }
    pub fn for_window(p: &Preferences, system_light: bool, hud: bool) -> Self {
        let light = p.theme == 1 || (p.theme == 2 && system_light);
        Self {
            minimal: hud && p.material == Material::Minimal,
            ..Self::resolve(p.palette, light)
        }
    }
}
// Each view builds its tree synchronously. Restore the caller's palette for
// nested renders and keep secondary windows independent of the last redraw.
thread_local! { static ACTIVE: Cell<Colors> = Cell::new(Colors::resolve(Palette::Glint,false)); }
pub(super) fn with_colors<R>(colors: Colors, render: impl FnOnce() -> R) -> R {
    let previous = ACTIVE.replace(colors);
    let result = render();
    ACTIVE.set(previous);
    result
}
pub(super) fn colors() -> Colors {
    ACTIVE.get()
}
pub(super) fn bg() -> Color {
    colors().bg
}
pub(super) fn ink() -> Color {
    colors().fg
}
pub(super) fn muted() -> Color {
    colors().muted
}
pub(super) fn accent() -> Color {
    colors().accent
}
pub(super) fn secondary() -> Color {
    colors().secondary
}
pub(super) fn divider() -> Color {
    ink().alpha(0.14)
}
pub(super) fn selected() -> Color {
    accent().alpha(0.15)
}
// Pressure remains semantic even in the monochrome palette.
pub(super) fn healthy() -> Color {
    Color::srgb(if colors().light { 0x00785d } else { 0x78e5be })
}
pub(super) fn warning() -> Color {
    Color::srgb(if colors().light { 0x933b00 } else { 0xffd175 })
}
pub(super) fn critical() -> Color {
    Color::srgb(if colors().light { 0xa41427 } else { 0xff9696 })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ratio(a: Color, b: Color) -> f32 {
        let y = |c: Color| 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b + 0.05;
        y(a).max(y(b)) / y(a).min(y(b))
    }
    #[test]
    fn labels_and_status_contrast_on_solid_surfaces() {
        for name in Palette::ALL {
            for light in [false, true] {
                let c = Colors::resolve(name, light);
                with_colors(c, || {
                    for color in [
                        ink(),
                        muted(),
                        accent(),
                        secondary(),
                        critical(),
                        warning(),
                        healthy(),
                    ] {
                        assert!(
                            ratio(color, bg()) >= 4.5,
                            "{name:?} {light} {color:?} {}",
                            ratio(color, bg())
                        );
                    }
                });
            }
        }
    }
    #[test]
    fn follows_appearance_only_when_requested() {
        for theme in 0..3 {
            let p = Preferences {
                theme,
                palette: Palette::Iris,
                material: Material::Minimal,
                ..Default::default()
            };
            for system in [false, true] {
                let hud = Colors::for_window(&p, system, true);
                let other = Colors::for_window(&p, system, false);
                assert_eq!(hud.light, [false, true, system][theme as usize]);
                assert_eq!(hud.bg, other.bg);
                assert!(hud.minimal && !other.minimal);
                assert_eq!(hud.accent, Colors::resolve(Palette::Iris, hud.light).accent);
            }
        }
    }
}
