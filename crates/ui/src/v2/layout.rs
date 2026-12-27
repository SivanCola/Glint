use super::*;
use monitor_metrics::ALL;

#[derive(Clone, Copy)]
pub struct Cell {
    pub m: Metric,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
pub fn zoom(p: &Preferences) -> f32 {
    [0.92, 1., 1.2][p.font as usize]
}
fn width(m: Metric, mini: bool, layout: u8) -> f32 {
    let (normal, small) = match (layout, m) {
        (2, _) => (176., 142.),
        (1, Network) => (218., 172.),
        (1, Temperature | Fan) => (153., 128.),
        (1, Memory) => (135., 110.),
        (1, _) => (108., 89.),
        (_, Cpu | Gpu) => (70., 49.),
        (_, Memory) => (73., 52.),
        (_, Network) => (117., 89.),
        (_, Fan) => (116., 94.),
        (_, Temperature) => (92., 72.),
        _ => (78., 56.),
    };
    if mini { small } else { normal }
}
pub fn cells(p: &Preferences) -> Vec<Cell> {
    let mut out = vec![];
    let mut x = 0.;
    let mut y = 0.;
    let scale = zoom(p);
    for m in p.order.map(|i| ALL[i as usize]) {
        if !m.enabled(p.shown) {
            continue;
        }
        let w = (scale * width(m, p.mini, p.layout)).round();
        let base = match (p.layout, m, p.mini) {
            (0, _, true) | (2, Network, true) => 40.,
            (0, _, false) | (2, Network, false) => 58.,
            (_, _, true) => 29.,
            _ => 37.,
        };
        let h = (base * scale).round();
        out.push(Cell { m, x, y, w, h });
        if p.layout == 2 {
            y += h;
        } else {
            x += w;
        }
    }
    out
}
pub fn size(p: &Preferences) -> (f32, f32) {
    let cell = cells(p).pop().expect("validated nonempty HUD");
    (cell.x + cell.w, cell.y + cell.h)
}
pub fn hit(x: f64, y: f64, p: &Preferences) -> Option<Metric> {
    cells(p)
        .into_iter()
        .find(|c| {
            x >= c.x as f64 && y >= c.y as f64 && x < (c.x + c.w) as f64 && y < (c.y + c.h) as f64
        })
        .map(|c| c.m)
}
pub fn fit(mut p: Preferences, available: (f64, f64)) -> Preferences {
    for step in 0..3 {
        let (w, h) = size(&p);
        if w as f64 + 24. <= available.0 && h as f64 + 24. <= available.1 {
            break;
        }
        match step {
            0 => p.mini = true,
            1 => p.layout = 2,
            _ => p.font = 0,
        }
    }
    p
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layouts_and_hits() {
        for mini in [false, true] {
            for font in 0..3 {
                for layout in 0..3 {
                    for shown in 1u8..=255 {
                        if shown & 8 != 0 || shown.count_ones() > 4 {
                            continue;
                        }
                        let p = Preferences {
                            mini,
                            font,
                            layout,
                            shown,
                            ..Default::default()
                        };
                        let (w, h) = size(&p);
                        let mut area = 0.;
                        for c in cells(&p) {
                            area += c.w * c.h;
                            assert_eq!(
                                hit((c.x + c.w / 2.) as f64, (c.y + c.h / 2.) as f64, &p),
                                Some(c.m)
                            );
                        }
                        assert_eq!(area, w * h);
                        assert_eq!(hit(w as f64, h as f64, &p), None);
                    }
                }
            }
        }
    }
    #[test]
    fn legacy_and_narrow() {
        assert_eq!(size(&Preferences::default()), (260., 58.));
        assert_eq!(
            size(&Preferences {
                mini: true,
                ..Default::default()
            }),
            (190., 40.)
        );
        let p = Preferences {
            layout: 1,
            shown: 23,
            ..Default::default()
        };
        assert_eq!(fit(p, (260., 800.)).layout, 2);
    }
}
