//! Режимы подсветки геймпада.

use crate::config::Config;
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

const LOW_BATTERY: u8 = 30;
/// Период пульсации при низком заряде, секунды.
const PULSE_PERIOD: f32 = 2.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Effect {
    #[default]
    Steady,
    Breath,
    Rainbow,
    /// Цвет показывает заряд: от зелёного к красному.
    Battery,
    /// Тусклая, вспыхивает вместе с вибрацией.
    Rumble,
    Off,
}

impl Effect {
    pub const ALL: [(Effect, &'static str); 6] = [
        (Effect::Steady, "Постоянно"),
        (Effect::Breath, "Дыхание"),
        (Effect::Rainbow, "Радуга"),
        (Effect::Battery, "Заряд"),
        (Effect::Rumble, "Вибрация"),
        (Effect::Off, "Выключена"),
    ];

    pub fn moves(self) -> bool {
        matches!(self, Effect::Breath | Effect::Rainbow)
    }
}

/// От чего зависит свет в этот момент.
#[derive(Clone, Copy, Debug, Default)]
pub struct Now {
    pub battery: Option<u8>,
    pub charging: bool,
    /// Сила вибрации, 0–255.
    pub power: u8,
    pub time: f32,
}

/// Общие часы окна и геймпада, чтобы свет на экране шёл в такт с настоящим.
pub fn clock() -> f32 {
    static START: OnceLock<Instant> = OnceLock::new();
    // Полный круг через час: у большого времени f32 теряет точность.
    (START.get_or_init(Instant::now).elapsed().as_secs_f64() % 3600.0) as f32
}

/// Чистый цвет: оттенок в долях круга.
fn wheel(h: f32) -> [u8; 3] {
    [0.0, 2.0, 1.0].map(|k| {
        let x = ((h * 3.0 + k).rem_euclid(3.0) - 1.5).abs() * 2.0 - 1.0;
        (x.clamp(0.0, 1.0) * 255.0).round() as u8
    })
}

/// Свой цвет по оттенку 0–359, чуть разбавленный белым, чтобы на экране смотрелся как остальные.
pub fn hue_color(deg: u32) -> [u8; 3] {
    wheel(deg as f32 / 360.0).map(|v| (60.0 + v as f32 * 0.72).round() as u8)
}

/// Оттенок цвета, 0–359.
pub fn hue_of(color: [u8; 3]) -> u32 {
    let [r, g, b] = color.map(|v| v as f32);
    let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
    if hi == lo {
        return 0;
    }
    let h = if hi == r {
        (g - b) / (hi - lo)
    } else if hi == g {
        2.0 + (b - r) / (hi - lo)
    } else {
        4.0 + (r - g) / (hi - lo)
    };
    (h * 60.0).round().rem_euclid(360.0) as u32
}

impl Config {
    /// Пора ли мигать о низком заряде.
    pub fn low(&self, battery: Option<u8>, charging: bool) -> bool {
        self.low_battery_pulse && !charging && battery.is_some_and(|b| b <= LOW_BATTERY)
    }

    /// Меняется ли свет сам по себе.
    pub fn light_moves(&self, battery: Option<u8>, charging: bool) -> bool {
        self.effect != Effect::Off && (self.effect.moves() || self.low(battery, charging))
    }

    /// Полных кругов эффекта за час; целое число, чтобы не было скачка, когда часы идут на новый круг.
    fn turns(&self) -> f32 {
        let rate = self.light_speed as f32 / 100.0;
        let (slow, fast) = if self.effect == Effect::Rainbow { (30.0, 2.0) } else { (8.0, 1.2) };
        (3600.0 * (1.0 / slow + (1.0 / fast - 1.0 / slow) * rate * rate)).round()
    }

    /// Как часто перерисовывать свет в окне: медленному эффекту хватает редких кадров.
    pub fn light_frame(&self, battery: Option<u8>, charging: bool) -> Option<Duration> {
        if !self.light_moves(battery, charging) {
            return None;
        }
        let mut period = f32::MAX;
        if self.effect.moves() {
            period = 3600.0 / self.turns();
        }
        if self.low(battery, charging) {
            period = period.min(PULSE_PERIOD);
        }
        Some(Duration::from_secs_f32((period / 60.0).clamp(0.04, 0.1)))
    }

    /// Цвет подсветки (как на экране) и яркость 0–1.
    pub fn light(&self, now: Now) -> ([u8; 3], f32) {
        let phase = (now.time / 3600.0 * self.turns()).fract();
        let mut color = self.color;
        let mut k = match self.effect {
            Effect::Off => return (color, 0.0),
            Effect::Breath => {
                let wave = 0.5 + 0.5 * (phase * TAU).cos();
                0.05 + 0.95 * wave * wave
            }
            Effect::Rumble => 0.12 + 0.88 * now.power as f32 / 255.0,
            _ => 1.0,
        };
        match (self.effect, now.battery) {
            (Effect::Rainbow, _) => color = wheel(phase),
            (Effect::Battery, Some(b)) => color = wheel(b.saturating_sub(10).min(80) as f32 / 80.0 / 3.0),
            _ => {}
        }
        if self.low(now.battery, now.charging) {
            let wave = 0.5 + 0.5 * (now.time * TAU / PULSE_PERIOD).cos();
            k *= 0.04 + 0.96 * wave * wave;
        }
        (color, k * self.brightness as f32 / 100.0)
    }

    /// То же для светодиода.
    pub fn led(&self, now: Now) -> [u8; 3] {
        let (color, k) = self.light(now);
        saturate(color).map(|v| (v as f32 * k).round() as u8)
    }
}

/// Экранные оттенки на светодиоде выглядят белёсыми, поэтому убираем примесь белого,
/// берём полную яркость и усиливаем разницу каналов. Почти белый цвет остаётся белым.
pub fn saturate(color: [u8; 3]) -> [u8; 3] {
    let (lo, hi) = (*color.iter().min().unwrap(), *color.iter().max().unwrap());
    if hi - lo < 24 {
        return color;
    }
    color.map(|c| {
        let v = (c - lo) as f32 / (hi - lo) as f32;
        (v * v * 255.0).round() as u8
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(effect: Effect) -> Config {
        Config { effect, ..Default::default() }
    }

    fn at(time: f32) -> Now {
        Now { battery: Some(80), time, ..Default::default() }
    }

    #[test]
    fn wheel_goes_red_green_blue() {
        assert_eq!([0.0, 1.0 / 3.0, 2.0 / 3.0].map(wheel), [[255, 0, 0], [0, 255, 0], [0, 0, 255]]);
        assert_eq!(wheel(1.0 / 6.0), [255, 255, 0]);
    }

    #[test]
    fn hue_survives_the_round_trip() {
        for h in 0..360u32 {
            let d = hue_of(hue_color(h)).abs_diff(h);
            assert!(d.min(360 - d) <= 1, "{h}");
        }
    }

    #[test]
    fn white_stays_white_and_blue_gets_pure() {
        assert_eq!(saturate([0xF2, 0xF4, 0xF8]), [0xF2, 0xF4, 0xF8]);
        assert_eq!(saturate([0x4D, 0x8D, 0xFF]), [0, 33, 255]);
    }

    #[test]
    fn steady_ignores_time_and_follows_brightness() {
        let mut c = cfg(Effect::Steady);
        assert_eq!(c.led(at(0.0)), c.led(at(7.7)));
        c.brightness = 50;
        assert_eq!(c.led(at(0.0)), [0, 17, 128]);
    }

    #[test]
    fn breath_and_rainbow_move_smoothly_even_over_the_hour() {
        for effect in [Effect::Breath, Effect::Rainbow] {
            for light_speed in [0, 40, 100] {
                let c = Config { light_speed, ..cfg(effect) };
                let level = |t| c.led(at(t)).map(|v| v as f32);
                let span =
                    (0..400).map(|i| level(i as f32 * 0.1)[2]).fold((255f32, 0f32), |(a, b), v| (a.min(v), b.max(v)));
                assert!(span.1 - span.0 > 200.0, "{effect:?} {light_speed}: {span:?}");
                for t in [0.0, 1.0, 3599.98] {
                    let (a, b) = (level(t), level((t + 0.02) % 3600.0));
                    assert!((0..3).all(|i| (a[i] - b[i]).abs() < 40.0), "{effect:?} {t}: {a:?} {b:?}");
                }
            }
        }
    }

    #[test]
    fn battery_colour_and_rumble_flash() {
        let c = cfg(Effect::Battery);
        assert_eq!(c.led(Now { battery: Some(95), ..Default::default() }), [0, 255, 0]);
        assert_eq!(c.led(Now { battery: Some(5), ..Default::default() }), [255, 0, 0]);
        let c = cfg(Effect::Rumble);
        assert!(c.led(at(0.0))[2] < 40 && c.led(Now { power: 255, ..at(0.0) })[2] == 255);
    }

    #[test]
    fn off_is_dark_even_on_low_battery() {
        let low = Now { battery: Some(5), ..Default::default() };
        assert_eq!(cfg(Effect::Off).led(low), [0; 3]);
        assert!(!cfg(Effect::Off).light_moves(Some(5), false));
    }

    #[test]
    fn pulses_only_on_low_battery() {
        let c = Config::default();
        let k = |battery, charging| c.light(Now { battery, charging, time: 1.0, power: 0 }).1;
        assert_eq!((k(Some(35), false), k(Some(25), true), k(None, false)), (1.0, 1.0, 1.0));
        assert!(k(Some(30), false) < 0.1);
        assert!(
            Config { low_battery_pulse: false, ..c }.light(Now { battery: Some(5), time: 1.0, ..Default::default() }).1
                == 1.0
        );
    }
}
