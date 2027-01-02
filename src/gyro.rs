//! Гироскоп как мышь: поворот геймпада двигает курсор.

use crate::touch::Action;

/// Градусов в секунду на единицу датчика: одинаково у DualShock 4, DualSense и GPS13B.
const DEGREES: f32 = 1.0 / 16.2;
/// Точек экрана на градус поворота при обычной скорости.
const PIXELS: f32 = 18.0;
/// Медленнее этого, градусов в секунду, движение приглушается: рука всегда немного дрожит.
const CALM: f32 = 2.0;
/// Геймпад лежит неподвижно, если за `REST` миллисекунд показания разошлись не больше чем на `SPREAD`.
const REST: f32 = 800.0;
const SPREAD: i16 = 60;
/// Дальше этого ноль датчика не уходит: медленный ровный поворот за покой не примем.
const MAX_BIAS: f32 = 160.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rules {
    /// Скорость курсора, 1.0 — обычная.
    pub speed: f32,
    /// Вверх и вниз наоборот.
    pub flip: bool,
}

#[derive(Default)]
pub struct Gyro {
    /// Что датчик показывает в покое.
    bias: [f32; 3],
    /// Наименьшие и наибольшие показания, сумма, число отсчётов и длительность с начала покоя.
    low: [i16; 3],
    high: [i16; 3],
    sum: [f32; 3],
    count: u32,
    time: f32,
    rest: [f32; 2],
}

impl Gyro {
    /// Новый отсчёт; `dt` в миллисекундах. Ноль датчика уточняется и тогда, когда мышь выключена.
    pub fn step(&mut self, raw: [i16; 3], rules: Option<Rules>, dt: f32) -> Option<Action> {
        // После долгого перерыва неизвестно, что было в промежутке.
        let dt = if dt > 100.0 { 0.0 } else { dt };
        self.settle(raw, dt);
        let Some(r) = rules else {
            self.rest = [0.0; 2];
            return None;
        };
        let turn = |i: usize| (raw[i] as f32 - self.bias[i]) * DEGREES;
        let (up, left) = (turn(0), turn(1));
        let pace = up.hypot(left);
        let k = (pace / CALM).min(1.0) * r.speed * PIXELS * dt / 1000.0;
        self.rest[0] -= left * k;
        self.rest[1] += if r.flip { up } else { -up } * k;
        let whole = self.rest.map(f32::trunc);
        self.rest = [self.rest[0] - whole[0], self.rest[1] - whole[1]];
        (whole != [0.0; 2]).then_some(Action::Move(whole[0] as i32, whole[1] as i32))
    }

    fn settle(&mut self, raw: [i16; 3], dt: f32) {
        if self.count == 0 {
            (self.low, self.high, self.sum, self.time) = (raw, raw, [0.0; 3], 0.0);
        }
        for (i, v) in raw.into_iter().enumerate() {
            (self.low[i], self.high[i]) = (self.low[i].min(v), self.high[i].max(v));
            self.sum[i] += v as f32;
        }
        self.count += 1;
        self.time += dt;
        if (0..3).any(|i| self.high[i].saturating_sub(self.low[i]) > SPREAD) {
            self.count = 0;
        } else if self.time >= REST {
            let mean = self.sum.map(|s| s / self.count as f32);
            if mean.iter().all(|m| m.abs() < MAX_BIAS) {
                self.bias = mean;
            }
            self.count = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ON: Option<Rules> = Some(Rules { speed: 1.0, flip: false });

    /// Отсчёты каждые 4 мс; сумма сдвигов курсора.
    fn run(g: &mut Gyro, raw: [i16; 3], count: u32, r: Option<Rules>) -> (i32, i32) {
        (0..count).filter_map(|_| g.step(raw, r, 4.0)).fold((0, 0), |s, a| match a {
            Action::Move(x, y) => (s.0 + x, s.1 + y),
            a => panic!("{a:?}"),
        })
    }

    #[test]
    fn turning_moves_the_cursor_the_same_way() {
        // Секунда со скоростью 90 градусов в секунду.
        let v = (90.0 / DEGREES) as i16;
        let want = (90.0 * PIXELS) as i32;
        let near =
            |got: (i32, i32), x: i32, y: i32| assert!((got.0 - x).abs() < 20 && (got.1 - y).abs() < 20, "{got:?}");
        near(run(&mut Gyro::default(), [0, -v, 0], 250, ON), want, 0);
        near(run(&mut Gyro::default(), [v, 0, 0], 250, ON), 0, -want);
        near(run(&mut Gyro::default(), [v, 0, 0], 250, Some(Rules { speed: 2.0, flip: true })), 0, want * 2);
        assert_eq!(run(&mut Gyro::default(), [v, v, 0], 250, None), (0, 0));
    }

    #[test]
    fn resting_pad_does_not_drift() {
        let mut g = Gyro::default();
        // Ноль GPS13B смещён примерно так.
        run(&mut g, [42, 52, 37], 500, None);
        assert_eq!(run(&mut g, [42, 52, 37], 5000, ON), (0, 0));
        // Ровный поворот быстрее смещения нуля покоем не считается.
        run(&mut g, [800, 0, 0], 500, None);
        assert_eq!(run(&mut g, [42, 52, 37], 5000, ON), (0, 0));
    }

    #[test]
    fn long_gap_does_not_jump() {
        assert_eq!(Gyro::default().step([0, -30000, 0], ON, 3000.0), None);
    }
}
