//! Сборка `--features demo`: показывает окно в заданном состоянии без геймпада и сохраняет снимок.
//! Состояние — в `STICKMORPH_DEMO`, например `battery=20 motors=200,0 press=Cross color=E09A2B dark=0 out=a.bmp`.

use crate::Shared;
use eframe::egui::{Color32, ColorImage};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use stickmorph::config::{Config, Game, Target};
use stickmorph::ds4::{Btn, Finger, Link};
use stickmorph::engine::{Engine, Event, Notice, Status};
use stickmorph::history::{Entry, Kind};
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
    // Игры через запятую, `playing=1` — запущена вторая.
    for (i, name) in get("games").iter().flat_map(|v| v.split(',')).enumerate() {
        let mut set = cfg.tune();
        set.color = [[0xE5, 0x53, 0x4B], [0x22, 0xB8, 0xB0], [0xE0, 0x9A, 0x2B]][i % 3];
        cfg.games.push(Game { name: name.into(), exe: format!(r"D:\Games\{}.exe", name.replace(' ', "")), set });
    }
    st.game = num("playing").and_then(|i| cfg.games.get(i as usize)).map(|g| g.exe.clone());
    if let Some((x, y)) = get("stick").as_deref().and_then(|v| v.split_once(',')) {
        (st.state.lx, st.state.ly) = (x.parse().unwrap(), y.parse().unwrap());
    }
    st.state.gyro = Some([0; 3]);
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
    release.version = "0.13.0".into();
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
    // Связь: `history=bad` с обрывами, `history=new` без записей.
    let history = match get("history").as_deref() {
        Some("new") => Vec::new(),
        kind => history(kind == Some("bad")),
    };
    Shared {
        engine: Arc::new(Mutex::new(Engine::demo(cfg, st, history))),
        updater: Updater::demo(phase),
        setup,
        unseen: Default::default(),
    }
}

/// Пара обычных дней; `bad` — с обрывами.
fn history(bad: bool) -> Vec<Entry> {
    let now = stickmorph::history::now();
    let all = [
        (2900, Kind::On, 90, 0),
        (2830, Kind::Lost, 78, 1400),
        (2700, Kind::Slept, 70, 0),
        (1500, Kind::On, 70, 0),
        (1450, Kind::Lost, 64, 3200),
        (1390, Kind::Lost, 12, 800),
        (1300, Kind::Lost, 9, 0),
        (120, Kind::On, 100, 0),
        (35, Kind::Slept, 92, 0),
        (4, Kind::On, 92, 0),
    ];
    let entry = |(min, kind, charge, ms): (u64, Kind, u8, u64)| Entry {
        at: now - min * 60_000,
        kind,
        usb: false,
        charge: Some(charge),
        ms,
    };
    all.into_iter().filter(|e| bad || e.3 == 0).map(entry).collect()
}

/// Четыре уведомления на одном фоне, картинка для README.
fn gallery(cfg: &Config) -> ColorImage {
    let (scale, [w, h]) = (crate::ui::zoom(), [1670, 480]);
    let mut out = ColorImage::new([w, h], Color32::from_rgba_premultiplied(9, 9, 14, 150));
    let all = [
        (Event::On, Model::DualSense, Link::Bluetooth, 80, false, [0x4D, 0x8D, 0xFF], true),
        (Event::On, Model::DualShock4, Link::Usb, 60, true, [0x4F, 0xB3, 0x5A], false),
        (Event::Off, Model::DualSense, Link::Bluetooth, 55, false, [0x4D, 0x8D, 0xFF], true),
        (Event::Off, Model::DualShock4, Link::Bluetooth, 20, false, [0x4F, 0xB3, 0x5A], false),
    ];
    for (i, (event, model, link, battery, charging, color, dark)) in all.into_iter().enumerate() {
        let n = Notice { event, model, link, battery: Some(battery), charging };
        let img = crate::toast::picture(&n, &Config { color, ..cfg.clone() }, dark, scale);
        // Карточка прижата к правому краю холста: ставим её в середину своей четверти.
        let [iw, ih] = img.size;
        let left = (0..iw).find(|x| img.pixels[ih / 2 * iw + x].a() == 255).unwrap();
        let right = (0..iw).rfind(|x| img.pixels[ih / 2 * iw + x].a() == 255).unwrap();
        let x0 = (w / 4 + i % 2 * w / 2) as i32 - ((left + right) / 2) as i32;
        let y0 = (h / 4 + i / 2 * h / 2) as i32 - (ih / 2) as i32 + if i < 2 { 14 } else { -14 };
        for (k, p) in img.pixels.iter().enumerate() {
            let (x, y) = (x0 + (k % iw) as i32, y0 + (k / iw) as i32);
            if (0..w as i32).contains(&x) && (0..h as i32).contains(&y) {
                let to = &mut out.pixels[y as usize * w + x as usize];
                *to = to.blend(*p);
            }
        }
    }
    out
}

/// `toast=on`, `toast=off` или `toast=low` сохраняет снимок уведомления вместо окна, `toast=all` — картинку для README.
pub fn toast() -> bool {
    let Some(on) = get("toast") else {
        return false;
    };
    let shared = shared();
    let engine = stickmorph::run::lock(&shared.engine);
    let (cfg, st) = (engine.config(), engine.status());
    if on == "all" {
        save(&gallery(&cfg), &cfg);
        return true;
    }
    let n = Notice {
        event: match on.as_str() {
            "on" => Event::On,
            "low" => Event::Low,
            "slept" => Event::Slept,
            _ => Event::Off,
        },
        model: st.pad.map_or(Model::Gps13b, |p| p.model),
        link: st.link.unwrap_or(Link::Bluetooth),
        battery: st.state.battery,
        charging: st.state.charging,
    };
    save(&crate::toast::picture(&n, &cfg, cfg.dark != Some(false), crate::ui::zoom()), &cfg);
    true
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
pub fn save(img: &ColorImage, cfg: &Config) -> bool {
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

pub fn still() -> bool {
    number("still") == Some(1.0)
}

pub fn clicks(time: f64, raw: &mut eframe::egui::RawInput) {
    use eframe::egui::{pos2, Event, Modifiers, PointerButton};
    static STEP: AtomicUsize = AtomicUsize::new(0);
    // `hover=x,y` наводит курсор; с `pace=9` нажатие держится всю запись.
    if let Some((x, y)) = get("hover").as_deref().and_then(|v| v.split_once(',')).filter(|_| time > 0.8) {
        raw.events.push(Event::PointerMoved(pos2(x.parse().unwrap(), y.parse().unwrap())));
    }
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
