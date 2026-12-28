//! Фигуры Material 3 Expressive и пружины. У всех фигур поровну точек на одних и тех же
//! углах, поэтому одна плавно превращается в другую.

use std::f32::consts::TAU;

/// Радиусы контура от центра, по кругу от верхней точки по часовой стрелке.
pub type Radii = Vec<f32>;

/// Круг с `lobes` мягкими волнами по краю.
pub fn cookie(points: usize, lobes: u32, r: f32, wave: f32) -> Radii {
    (0..points).map(|i| r * (1.0 + wave * (lobes as f32 * i as f32 / points as f32 * TAU).cos())).collect()
}

/// Прямоугольник со скруглёнными углами.
pub fn rounded(points: usize, w: f32, h: f32, corner: f32) -> Radii {
    let q = corner.min(w / 2.0).min(h / 2.0);
    (0..points)
        .map(|i| {
            let a = i as f32 / points as f32 * TAU;
            let (s, c) = (a.sin().abs(), a.cos().abs());
            let (mut lo, mut hi) = (0.0, w + h);
            for _ in 0..20 {
                let r = (lo + hi) / 2.0;
                let (x, y) = (r * s - w / 2.0 + q, r * c - h / 2.0 + q);
                if x.max(0.0).hypot(y.max(0.0)) + x.max(y).min(0.0) < q {
                    lo = r;
                } else {
                    hi = r;
                }
            }
            lo
        })
        .collect()
}

/// Точка контура относительно центра.
pub fn point(i: usize, points: usize, r: f32, turn: f32) -> (f32, f32) {
    let a = i as f32 / points as f32 * TAU + turn;
    (r * a.sin(), -r * a.cos())
}

/// Пружина из Material 3 Expressive: жёсткость и затухание вместо длительности.
#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub x: f32,
    pub v: f32,
}

#[derive(Clone, Copy)]
pub struct Kind {
    stiffness: f32,
    damping: f32,
}
/// Мелкие детали: заметно перескакивает цель и возвращается.
pub const FAST: Kind = Kind { stiffness: 800.0, damping: 0.6 };
pub const SLOW: Kind = Kind { stiffness: 200.0, damping: 0.8 };
/// Цвета: без перескока.
pub const COLOR: Kind = Kind { stiffness: 380.0, damping: 1.0 };

impl Spring {
    pub fn at(x: f32) -> Self {
        Self { x, v: 0.0 }
    }

    /// Двигает к цели на `dt` секунд; `false`, когда остановилась.
    pub fn step(&mut self, to: f32, kind: Kind, dt: f32) -> bool {
        // Мелкий шаг держит расчёт устойчивым и при редких кадрах.
        let n = (dt / 0.004).ceil().clamp(1.0, 60.0);
        let h = dt.min(0.24) / n;
        for _ in 0..n as u32 {
            let force = kind.stiffness * (to - self.x) - 2.0 * kind.damping * kind.stiffness.sqrt() * self.v;
            self.v += force * h;
            self.x += self.v * h;
        }
        if (to - self.x).abs() < 0.001 && self.v.abs() < 0.01 {
            *self = Self::at(to);
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounded_box_touches_its_sides() {
        let r = rounded(96, 80.0, 20.0, 10.0);
        assert!((r[0] - 10.0).abs() < 0.01 && (r[24] - 40.0).abs() < 0.01);
        assert!(rounded(96, 30.0, 30.0, 15.0).iter().all(|v| (v - 15.0).abs() < 0.01));
    }

    #[test]
    fn springs_settle_at_any_frame_rate() {
        for kind in [FAST, SLOW, COLOR] {
            for dt in [0.001, 0.016, 0.05, 3.0] {
                let mut s = Spring::at(0.0);
                let mut t = 0.0;
                while s.step(1.0, kind, dt) {
                    t += dt;
                    assert!(t < 200.0 && s.x.abs() < 2.0, "dt={dt} x={}", s.x);
                }
                assert_eq!(s.x, 1.0);
            }
        }
    }

    #[test]
    fn fast_spring_overshoots_and_colour_does_not() {
        let peak = |k| {
            let mut s = Spring::at(0.0);
            (0..500).fold(0.0f32, |m, _| {
                s.step(1.0, k, 0.004);
                m.max(s.x)
            })
        };
        assert!(peak(FAST) > 1.05);
        assert!(peak(COLOR) < 1.01);
    }
}
