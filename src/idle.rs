//! Сколько геймпад лежит без дела.

use crate::ds4::PadState;
use std::time::{Duration, Instant};

/// Стик или курок сдвинулся хотя бы на столько делений из 256: дрожание старого стика не считается.
const MOVED: u8 = 10;
/// Поворот корпуса: в руках гироскоп дрожит сильнее, на столе слабее.
const TURNED: u16 = 120;

pub struct Idle {
    last: PadState,
    since: Instant,
}

impl Idle {
    pub fn new(now: Instant) -> Self {
        Self { last: PadState::default(), since: now }
    }

    /// Принимает отсчёт и возвращает, сколько геймпад не трогают. В руках он не отдыхает, даже если
    /// кнопки не нажимают: человек смотрит ролик в игре.
    pub fn step(&mut self, s: &PadState, now: Instant) -> Duration {
        let (a, b) = (s, &self.last);
        let axes = |s: &PadState| [s.lx, s.ly, s.rx, s.ry, s.l2, s.r2];
        let moved = axes(a).iter().zip(axes(b)).any(|(x, y)| x.abs_diff(y) > MOVED);
        let turned = match (a.gyro, b.gyro) {
            (Some(x), Some(y)) => x.iter().zip(y).any(|(x, y)| x.abs_diff(y) > TURNED),
            (x, y) => x.is_some() != y.is_some(),
        };
        let held = a.buttons != 0 || a.touch != [None; 2];
        if moved || turned || held || a.buttons != b.buttons {
            (self.last, self.since) = (*s, now);
        }
        now.duration_since(self.since)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ds4::Btn;

    fn sec(t: Instant, n: u64) -> Instant {
        t + Duration::from_secs(n)
    }

    #[test]
    fn lying_pad_is_idle_and_any_touch_wakes_it() {
        let t = Instant::now();
        let mut i = Idle::new(t);
        let rest = PadState { lx: 130, gyro: Some([40, 50, 30]), ..Default::default() };
        i.step(&rest, t);
        let noise = PadState { lx: 133, gyro: Some([70, 20, 60]), ..rest };
        assert_eq!(i.step(&noise, sec(t, 100)), Duration::from_secs(100));
        let mut press = rest;
        press.set(Btn::Cross, true);
        assert_eq!(i.step(&press, sec(t, 200)), Duration::ZERO);
        // Зажатая кнопка — тоже дело.
        assert_eq!(i.step(&press, sec(t, 300)), Duration::ZERO);
        i.step(&rest, sec(t, 301));
        assert_eq!(i.step(&rest, sec(t, 311)), Duration::from_secs(10));
        assert_eq!(i.step(&PadState { rx: 200, ..rest }, sec(t, 400)), Duration::ZERO);
    }

    #[test]
    fn pad_in_hands_is_not_idle() {
        let t = Instant::now();
        let mut i = Idle::new(t);
        for n in 0..600u64 {
            let g = if n % 5 == 0 { 300 } else { 20 };
            i.step(&PadState { gyro: Some([g, 0, 0]), ..Default::default() }, sec(t, n));
        }
        let s = PadState { gyro: Some([20, 0, 0]), ..Default::default() };
        assert!(i.step(&s, sec(t, 600)) < Duration::from_secs(6));
    }
}
