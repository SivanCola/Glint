//! Global logical points, origin at the top left of the primary screen.
use crate::events::Preferences;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Screen {
    pub id: u32,
    pub scale: f64,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}
unsafe extern "C" {
    fn mon_screens(dst: *mut Screen, max: usize) -> usize;
}
pub fn screens() -> Vec<Screen> {
    let mut out = [Screen::default(); 32];
    // SAFETY: synchronous, bounded writes to repr(C) records.
    let n = unsafe { mon_screens(out.as_mut_ptr(), out.len()) };
    out[..n].to_vec()
}
pub fn selected(screens: &[Screen], id: u32) -> Option<Screen> {
    screens
        .iter()
        .find(|s| s.id == id)
        .or_else(|| screens.first())
        .copied()
}
impl Screen {
    fn limits(self, (w, h): (f32, f32)) -> [f64; 4] {
        let dx = (self.w - w as f64).max(0.);
        let dy = (self.h - h as f64).max(0.);
        let mx = 12_f64.min(dx / 2.);
        let my = 12_f64.min(dy / 2.);
        [self.x + mx, self.y + my, dx - 2. * mx, dy - 2. * my]
    }
    pub fn place(self, p: &Preferences, size: (f32, f32)) -> (f64, f64) {
        let [x, y, w, h] = self.limits(size);
        let (a, b) = match p.corner {
            1 => (0., 0.),
            2 => (1., 0.),
            3 => (0., 1.),
            4 => (1., 1.),
            _ => p.relative.unwrap_or_else(|| {
                let (px, py) = p.position.unwrap_or((x + w, y));
                ((px - x) / w.max(1.), (py - y) / h.max(1.))
            }),
        };
        (
            (x + a.clamp(0., 1.) * w).round(),
            (y + b.clamp(0., 1.) * h).round(),
        )
    }
    pub fn remember(self, p: &mut Preferences, size: (f32, f32), pos: (f64, f64)) {
        let [x, y, w, h] = self.limits(size);
        let (a, b) = (
            ((pos.0 - x) / w.max(1.)).clamp(0., 1.),
            ((pos.1 - y) / h.max(1.)).clamp(0., 1.),
        );
        p.relative = Some((a, b));
        p.position = Some(pos);
        p.display = self.id;
        p.corner = match (a, b) {
            (0., 0.) => 1,
            (1., 0.) => 2,
            (0., 1.) => 3,
            (1., 1.) => 4,
            _ => 0,
        };
    }
}
pub fn containing(screens: &[Screen], (x, y): (f64, f64)) -> Option<Screen> {
    screens.iter().copied().min_by(|a, b| {
        let d = |s: Screen| (x - x.clamp(s.x, s.x + s.w)).hypot(y - y.clamp(s.y, s.y + s.h));
        d(*a).total_cmp(&d(*b))
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reconnect() {
        let main = Screen {
            id: 1,
            scale: 2.,
            x: 0.,
            y: 34.,
            w: 1728.,
            h: 1000.,
        };
        let size = (260., 58.);
        for x in [-1920., 1728.] {
            let ext = Screen {
                id: 2,
                scale: 1.,
                x,
                y: -110.,
                w: 1920.,
                h: 1080.,
            };
            let mut p = Preferences::default();
            ext.remember(&mut p, size, (x + 118., -60.));
            assert_eq!(containing(&[main, ext], (x + 50., 0.)), Some(ext));
            for _ in 0..10 {
                let fallback = selected(&[main], p.display).unwrap();
                let (a, b) = fallback.place(&p, size);
                assert!((12. ..=1456.).contains(&a) && (46. ..=964.).contains(&b));
                for screens in [[main, ext], [ext, main]] {
                    assert_eq!(
                        selected(&screens, p.display).unwrap().place(&p, size),
                        (x + 118., -60.)
                    );
                }
            }
            for (c, expected) in [
                (1, (x + 12., -98.)),
                (2, (x + 1648., -98.)),
                (3, (x + 12., 900.)),
                (4, (x + 1648., 900.)),
            ] {
                p.corner = c;
                assert_eq!(ext.place(&p, size), expected);
            }
        }
    }
}
