//! Настройки и превращение состояния DS4 в состояние Xbox 360.

use crate::ds4::{Btn, PadState};
use crate::gyro;
use crate::lang::{self, tr, Lang};
use crate::light::Effect;
use crate::model::Model;
use crate::touch::Rules;
use crate::xpad::{btn, XState};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{Map, Value};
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

/// Когда гироскоп двигает курсор.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Hold {
    Always,
    #[default]
    L2,
    R2,
    L1,
    R1,
}

impl Hold {
    pub const ALL: [Hold; 5] = [Hold::Always, Hold::L2, Hold::R2, Hold::L1, Hold::R1];

    pub fn label(self) -> &'static str {
        match self {
            Hold::Always => tr("Всегда"),
            Hold::L2 => "L2",
            Hold::R2 => "R2",
            Hold::L1 => "L1",
            Hold::R1 => "R1",
        }
    }

    fn on(self, s: &PadState) -> bool {
        match self {
            Hold::Always => true,
            Hold::L2 => s.l2 > 30,
            Hold::R2 => s.r2 > 30,
            Hold::L1 => s.value(Btn::L1) > 0,
            Hold::R1 => s.value(Btn::R1) > 0,
        }
    }
}

/// Описывает настройки, которые у каждой игры свои. Остальные поля `Config` общие для всей программы.
macro_rules! per_game {
    ($($field:ident: $kind:ty),* $(,)?) => {
        /// Настройки одной игры. Чего в файле нет, то по умолчанию.
        #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
        #[serde(default)]
        pub struct Tune {
            $(pub $field: $kind,)*
        }

        impl Config {
            /// Настройки, которые сейчас в общих полях.
            pub fn tune(&self) -> Tune {
                Tune { $($field: self.$field.clone(),)* }
            }

            /// Кладёт настройки игры в общие поля.
            pub fn put(&mut self, t: &Tune) {
                $(self.$field = t.$field.clone();)*
            }
        }
    };
}

per_game! {
    remap: BTreeMap<Btn, Target>,
    vibration: u16,
    deadzone: u8,
    curve_left: i8,
    curve_right: i8,
    trigger_start: u8,
    trigger_full: u8,
    color: [u8; 3],
    effect: Effect,
    brightness: u8,
    light_speed: u8,
    low_battery_pulse: bool,
    touch_mouse: bool,
    touch_speed: u16,
    touch_scroll: u16,
    touch_tap: bool,
    gyro_mouse: bool,
    gyro_speed: u16,
    gyro_hold: Hold,
    gyro_flip: bool,
}

impl Default for Tune {
    fn default() -> Self {
        Config::default().tune()
    }
}

/// Профиль игры.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Game {
    pub name: String,
    /// Полный путь к программе. Узнаём игру по имени файла: после обновления папка бывает другой.
    pub exe: String,
    #[serde(default)]
    pub set: Tune,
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
    /// Кривая стика, −100–100: меньше нуля — резче у центра, больше — точнее.
    pub curve_left: i8,
    pub curve_right: i8,
    /// Ход курка в процентах: до первого значения не нажат, со второго нажат полностью.
    pub trigger_start: u8,
    pub trigger_full: u8,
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
    /// Наклон геймпада двигает курсор.
    pub gyro_mouse: bool,
    /// Скорость курсора от гироскопа, 10–300 %.
    pub gyro_speed: u16,
    pub gyro_hold: Hold,
    /// Вверх и вниз наоборот.
    pub gyro_flip: bool,
    pub close_to_tray: bool,
    /// Тёмная тема; `None` — как в Windows.
    pub dark: Option<bool>,
    /// Название геймпада, похожего на DualShock 4; `None` — определить самой программе.
    pub model: Option<Model>,
    /// Прятать от игр каждый подключённый геймпад.
    pub hide_pad: bool,
    /// Уведомлять о подключении и отключении геймпада.
    pub notify: bool,
    /// Через сколько минут без дела выключать геймпад; 0 — никогда.
    pub auto_off: u8,
    /// Предупреждать, что геймпад скоро разрядится.
    pub warn_battery: bool,
    /// Язык окна; `None` — как в Windows.
    pub lang: Option<Lang>,
    /// Игры со своими настройками. Для остальных действуют общие поля.
    pub games: Vec<Game>,
    /// Программу только поставили, и помощник первого запуска ещё не пройден.
    pub first_run: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            remap: BTreeMap::new(),
            vibration: 100,
            deadzone: 5,
            curve_left: 0,
            curve_right: 0,
            trigger_start: 0,
            trigger_full: 100,
            color: [0x4D, 0x8D, 0xFF],
            effect: Effect::Steady,
            brightness: 100,
            light_speed: 40,
            low_battery_pulse: true,
            touch_mouse: true,
            touch_speed: 100,
            touch_scroll: 100,
            touch_tap: true,
            gyro_mouse: false,
            gyro_speed: 100,
            gyro_hold: Hold::L2,
            gyro_flip: false,
            close_to_tray: true,
            dark: None,
            model: None,
            hide_pad: false,
            notify: true,
            auto_off: 10,
            warn_battery: true,
            lang: None,
            games: Vec::new(),
            first_run: false,
        }
    }
}

impl Config {
    /// Границы скорости курсора и прокрутки в процентах.
    pub const TOUCH_SPEED: RangeInclusive<u16> = 10..=300;
    /// Между началом и концом хода курка остаётся хотя бы столько процентов.
    pub const TRIGGER_GAP: u8 = 10;

    /// Настройки, которые действуют, пока запущена игра `exe`.
    pub fn during(&self, exe: Option<&str>) -> Self {
        let mut c = self.clone();
        if let Some(g) = self.games.iter().find(|g| Some(g.exe.as_str()) == exe) {
            c.put(&g.set);
        }
        c
    }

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
            return Self { first_run: true, ..Self::default() };
        };
        // Файл в другой кодировке тоже повреждённый, а не отсутствующий: его нужно сохранить.
        let text = String::from_utf8_lossy(&data);
        // Блокнот может добавить метку BOM.
        Self::read(text.trim_start_matches('\u{feff}')).unwrap_or_else(|| {
            let _ = std::fs::rename(path, path.with_extension("bad.json"));
            Self::default()
        })
    }

    /// Настройки из текста; `None` — это не они.
    pub fn read(text: &str) -> Option<Self> {
        let mut c = Self::parse(text)?;
        // До версии 0.11.0 скорость курсора и прокрутки была общей.
        if !text.contains("\"touch_scroll\"") {
            c.touch_scroll = c.touch_speed;
        }
        c.fit();
        for g in &mut c.games {
            let mut one = Self::default();
            one.put(&g.set);
            one.fit();
            g.set = one.tune();
        }
        Some(c)
    }

    /// Возвращает в границы значения, исправленные в файле вручную.
    fn fit(&mut self) {
        self.vibration = self.vibration.min(150);
        self.deadzone = self.deadzone.min(30);
        self.auto_off = self.auto_off.min(120);
        self.brightness = self.brightness.min(100);
        self.light_speed = self.light_speed.min(100);
        for v in [&mut self.touch_speed, &mut self.touch_scroll, &mut self.gyro_speed] {
            *v = (*v).clamp(*Self::TOUCH_SPEED.start(), *Self::TOUCH_SPEED.end());
        }
        for v in [&mut self.curve_left, &mut self.curve_right] {
            *v = (*v).clamp(-100, 100);
        }
        self.trigger_start = self.trigger_start.min(50);
        self.trigger_full = self.trigger_full.clamp(self.trigger_start + Self::TRIGGER_GAP, 100);
    }

    /// Непонятные значения (опечатка, файл более новой версии) остаются по умолчанию, остальные читаются.
    fn parse(text: &str) -> Option<Self> {
        if let Ok(c) = serde_json::from_str(text) {
            return Some(c);
        }
        let Value::Object(fields) = serde_json::from_str(text).ok()? else {
            return None;
        };
        serde_json::from_value(Self::understood::<Self>(fields).into()).ok()
    }

    /// Оставляет только те поля, которые читаются как часть `T`.
    fn understood<T: DeserializeOwned>(fields: Map<String, Value>) -> Map<String, Value> {
        let mut good = Map::new();
        for (k, mut v) in fields {
            // Из-за одной непонятной кнопки не теряем остальные переназначения, из-за одной игры — другие.
            if let ("remap", Some(keys)) = (k.as_str(), v.as_object_mut()) {
                keys.retain(|b, t| {
                    let one = Map::from_iter([(b.clone(), t.clone())]);
                    serde_json::from_value::<BTreeMap<Btn, Target>>(one.into()).is_ok()
                });
            }
            if let ("games", Some(games)) = (k.as_str(), v.as_array_mut()) {
                for g in games.iter_mut() {
                    if let Some(Value::Object(set)) = g.get_mut("set") {
                        *set = Self::understood::<Tune>(std::mem::take(set));
                    }
                }
                games.retain(|g| serde_json::from_value::<Game>(g.clone()).is_ok());
            }
            let one = Map::from_iter([(k.clone(), v.clone())]);
            if serde_json::from_value::<T>(one.into()).is_ok() {
                good.insert(k, v);
            }
        }
        good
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

    /// Правила для гироскопа; `None` — сейчас курсор не двигает.
    pub fn gyro_rules(&self, s: &PadState) -> Option<gyro::Rules> {
        (self.gyro_mouse && self.gyro_hold.on(s))
            .then(|| gyro::Rules { speed: self.gyro_speed as f32 / 100.0, flip: self.gyro_flip })
    }

    /// Нажатие курка с учётом начала и конца хода.
    pub fn trigger(&self, v: u8) -> u8 {
        let (from, to) = (self.trigger_start as f32, self.trigger_full as f32);
        let k = (v as f32 / 255.0 * 100.0 - from) / (to - from).max(1.0);
        (k.clamp(0.0, 1.0) * 255.0).round() as u8
    }

    pub fn motor(&self, v: u8) -> u8 {
        (v as u32 * self.vibration as u32 / 100).min(255) as u8
    }

    pub fn translate(&self, s: &PadState) -> XState {
        let mut x = XState::default();
        for b in Btn::ALL {
            let v = if matches!(b, Btn::L2 | Btn::R2) { self.trigger(s.value(b)) } else { s.value(b) };
            match self.target(b) {
                Target::LT => x.lt = x.lt.max(v),
                Target::RT => x.rt = x.rt.max(v),
                t if v > 64 => x.buttons |= t.mask(),
                _ => {}
            }
        }
        (x.lx, x.ly) = stick(s.lx, s.ly, self.deadzone, self.curve_left);
        (x.rx, x.ry) = stick(s.rx, s.ry, self.deadzone, self.curve_right);
        x
    }
}

/// Насколько отклонение стика `r` (0–1) доходит до игры: мёртвая зона, затем кривая.
pub fn bend(r: f32, deadzone: u8, curve: i8) -> f32 {
    let dz = deadzone as f32 / 100.0;
    if r <= dz.max(0.008) {
        return 0.0;
    }
    ((r.min(1.0) - dz) / (1.0 - dz)).powf((curve as f32 / 100.0).exp2())
}

/// Круговая мёртвая зона; ось Y у Xbox направлена вверх.
fn stick(x: u8, y: u8, deadzone: u8, curve: i8) -> (i16, i16) {
    let (nx, ny) = ((x as f32 - 127.5) / 127.5, (127.5 - y as f32) / 127.5);
    let r = nx.hypot(ny).min(1.0);
    let out = bend(r, deadzone, curve);
    if out == 0.0 {
        return (0, 0);
    }
    let k = out / r * 32767.0;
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
        for (dz, curve) in [(0, 0), (5, 0), (30, 0), (5, 100), (5, -100)] {
            assert_eq!(stick(128, 127, dz, curve), (0, 0));
            assert_eq!(stick(255, 128, dz, curve).0, 32767);
            assert_eq!(stick(0, 128, dz, curve).0, -32767);
            assert_eq!(stick(128, 0, dz, curve).1, 32767);
            assert_eq!(stick(127, 255, dz, curve).1, -32767);
        }
        assert_eq!(stick(140, 128, 10, 0), (0, 0));
        assert!(stick(145, 128, 10, 0).0 > 0);
    }

    #[test]
    fn curve_changes_the_middle_and_keeps_direction() {
        let at = |curve| stick(190, 128, 0, curve).0;
        assert!(at(100) < at(50) && at(50) < at(0) && at(0) < at(-50) && at(-50) < at(-100));
        assert!((bend(0.5, 0, 100) - 0.25).abs() < 1e-4);
        let (x, y) = stick(200, 55, 5, 80);
        assert!((x - y).abs() < 200, "{x} {y}");
        // У каждого стика своя кривая.
        let c = Config { curve_right: 100, ..Default::default() };
        let x = c.translate(&PadState { lx: 190, rx: 190, ..Default::default() });
        assert!(x.rx < x.lx);
    }

    #[test]
    fn trigger_travel() {
        let c = Config::default();
        assert!((0..=255).all(|v| c.trigger(v) == v));
        let c = Config { trigger_start: 20, trigger_full: 60, ..Default::default() };
        assert_eq!([0, 51, 102, 153, 255].map(|v| c.trigger(v)), [0, 0, 128, 255, 255]);
        let x = c.translate(&PadState { l2: 40, r2: 160, ..Default::default() });
        assert_eq!((x.lt, x.rt), (0, 255));
    }

    fn game(name: &str) -> Game {
        Game { name: name.into(), exe: format!(r"D:\Games\{name}.exe"), set: Tune::default() }
    }

    #[test]
    fn game_has_its_own_settings() {
        let mut g = game("Hades");
        g.set.vibration = 30;
        g.set.remap.insert(Btn::Cross, Target::B);
        let c = Config { vibration: 90, notify: false, games: vec![g.clone()], ..Default::default() };
        let d = c.during(Some(&g.exe));
        assert_eq!((d.vibration, d.target(Btn::Cross), d.notify), (30, Target::B, false));
        assert_eq!(c.during(None), c);
        assert_eq!(c.during(Some(r"D:\other.exe")), c);
        let mut back = d;
        back.put(&c.tune());
        assert_eq!(back, c);
    }

    #[test]
    fn damaged_game_does_not_lose_the_rest() {
        let text = r#"{"games": [
            {"name": "A", "exe": "a.exe", "set": {"vibration": 40, "effect": "Disco", "trigger_start": 99}},
            {"name": "нет файла"},
            {"name": "B", "exe": "b.exe"}]}"#;
        let p = std::env::temp_dir().join(format!("stickmorph-games-{}.json", std::process::id()));
        std::fs::write(&p, text).unwrap();
        let c = Config::load(&p);
        let _ = std::fs::remove_file(&p);
        assert_eq!(c.games.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["A", "B"]);
        let a = &c.games[0].set;
        assert_eq!((a.vibration, a.effect, a.trigger_start, a.trigger_full), (40, Effect::Steady, 50, 100));
        assert_eq!(c.games[1].set, Tune::default());
    }

    #[test]
    fn gyro_works_only_while_held() {
        let c = Config { gyro_mouse: true, ..Default::default() };
        let mut s = PadState { l2: 200, ..Default::default() };
        assert!(c.gyro_rules(&s).is_some());
        s.l2 = 0;
        assert!(c.gyro_rules(&s).is_none());
        assert!(Config { gyro_hold: Hold::Always, ..c.clone() }.gyro_rules(&s).is_some());
        let c = Config { gyro_hold: Hold::R1, ..c };
        s.set(Btn::R1, true);
        assert!(c.gyro_rules(&s).is_some() && Config::default().gyro_rules(&s).is_none());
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
        let _ = std::fs::remove_file(&p);
        assert!(Config::load(&p).first_run);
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
