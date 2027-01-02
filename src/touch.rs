//! Тачпад как мышь: движение пальцев превращается в действия мыши Windows.

use crate::ds4::Finger;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

/// Касание короче этого — щелчок.
const TAP_MS: u32 = 220;
/// Палец, сдвинувшийся меньше, стоит на месте (ширина тачпада 1920).
const SLOP: f32 = 30.0;
/// Шаг прокрутки: четверть щелчка колеса.
const WHEEL_STEP: i32 = 30;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Move(i32, i32),
    Left(bool),
    Right(bool),
    Wheel(i32),
    WheelSide(i32),
}

/// Настройки на один отсчёт.
#[derive(Clone, Copy, Debug)]
pub struct Rules {
    /// Скорость курсора, 1.0 — обычная.
    pub speed: f32,
    /// Скорость прокрутки, 1.0 — обычная.
    pub scroll: f32,
    /// Щелчок касанием.
    pub tap: bool,
    /// Щелчок нажатием на тачпад.
    pub press: bool,
}

#[derive(Default)]
pub struct Mouse {
    last: [Option<Finger>; 2],
    /// Когда начато касание, сколько пройдено и сколько пальцев было.
    began: u32,
    travel: f32,
    fingers: usize,
    /// Во время касания нажимали на тачпад: щелчок касанием уже не нужен.
    clicked: bool,
    held: Option<bool>, // true — правая кнопка
    rest: [f32; 2],
    wheel: [f32; 2],
    /// Сглаженная скорость пальца: отчёты по Bluetooth приходят пачками.
    pace: f32,
}

impl Mouse {
    /// Новый отсчёт; `now` в миллисекундах, `dt` — от прошлого отсчёта.
    pub fn step(&mut self, touch: [Option<Finger>; 2], pressed: bool, r: Rules, now: u32, dt: f32) -> Vec<Action> {
        let mut out = Vec::new();
        let count = touch.iter().flatten().count();
        if count > 0 && self.fingers == 0 {
            (self.began, self.travel, self.clicked) = (now, 0.0, false);
            (self.rest, self.wheel, self.pace) = ([0.0; 2], [0.0; 2], 0.0);
        }
        self.fingers = if count == 0 { self.fingers } else { self.fingers.max(count) };

        if pressed && r.press && self.held.is_none() {
            let right = count == 2;
            self.held = Some(right);
            self.clicked = true;
            out.push(if right { Action::Right(true) } else { Action::Left(true) });
        } else if !(pressed && r.press) {
            self.release(&mut out);
        }
        self.clicked |= pressed; // нажатие, отданное кнопке Xbox, тоже не касание

        // Сдвиг пальцев, которые были на тачпаде и в прошлый раз.
        let moved: Vec<(f32, f32)> = touch
            .iter()
            .flatten()
            .filter_map(|f| {
                let old = self.last.iter().flatten().find(|o| o.id == f.id)?;
                Some((f.x as f32 - old.x as f32, f.y as f32 - old.y as f32))
            })
            .collect();
        if let Some(d) = moved.iter().map(|d| d.0.hypot(d.1)).reduce(f32::max) {
            self.travel += d;
        }
        if self.travel > SLOP / 3.0 {
            match (self.fingers, moved.as_slice()) {
                (1, [d]) => {
                    // Быстрое движение проходит дальше, медленное остаётся точным.
                    let dt = dt.clamp(1.0, 50.0);
                    self.pace += (d.0.hypot(d.1) / dt - self.pace) * (dt / 25.0).min(1.0);
                    let k = r.speed * (0.45 + 0.9 * (self.pace / 6.0).min(1.0));
                    let (x, y) = (take(&mut self.rest[0], d.0 * k, 1), take(&mut self.rest[1], d.1 * k, 1));
                    if (x, y) != (0, 0) {
                        out.push(Action::Move(x, y));
                    }
                }
                // Содержимое едет за пальцами, как на тачпаде ноутбука.
                (2, [a, b]) => {
                    let (x, y) = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
                    let up = take(&mut self.wheel[1], y * r.scroll, WHEEL_STEP);
                    let side = take(&mut self.wheel[0], -x * r.scroll, WHEEL_STEP);
                    if up != 0 && y.abs() >= x.abs() {
                        out.push(Action::Wheel(up));
                    } else if side != 0 && x.abs() > y.abs() {
                        out.push(Action::WheelSide(side));
                    }
                }
                _ => {}
            }
        }

        if count == 0 && self.fingers > 0 {
            if r.tap && !self.clicked && self.travel < SLOP && now.wrapping_sub(self.began) < TAP_MS {
                let press = if self.fingers == 2 { Action::Right } else { Action::Left };
                out.extend([press(true), press(false)]);
            }
            self.fingers = 0;
        }
        self.last = touch;
        out
    }

    /// Отпускает зажатую кнопку мыши: при выключении режима или обрыве связи.
    pub fn stop(&mut self) -> Vec<Action> {
        let mut out = Vec::new();
        self.release(&mut out);
        *self = Self::default();
        out
    }

    fn release(&mut self, out: &mut Vec<Action>) {
        match self.held.take() {
            Some(true) => out.push(Action::Right(false)),
            Some(false) => out.push(Action::Left(false)),
            None => {}
        }
    }
}

/// Копит дробный сдвиг и отдаёт его кратными `unit` порциями.
fn take(rest: &mut f32, add: f32, unit: i32) -> i32 {
    *rest += add;
    let n = (*rest / unit as f32).trunc() as i32 * unit;
    *rest -= n as f32;
    n
}

pub fn send(actions: &[Action]) {
    for a in actions {
        let (dx, dy, data, flags) = match *a {
            Action::Move(x, y) => (x, y, 0, MOUSEEVENTF_MOVE),
            Action::Left(on) => (0, 0, 0, if on { MOUSEEVENTF_LEFTDOWN } else { MOUSEEVENTF_LEFTUP }),
            Action::Right(on) => (0, 0, 0, if on { MOUSEEVENTF_RIGHTDOWN } else { MOUSEEVENTF_RIGHTUP }),
            Action::Wheel(n) => (0, 0, n, MOUSEEVENTF_WHEEL),
            Action::WheelSide(n) => (0, 0, n, MOUSEEVENTF_HWHEEL),
        };
        let mi = MOUSEINPUT { dx, dy, mouseData: data as _, dwFlags: flags, time: 0, dwExtraInfo: 0 };
        let input = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } };
        unsafe { SendInput(1, &input, size_of::<INPUT>() as i32) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Action::*;

    const RULES: Rules = Rules { speed: 1.0, scroll: 1.0, tap: true, press: true };

    fn f(id: u8, x: u16, y: u16) -> Option<Finger> {
        Some(Finger { id, x, y })
    }

    /// Отсчёты каждые 10 мс.
    fn run(m: &mut Mouse, r: Rules, frames: &[([Option<Finger>; 2], bool)]) -> Vec<Action> {
        frames.iter().enumerate().flat_map(|(i, (t, p))| m.step(*t, *p, r, i as u32 * 10, 10.0)).collect()
    }

    #[test]
    fn tap_clicks_and_two_finger_tap_is_right() {
        let one = [([f(1, 500, 300), None], false), ([f(1, 503, 301), None], false), ([None; 2], false)];
        assert_eq!(run(&mut Mouse::default(), RULES, &one), [Left(true), Left(false)]);
        assert_eq!(run(&mut Mouse::default(), Rules { tap: false, ..RULES }, &one), []);
        let two = [([f(1, 500, 300), None], false), ([f(1, 500, 300), f(2, 900, 300)], false), ([None; 2], false)];
        assert_eq!(run(&mut Mouse::default(), RULES, &two), [Right(true), Right(false)]);
    }

    #[test]
    fn long_touch_is_not_a_tap() {
        let mut m = Mouse::default();
        assert_eq!(run(&mut m, RULES, &[([f(1, 5, 5), None], false); 40]), []);
        assert_eq!(m.step([None; 2], false, RULES, 400, 10.0), []);
    }

    #[test]
    fn swipe_moves_without_click_and_scales_with_speed() {
        let path: Vec<_> =
            (0..10).map(|i| ([f(1, 100 + i * 40, 200), None], false)).chain([([None; 2], false)]).collect();
        let far = |speed| {
            let a = run(&mut Mouse::default(), Rules { speed, ..RULES }, &path);
            assert!(a.iter().all(|a| matches!(a, Move(_, 0))), "{a:?}");
            a.iter().map(|a| if let Move(x, _) = a { *x } else { 0 }).sum::<i32>()
        };
        assert!(far(1.0) > 200);
        assert!((far(2.0) - 2 * far(1.0)).abs() <= 2);
    }

    #[test]
    fn new_finger_does_not_jump() {
        let mut m = Mouse::default();
        run(&mut m, RULES, &[([f(1, 100, 100), None], false), ([f(1, 200, 100), None], false)]);
        assert_eq!(m.step([f(2, 1800, 900), None], false, RULES, 30, 10.0), []);
    }

    #[test]
    fn two_fingers_scroll_and_leftover_finger_stays_put() {
        let mut m = Mouse::default();
        let scroll = |m: &mut Mouse, r: Rules| -> i32 {
            let path: Vec<_> = (0..20).map(|i| ([f(1, 500, 100 + i * 20), f(2, 900, 100 + i * 20)], false)).collect();
            run(m, r, &path).iter().map(|a| if let Wheel(n) = a { *n } else { panic!("{a:?}") }).sum()
        };
        let total = scroll(&mut m, RULES);
        assert!((330..=390).contains(&total), "{total}");
        // Скорость курсора прокрутку не меняет, у неё своя.
        assert_eq!(scroll(&mut Mouse::default(), Rules { speed: 3.0, ..RULES }), total);
        let fast = scroll(&mut Mouse::default(), Rules { scroll: 2.0, ..RULES });
        assert!((fast - 2 * total).abs() <= WHEEL_STEP, "{fast}");
        for i in 0..5u16 {
            assert_eq!(m.step([f(1, 500 + i * 50, 500), None], false, RULES, 300, 10.0), []);
        }
    }

    #[test]
    fn press_holds_button_and_never_sticks() {
        let mut m = Mouse::default();
        let at = [f(1, 500, 300), None];
        assert_eq!(m.step(at, true, RULES, 0, 10.0), [Left(true)]);
        assert_eq!(m.step(at, true, RULES, 10, 10.0), []);
        assert_eq!(m.stop(), [Left(false)]);
        assert_eq!(m.stop(), []);
        m.step(at, true, RULES, 0, 10.0);
        // Нажатие уже сработало, касание второй раз не щёлкает.
        assert_eq!(m.step([None; 2], false, RULES, 50, 10.0), [Left(false)]);
        // Нажатие отдано кнопке Xbox: мышь не щёлкает.
        let xbox = Rules { press: false, ..RULES };
        let mut m = Mouse::default();
        assert_eq!(m.step(at, true, xbox, 0, 10.0), []);
        // И после быстрого нажатия не принимает его за касание.
        assert_eq!(m.step([None; 2], false, xbox, 50, 10.0), []);
    }
}
