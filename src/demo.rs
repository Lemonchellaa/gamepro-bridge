//! Сборка `--features demo`: показывает окно в заданном состоянии без геймпада и сохраняет снимок.
//! Состояние — в `STICKMORPH_DEMO`, например `battery=20 motors=200,0 press=Cross color=E09A2B dark=0 out=a.bmp`.

use crate::Shared;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use stickmorph::config::{Config, Target};
use stickmorph::ds4::{Btn, Finger, Link};
use stickmorph::engine::{Engine, Status};
use stickmorph::lang::{tr, Lang};
use stickmorph::light::Effect;
use stickmorph::model::{Model, PadInfo};
use stickmorph::setup::{Hiding, Item, Setup, Step};
use stickmorph::update::{Phase, Release, Updater};

pub fn get(key: &str) -> Option<String> {
    let all = std::env::var("STICKMORPH_DEMO").unwrap_or_default();
    all.split_whitespace().find_map(|p| p.strip_prefix(key)?.strip_prefix('=').map(|v| v.replace('_', " ")))
}

pub fn button(name: &str) -> Btn {
    *Btn::ALL.iter().find(|b| format!("{b:?}") == name).expect("нет такой кнопки")
}

pub fn shared() -> Shared {
    let mut cfg = Config::default();
    let num = |k: &str| get(k).and_then(|v| v.parse::<u32>().ok());
    if let Some(v) = get("color") {
        let n = u32::from_str_radix(&v, 16).unwrap();
        cfg.color = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
    }
    cfg.dark = Some(num("dark") != Some(0));
    cfg.lang = match get("lang").as_deref() {
        Some("uk") => Some(Lang::Uk),
        Some("en") => Some(Lang::En),
        _ => Some(Lang::Ru),
    };
    cfg.apply_lang();
    cfg.vibration = num("vib").unwrap_or(100) as u16;
    cfg.deadzone = num("dead").unwrap_or(5) as u8;
    cfg.low_battery_pulse = num("pulse") != Some(0);
    if let Some(e) = get("effect") {
        cfg.effect = Effect::ALL.iter().find(|x| format!("{:?}", x.0) == e).expect("нет такого режима").0;
    }
    cfg.light_speed = num("speed").unwrap_or(40) as u8;
    cfg.touch_mouse = num("mouse") != Some(0);
    cfg.close_to_tray = num("tray") != Some(0);
    if let Some(b) = get("unmap") {
        cfg.set_target(button(&b), Target::None);
    }
    let mut st = Status { xbox: num("xbox") != Some(0), error: get("error"), ..Default::default() };
    st.link = match get("link").as_deref() {
        Some("none") => None,
        Some("usb") => Some(Link::Usb),
        _ => Some(Link::Bluetooth),
    };
    let model = match get("model").as_deref() {
        Some("ds4") => Model::DualShock4,
        Some("ds5") => Model::DualSense,
        Some("edge") => Model::DualSenseEdge,
        Some("gps") => Model::Gps13b,
        _ => Model::DualSense,
    };
    st.pad = st.link.map(|_| Arc::new(PadInfo { model, details: String::new() }));
    st.state.battery = num("battery").map(|b| b as u8);
    st.state.charging = num("charging") == Some(1);
    for b in get("press").iter().flat_map(|v| v.split(',')) {
        st.state.set(button(b), true);
    }
    if let Some((x, y)) = get("finger").as_deref().and_then(|v| v.split_once(',')) {
        st.state.touch[0] = Some(Finger { id: 1, x: x.parse().unwrap(), y: y.parse().unwrap() });
    }
    if let Some((l, r)) = get("motors").as_deref().and_then(|v| v.split_once(',')) {
        st.motors = (l.parse().unwrap(), r.parse().unwrap());
    }
    let mut release = Release::default();
    release.version = "0.10.0".into();
    release.notes = include_str!("../docs/releases/0.8.0.md").into();
    let phase = match get("phase").as_deref() {
        Some("new") => Phase::Available(release),
        Some("load") => Phase::Downloading(release),
        Some("latest") => Phase::UpToDate,
        Some("winget") => Phase::Winget,
        Some("bad") => Phase::Failed(tr("контрольная сумма не совпала").into(), Some(release)),
        _ => Phase::Idle,
    };
    // Драйвер: `none` не установлен, `load` скачивается, `run` ставится, `done` готов, `bad` ошибка.
    let item = |k: &str| {
        let (installed, step) = match get(k).as_deref() {
            Some("none") => (false, Step::Idle),
            Some("load") => (false, Step::Downloading(45)),
            Some("run") => (false, Step::Installing),
            Some("done") => (true, Step::Done),
            Some("bad") => (false, Step::Failed(tr("не удалось скачать, проверьте интернет").into())),
            _ => (true, Step::Idle),
        };
        Item { installed, step }
    };
    // Скрытие: `0` выключено, `new` только что включено, `busy`, `bad`.
    let hiding = match get("hide").as_deref() {
        Some("0") => Hiding::Known { on: false, fresh: false },
        Some("new") => Hiding::Known { on: true, fresh: true },
        Some("shown") => Hiding::Known { on: false, fresh: true },
        Some("busy") => Hiding::Busy(true),
        Some("bad") => Hiding::Failed(tr("в HidHide включён обратный список программ, выключите его там").into()),
        _ => Hiding::Known { on: true, fresh: false },
    };
    let setup = Setup::demo([item("usbip"), item("hidhide")], hiding);
    Shared { engine: Arc::new(Mutex::new(Engine::demo(cfg, st))), updater: Updater::demo(phase), setup }
}

fn number(key: &str) -> Option<f64> {
    get(key).and_then(|v| v.parse().ok())
}

/// `scale=2` — вдвое более чёткий снимок.
pub fn scale() -> f32 {
    number("scale").unwrap_or(1.0) as f32
}

static SAVED: AtomicUsize = AtomicUsize::new(0);

/// Пора ли снимать: один раз или `frames=N` кадров через каждые `every` секунд.
pub fn due(time: f64) -> bool {
    static ASKED: AtomicUsize = AtomicUsize::new(0);
    let n = ASKED.load(Relaxed);
    let ready = get("out").is_some()
        && n < number("frames").unwrap_or(1.0) as usize
        && time > length() + n as f64 * number("every").unwrap_or(0.05);
    if ready {
        ASKED.store(n + 1, Relaxed);
    }
    ready
}

/// Снимок поверх пёстрых «обоев»; BMP, строки снизу вверх. `true` — последний.
pub fn save(img: &eframe::egui::ColorImage, cfg: &Config) -> bool {
    let [w, h] = img.size;
    let mut out = Vec::with_capacity(54 + w * h * 4);
    out.extend(b"BM");
    for v in [54 + (w * h * 4) as u32, 0, 54, 40, w as u32, h as u32, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
        out.extend(v.to_le_bytes());
    }
    for y in (0..h).rev() {
        for x in 0..w {
            let p = img.pixels[y * w + x];
            let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
            let back = [(230.0 - 170.0 * v), 150.0 - 80.0 * v + 40.0 * u, 120.0 + 60.0 * u];
            let a = 1.0 - p.a() as f32 / 255.0;
            let q = |c: u8, b: f32| (c as f32 + b * a).min(255.0) as u8;
            out.extend([q(p.b(), back[2]), q(p.g(), back[1]), q(p.r(), back[0]), 255]);
        }
    }
    let n = SAVED.fetch_add(1, Relaxed);
    let frames = number("frames").unwrap_or(1.0) as usize;
    let mut path = get("out").unwrap_or("demo.bmp".into());
    if frames > 1 {
        path = path.replace(".bmp", &format!("-{n:03}.bmp"));
    }
    std::fs::write(&path, out).unwrap();
    cfg.save(std::path::Path::new(&path).with_extension("json").as_path()).unwrap();
    n + 1 >= frames
}

fn points() -> Vec<(f32, f32)> {
    let all = get("click").unwrap_or_default();
    all.split(';').filter_map(|p| p.split_once(',')).map(|(x, y)| (x.parse().unwrap(), y.parse().unwrap())).collect()
}

/// Секунд между нажатиями.
fn pace() -> f64 {
    number("pace").unwrap_or(0.35)
}

/// Когда снимать: после всех нажатий или в `start`, чтобы записать их сами.
fn length() -> f64 {
    number("start").unwrap_or(1.5 + points().len() as f64 * pace())
}

pub fn clicks(time: f64, raw: &mut eframe::egui::RawInput) {
    use eframe::egui::{pos2, Event, Modifiers, PointerButton};
    static STEP: AtomicUsize = AtomicUsize::new(0);
    let step = STEP.load(Relaxed); // чётный шаг нажимает, нечётный отпускает
    let list = points();
    if time < 0.8 + step as f64 * pace() / 2.0 || step >= list.len() * 2 {
        return;
    }
    let (x, y) = list[step / 2];
    let pos = pos2(x, y);
    let pressed = step.is_multiple_of(2);
    raw.events.push(Event::PointerMoved(pos));
    raw.events.push(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
    STEP.store(step + 1, Relaxed);
}
