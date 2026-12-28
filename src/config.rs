//! Настройки и превращение состояния DS4 в состояние Xbox 360.

use crate::ds4::{Btn, PadState};
use crate::xpad::{btn, XState};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const LOW_BATTERY: u8 = 30;
/// Период пульсации, секунды.
const PULSE_PERIOD: f32 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Target {
    A,
    B,
    X,
    Y,
    LB,
    RB,
    LT,
    RT,
    L3,
    R3,
    Back,
    Start,
    Guide,
    Up,
    Down,
    Left,
    Right,
    None,
}

impl Target {
    #[rustfmt::skip]
    pub const ALL: [Target; 18] = {
        use Target::*;
        [A, B, X, Y, LB, RB, LT, RT, L3, R3, Back, Start, Guide, Up, Down, Left, Right, None]
    };

    pub fn label(self) -> &'static str {
        match self {
            Target::A => "A",
            Target::B => "B",
            Target::X => "X",
            Target::Y => "Y",
            Target::LB => "LB",
            Target::RB => "RB",
            Target::LT => "LT",
            Target::RT => "RT",
            Target::L3 => "L3",
            Target::R3 => "R3",
            Target::Back => "Back",
            Target::Start => "Start",
            Target::Guide => "Guide",
            Target::Up => "Вверх",
            Target::Down => "Вниз",
            Target::Left => "Влево",
            Target::Right => "Вправо",
            Target::None => "Не назначена",
        }
    }

    fn mask(self) -> u16 {
        match self {
            Target::A => btn::A,
            Target::B => btn::B,
            Target::X => btn::X,
            Target::Y => btn::Y,
            Target::LB => btn::LB,
            Target::RB => btn::RB,
            Target::L3 => btn::L3,
            Target::R3 => btn::R3,
            Target::Back => btn::BACK,
            Target::Start => btn::START,
            Target::Guide => btn::GUIDE,
            Target::Up => btn::UP,
            Target::Down => btn::DOWN,
            Target::Left => btn::LEFT,
            Target::Right => btn::RIGHT,
            Target::LT | Target::RT | Target::None => 0,
        }
    }
}

pub fn default_target(b: Btn) -> Target {
    match b {
        Btn::Cross => Target::A,
        Btn::Circle => Target::B,
        Btn::Square => Target::X,
        Btn::Triangle => Target::Y,
        Btn::Up => Target::Up,
        Btn::Down => Target::Down,
        Btn::Left => Target::Left,
        Btn::Right => Target::Right,
        Btn::L1 => Target::LB,
        Btn::R1 => Target::RB,
        Btn::L2 => Target::LT,
        Btn::R2 => Target::RT,
        Btn::L3 => Target::L3,
        Btn::R3 => Target::R3,
        Btn::Share => Target::Back,
        Btn::Options => Target::Start,
        Btn::Ps => Target::Guide,
        Btn::Touch => Target::None,
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Только переназначенные кнопки.
    pub remap: BTreeMap<Btn, Target>,
    /// Сила вибрации, 0–150 %.
    pub vibration: u16,
    /// Мёртвая зона стиков, 0–30 %.
    pub deadzone: u8,
    pub color: [u8; 3],
    /// Пульсация подсветки при заряде 30 % и ниже.
    pub low_battery_pulse: bool,
    pub close_to_tray: bool,
    /// Тёмная тема; `None` — как в Windows.
    pub dark: Option<bool>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            remap: BTreeMap::new(),
            vibration: 100,
            deadzone: 5,
            color: [0x4D, 0x8D, 0xFF],
            low_battery_pulse: true,
            close_to_tray: true,
            dark: None,
        }
    }
}

impl Config {
    pub fn path() -> PathBuf {
        std::env::current_exe().unwrap_or_default().with_file_name("config.json")
    }

    /// Повреждённый файл сохраняется рядом как config.bad.json, настройки берутся по умолчанию.
    pub fn load(path: &Path) -> Self {
        let Ok(text) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        let mut c: Self = serde_json::from_str(&text).unwrap_or_else(|_| {
            let _ = std::fs::rename(path, path.with_extension("bad.json"));
            Self::default()
        });
        c.vibration = c.vibration.min(150);
        c.deadzone = c.deadzone.min(30);
        c
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self)?)?;
        std::fs::rename(tmp, path)
    }

    pub fn target(&self, b: Btn) -> Target {
        self.remap.get(&b).copied().unwrap_or_else(|| default_target(b))
    }

    pub fn set_target(&mut self, b: Btn, t: Target) {
        if t == default_target(b) {
            self.remap.remove(&b);
        } else {
            self.remap.insert(b, t);
        }
    }

    /// Цвет для светодиода: экранные оттенки на нём выглядят белёсыми, поэтому
    /// убираем примесь белого, берём полную яркость и усиливаем разницу каналов.
    pub fn led(&self) -> [u8; 3] {
        let (lo, hi) = (*self.color.iter().min().unwrap(), *self.color.iter().max().unwrap());
        if lo == hi {
            return self.color;
        }
        self.color.map(|c| {
            let v = (c - lo) as f32 / (hi - lo) as f32;
            (v * v * 255.0).round() as u8
        })
    }

    /// Яркость подсветки 0–1 в момент `t` (в секундах): обычно 1, при низком заряде плавно дышит.
    pub fn pulse(&self, battery: Option<u8>, charging: bool, t: f32) -> f32 {
        if !self.low_battery_pulse || charging || battery.is_none_or(|b| b > LOW_BATTERY) {
            return 1.0;
        }
        let wave = 0.5 + 0.5 * (t * std::f32::consts::TAU / PULSE_PERIOD).cos();
        0.04 + 0.96 * wave * wave
    }

    pub fn motor(&self, v: u8) -> u8 {
        (v as u32 * self.vibration as u32 / 100).min(255) as u8
    }

    pub fn translate(&self, s: &PadState) -> XState {
        let mut x = XState::default();
        for b in Btn::ALL {
            let v = s.value(b);
            match self.target(b) {
                Target::LT => x.lt = x.lt.max(v),
                Target::RT => x.rt = x.rt.max(v),
                t if v > 64 => x.buttons |= t.mask(),
                _ => {}
            }
        }
        (x.lx, x.ly) = stick(s.lx, s.ly, self.deadzone);
        (x.rx, x.ry) = stick(s.rx, s.ry, self.deadzone);
        x
    }
}

/// Круговая мёртвая зона; ось Y у Xbox направлена вверх.
fn stick(x: u8, y: u8, deadzone: u8) -> (i16, i16) {
    let (nx, ny) = ((x as f32 - 127.5) / 127.5, (127.5 - y as f32) / 127.5);
    let (r, dz) = (nx.hypot(ny).min(1.0), deadzone as f32 / 100.0);
    if r <= dz.max(0.008) {
        return (0, 0);
    }
    let k = (r - dz) / (1.0 - dz) / r * 32767.0;
    ((nx * k).round() as i16, (ny * k).round() as i16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_mapping() {
        let mut s = PadState { l2: 40, r2: 255, ..Default::default() };
        for b in [Btn::Cross, Btn::Share, Btn::Ps, Btn::Touch] {
            s.set(b, true);
        }
        let x = Config::default().translate(&s);
        assert_eq!(x, XState { buttons: btn::A | btn::BACK | btn::GUIDE, lt: 40, rt: 255, ..Default::default() });
    }

    #[test]
    fn remapping_between_buttons_and_triggers() {
        let mut c = Config::default();
        c.set_target(Btn::L1, Target::LT);
        c.set_target(Btn::L2, Target::Y);
        c.set_target(Btn::Cross, Target::None);
        let mut s = PadState { l2: 200, ..Default::default() };
        s.set(Btn::L1, true);
        s.set(Btn::Cross, true);
        assert_eq!(c.translate(&s), XState { buttons: btn::Y, lt: 255, ..Default::default() });
        c.set_target(Btn::Cross, Target::A);
        assert!(!c.remap.contains_key(&Btn::Cross));
    }

    #[test]
    fn stick_range_and_deadzone() {
        for dz in [0, 5, 30] {
            assert_eq!(stick(128, 127, dz), (0, 0));
            assert_eq!(stick(255, 128, dz).0, 32767);
            assert_eq!(stick(0, 128, dz).0, -32767);
            assert_eq!(stick(128, 0, dz).1, 32767);
            assert_eq!(stick(127, 255, dz).1, -32767);
        }
        assert_eq!(stick(140, 128, 10), (0, 0));
        assert!(stick(145, 128, 10).0 > 0);
    }

    #[test]
    fn led_color_is_saturated() {
        let led = |color| Config { color, ..Default::default() }.led();
        assert_eq!(led([0x4D, 0x8D, 0xFF]), [0, 33, 255]);
        assert_eq!(led([0xE5, 0x53, 0x4B]), [255, 1, 0]);
        assert_eq!(led([255, 255, 255]), [255, 255, 255]);
    }

    #[test]
    fn pulses_only_on_low_battery() {
        let mut c = Config::default();
        assert!(c.pulse(Some(30), false, 1.0) < 0.05);
        assert_eq!(c.pulse(Some(25), false, 2.0), 1.0);
        for (b, charging) in [(Some(31), false), (Some(25), true), (None, false)] {
            assert_eq!(c.pulse(b, charging, 1.0), 1.0);
        }
        c.low_battery_pulse = false;
        assert_eq!(c.pulse(Some(5), false, 1.0), 1.0);
    }

    #[test]
    fn motor_strength() {
        let mut c = Config { vibration: 150, ..Default::default() };
        assert_eq!((c.motor(100), c.motor(255)), (150, 255));
        c.vibration = 0;
        assert_eq!(c.motor(255), 0);
    }

    #[test]
    fn config_roundtrip_and_corruption() {
        let dir = std::env::temp_dir().join(format!("gpb-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("config.json");
        let mut c = Config { deadzone: 12, ..Default::default() };
        c.set_target(Btn::Touch, Target::Back);
        c.save(&p).unwrap();
        assert_eq!(Config::load(&p), c);
        std::fs::write(&p, "{oops").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        assert!(dir.join("config.bad.json").exists());
    }
}
