//! Настройки и превращение состояния DS4 в состояние Xbox 360.

use crate::ds4::{Btn, PadState};
use crate::lang::{self, tr, Lang};
use crate::light::Effect;
use crate::model::Model;
use crate::touch::Rules;
use crate::xpad::{btn, XState};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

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
            Target::Up => tr("Вверх"),
            Target::Down => tr("Вниз"),
            Target::Left => tr("Влево"),
            Target::Right => tr("Вправо"),
            Target::None => tr("Не назначена"),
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
    pub effect: Effect,
    /// Яркость подсветки, 0–100 %.
    pub brightness: u8,
    /// Скорость дыхания и радуги, 0–100 %.
    pub light_speed: u8,
    /// Пульсация подсветки при заряде 30 % и ниже.
    pub low_battery_pulse: bool,
    /// Тачпад управляет мышью.
    pub touch_mouse: bool,
    /// Скорость курсора, 10–300 %.
    pub touch_speed: u16,
    /// Скорость прокрутки двумя пальцами, 10–300 %.
    pub touch_scroll: u16,
    /// Короткое касание тачпада щёлкает.
    pub touch_tap: bool,
    pub close_to_tray: bool,
    /// Тёмная тема; `None` — как в Windows.
    pub dark: Option<bool>,
    /// Название геймпада, похожего на DualShock 4; `None` — определить самой программе.
    pub model: Option<Model>,
    /// Прятать от игр каждый подключённый геймпад.
    pub hide_pad: bool,
    /// Уведомлять о подключении и отключении геймпада.
    pub notify: bool,
    /// Язык окна; `None` — как в Windows.
    pub lang: Option<Lang>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            remap: BTreeMap::new(),
            vibration: 100,
            deadzone: 5,
            color: [0x4D, 0x8D, 0xFF],
            effect: Effect::Steady,
            brightness: 100,
            light_speed: 40,
            low_battery_pulse: true,
            touch_mouse: true,
            touch_speed: 100,
            touch_scroll: 100,
            touch_tap: true,
            close_to_tray: true,
            dark: None,
            model: None,
            hide_pad: false,
            notify: true,
            lang: None,
        }
    }
}

impl Config {
    /// Границы скорости курсора и прокрутки в процентах.
    pub const TOUCH_SPEED: RangeInclusive<u16> = 10..=300;

    /// Включает выбранный язык или язык Windows.
    pub fn apply_lang(&self) {
        lang::set(self.lang.unwrap_or_else(Lang::system));
    }

    /// Какую модель показать, если программа определила `found`.
    pub fn shown_model(&self, found: Model) -> Model {
        self.model.filter(|m| Model::ALIKE.contains(m) && Model::ALIKE.contains(&found)).unwrap_or(found)
    }

    pub fn path() -> PathBuf {
        crate::run::my_exe().unwrap_or_default().with_file_name("config.json")
    }

    /// Повреждённый файл сохраняется рядом как config.bad.json, настройки берутся по умолчанию.
    pub fn load(path: &Path) -> Self {
        let Ok(data) = std::fs::read(path) else {
            return Self::default();
        };
        // Файл в другой кодировке тоже повреждённый, а не отсутствующий: его нужно сохранить.
        let text = String::from_utf8_lossy(&data);
        // Блокнот может добавить метку BOM.
        let mut c = Self::parse(text.trim_start_matches('\u{feff}')).unwrap_or_else(|| {
            let _ = std::fs::rename(path, path.with_extension("bad.json"));
            Self::default()
        });
        c.vibration = c.vibration.min(150);
        c.deadzone = c.deadzone.min(30);
        c.brightness = c.brightness.min(100);
        c.light_speed = c.light_speed.min(100);
        // До версии 0.11.0 скорость курсора и прокрутки была общей.
        if !text.contains("\"touch_scroll\"") {
            c.touch_scroll = c.touch_speed;
        }
        for v in [&mut c.touch_speed, &mut c.touch_scroll] {
            *v = (*v).clamp(*Self::TOUCH_SPEED.start(), *Self::TOUCH_SPEED.end());
        }
        c
    }

    /// Непонятные значения (опечатка, файл более новой версии) остаются по умолчанию, остальные читаются.
    fn parse(text: &str) -> Option<Self> {
        if let Ok(c) = serde_json::from_str(text) {
            return Some(c);
        }
        let serde_json::Value::Object(fields) = serde_json::from_str(text).ok()? else {
            return None;
        };
        let mut good = serde_json::Map::new();
        for (k, mut v) in fields {
            // Из-за одной непонятной кнопки не теряем остальные переназначения.
            if let ("remap", Some(keys)) = (k.as_str(), v.as_object_mut()) {
                keys.retain(|b, t| {
                    let one = serde_json::Map::from_iter([(b.clone(), t.clone())]);
                    serde_json::from_value::<BTreeMap<Btn, Target>>(one.into()).is_ok()
                });
            }
            let one = serde_json::Map::from_iter([(k.clone(), v.clone())]);
            if serde_json::from_value::<Self>(one.into()).is_ok() {
                good.insert(k, v);
            }
        }
        serde_json::from_value(good.into()).ok()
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

    /// Правила для тачпада; `None` — мышью не управляет. Нажатие щёлкает, если не отдано кнопке Xbox.
    pub fn touch_rules(&self) -> Option<Rules> {
        self.touch_mouse.then(|| Rules {
            speed: self.touch_speed as f32 / 100.0,
            scroll: self.touch_scroll as f32 / 100.0,
            tap: self.touch_tap,
            press: self.target(Btn::Touch) == Target::None,
        })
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
    fn touch_press_belongs_to_the_mapped_button() {
        let mut c = Config::default();
        assert!(c.touch_rules().unwrap().press);
        c.set_target(Btn::Touch, Target::Back);
        assert!(!c.touch_rules().unwrap().press);
        c.touch_mouse = false;
        assert!(c.touch_rules().is_none());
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
        let dir = std::env::temp_dir().join(format!("stickmorph-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("config.json");
        let mut c = Config { deadzone: 12, ..Default::default() };
        c.set_target(Btn::Touch, Target::Back);
        c.save(&p).unwrap();
        assert_eq!(Config::load(&p), c);
        // Файл прежней версии без новых полей и со значением вне границ.
        std::fs::write(&p, r#"{"deadzone": 12, "touch_speed": 9000}"#).unwrap();
        assert_eq!(
            Config::load(&p),
            Config { deadzone: 12, touch_speed: 300, touch_scroll: 300, ..Default::default() }
        );
        std::fs::write(&p, r#"{"touch_speed": 60, "touch_scroll": 1}"#).unwrap();
        assert_eq!(Config::load(&p), Config { touch_speed: 60, touch_scroll: 10, ..Default::default() });
        // Метка BOM и режим из будущей версии: теряется только он.
        std::fs::write(&p, "\u{feff}{\"deadzone\": 12, \"effect\": \"Disco\", \"vibration\": 70}").unwrap();
        assert_eq!(Config::load(&p), Config { deadzone: 12, vibration: 70, ..Default::default() });
        std::fs::write(&p, "{oops").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        assert!(dir.join("config.bad.json").exists());
    }

    #[test]
    fn one_bad_button_does_not_lose_the_rest() {
        let c = Config::parse(r#"{"remap": {"Touch": "Back", "Cross": "Turbo", "Paddle": "A"}, "deadzone": 12}"#);
        let mut want = Config { deadzone: 12, ..Default::default() };
        want.set_target(Btn::Touch, Target::Back);
        assert_eq!(c, Some(want));
    }

    #[test]
    fn file_in_another_encoding_is_kept() {
        let dir = std::env::temp_dir().join(format!("stickmorph-enc-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("config.json");
        let utf16: Vec<u8> = "\u{feff}{\"deadzone\": 12}".encode_utf16().flat_map(u16::to_le_bytes).collect();
        std::fs::write(&p, &utf16).unwrap();
        assert_eq!(Config::load(&p), Config::default());
        assert_eq!(std::fs::read(dir.join("config.bad.json")).unwrap_or_default(), utf16);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
