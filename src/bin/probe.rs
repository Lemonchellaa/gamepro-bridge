//! Диагностика геймпада: `probe [секунды]` — чтение, `probe rumble` — моторы,
//! `probe xbox` — виртуальный Xbox 360, `probe e2e` — весь путь,
//! `probe live` — весь путь через уже запущенную программу, `probe led` — режимы подсветки.
//! `probe caps` — какие отчёты объявляет геймпад, `probe touch` — касания тачпада.
//! `probe battery` — как меняется заряд, который присылает геймпад.
//! `probe mouse` — двигает курсор и возвращает обратно.
//! `STICKMORPH_PAD` — часть пути геймпада, если их несколько: `vid_054c` по кабелю, `00001124` по Bluetooth.
//! `probe watch` — наблюдение за геймпадом во время игры, печатает только события.
use std::time::{Duration, Instant};
use stickmorph::light::{Effect, Now};
use stickmorph::{config::Config, ds4::*, engine::Engine, hid, usbip::VirtualPad, xpad::XState};
use windows_sys::Win32::UI::Input::XboxController::*;

fn main() -> anyhow::Result<()> {
    let arg = std::env::args().nth(1).unwrap_or_default();
    if let Ok(part) = std::env::var("STICKMORPH_PAD") {
        *stickmorph::run::lock(&hid::ONLY) = part;
    }
    match arg.as_str() {
        "xbox" => return xbox(),
        "e2e" => return e2e(),
        "live" => return live(),
        "watch" => return watch(),
        "mouse" => return mouse(),
        _ => {}
    }
    let Some(pad) = hid::find()? else { anyhow::bail!("геймпад не найден") };
    println!("{}", pad.info.details);
    println!("полный режим: {}", pad.enable_full_reports());
    if arg == "caps" {
        println!("{}\n{:?}", pad.path, pad.strings());
        for r in pad.reports() {
            println!("{} {:#04x}: {} байт", r.0, r.1, r.2);
        }
        for (id, len) in [(0xA3, 49), (0xA4, 14), (0x12, 16), (0x81, 7), (0x20, 64)] {
            println!("настройка {id:#x}: {:02x?}", pad.feature(id, len));
        }
        return Ok(());
    }
    if arg == "battery" {
        return battery(&pad);
    }
    if arg == "touch" {
        return touch(&pad);
    }
    if arg == "led" {
        return led(&pad);
    }
    if arg == "rumble" {
        return rumble(&pad);
    }
    if arg == "off" {
        return off(&pad);
    }
    if arg == "gyro" {
        return gyro(&pad);
    }
    let run = Duration::from_secs(arg.parse().unwrap_or(3));
    let (t, mut n, mut bad, mut last, mut gap) = (Instant::now(), 0u32, 0u32, None, Duration::ZERO);
    let mut buf = vec![0u8; pad.input_len.max(78)];
    let full = if pad.link == Link::Bluetooth { pad.proto.motion().0 } else { 0 };
    let mut prev = Instant::now();
    while t.elapsed() < run {
        let len = pad.read(&mut buf, Duration::from_millis(500))?;
        if len == 0 {
            println!("нет данных 500 мс");
            continue;
        }
        gap = gap.max(prev.elapsed());
        prev = Instant::now();
        if len >= 78 && buf[0] == full && crc32(0xA1, &buf[..74]).to_le_bytes() != buf[74..78] {
            bad += 1;
        }
        n += 1;
        let s = pad.proto.parse(&buf[..len]);
        let pressed = s.map(|s| Btn::ALL.into_iter().filter(|b| s.value(*b) > 0).collect::<Vec<_>>());
        if pressed != last {
            println!("{:?} {s:?} {pressed:?}", t.elapsed());
            last = pressed;
        }
    }
    println!("отчётов={n} id={:#x} ошибок CRC={bad} макс. пауза={gap:?}", buf[0]);
    Ok(())
}

/// Выключает геймпад, если он лежит без дела, и следит, не вернулся ли он сам.
fn off(pad: &hid::Pad) -> anyhow::Result<()> {
    let mut buf = vec![0u8; pad.input_len.max(78)];
    let mut idle = stickmorph::idle::Idle::new(Instant::now());
    let (start, mut longest) = (Instant::now(), Duration::ZERO);
    loop {
        let n = pad.read(&mut buf, Duration::from_millis(100))?;
        anyhow::ensure!(n > 0 || start.elapsed() < Duration::from_secs(60), "геймпад молчит");
        let Some(s) = pad.proto.parse(&buf[..n]) else { continue };
        let rest = idle.step(&s, Instant::now());
        longest = longest.max(rest);
        if rest > Duration::from_secs(15) {
            break;
        }
        if start.elapsed() > Duration::from_secs(50) {
            println!("геймпад трогают, не выключаю; дольше всего лежал {longest:?}");
            return Ok(());
        }
    }
    println!("лежит, выключаю: {}", pad.turn_off());
    let t = Instant::now();
    while pad.read(&mut buf, Duration::from_millis(100)).is_ok() && t.elapsed() < Duration::from_secs(8) {}
    println!("Windows закрыла геймпад через {:?}", t.elapsed());
    std::thread::sleep(Duration::from_secs(12));
    println!("вернулся сам: {}", hid::find()?.is_some());
    Ok(())
}

/// Гироскоп: 10 секунд, по строке в полсекунды — среднее и разброс по каждой оси. Ничего не отправляет.
fn gyro(pad: &hid::Pad) -> anyhow::Result<()> {
    let mut buf = vec![0u8; pad.input_len.max(78)];
    let (full, off) = pad.proto.motion();
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(10) {
        let (t, mut n, mut sum) = (Instant::now(), 0i64, [0i64; 6]);
        let (mut lo, mut hi) = ([i16::MAX; 6], [i16::MIN; 6]);
        while t.elapsed() < Duration::from_millis(500) {
            if pad.read(&mut buf, Duration::from_millis(100))? == 0 || buf[0] != full {
                continue;
            }
            n += 1;
            // Три оси гироскопа лежат прямо перед акселерометром.
            for i in 0..6 {
                let v = i16::from_le_bytes([buf[off - 6 + i * 2], buf[off - 5 + i * 2]]);
                (sum[i], lo[i], hi[i]) = (sum[i] + v as i64, lo[i].min(v), hi[i].max(v));
            }
        }
        let show = |i: usize| format!("{} ({}..{})", sum[i] / n.max(1), lo[i], hi[i]);
        let (g, a) = ([0, 1, 2].map(show), [3, 4, 5].map(show));
        println!("отчётов {n}  гироскоп {}  акселерометр {}", g.join(" "), a.join(" "));
    }
    println!("калибровка: {:02x?}", pad.feature(if pad.link == Link::Usb { 0x02 } else { 0x05 }, 41));
    Ok(())
}

/// Дрожание корпуса по акселерометру: средний модуль разницы соседних отсчётов.
fn shake(pad: &hid::Pad, time: Duration) -> anyhow::Result<f64> {
    let (t, mut prev, mut sum, mut n) = (Instant::now(), None::<[i32; 3]>, 0f64, 0u32);
    let mut buf = vec![0u8; pad.input_len.max(78)];
    let (full, off) = pad.proto.motion();
    while t.elapsed() < time {
        if pad.read(&mut buf, Duration::from_millis(200))? == 0 || buf[0] != full {
            continue;
        }
        let a = [0, 2, 4].map(|i| i16::from_le_bytes([buf[off + i], buf[off + i + 1]]) as i32);
        if let Some(p) = prev {
            sum += (0..3).map(|i| (a[i] - p[i]).abs() as f64).sum::<f64>();
            n += 1;
        }
        prev = Some(a);
    }
    Ok(sum / n.max(1) as f64)
}

fn rumble(pad: &hid::Pad) -> anyhow::Result<()> {
    let sec = Duration::from_millis(1000);
    shake(pad, Duration::from_millis(300))?;
    println!("покой: {:.1}", shake(pad, sec)?);
    for (name, big, small) in [("левый", 255, 0), ("правый", 0, 255), ("стоп", 0, 0)] {
        let r = pad.proto.output(Output { big, small, rgb: [0, 0, 255] });
        let res = pad.write(&r);
        std::thread::sleep(Duration::from_millis(300));
        println!("{name}: запись {res:?}, дрожание {:.1}", shake(pad, sec)?);
    }
    Ok(())
}

/// Ждёт геймпад XInput и возвращает номер слота, которого не было в `before`.
fn xinput_slot(before: [bool; 4]) -> anyhow::Result<u32> {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(15) {
        if let Some(i) = (0..4).find(|i| !before[*i as usize] && xinput(*i).is_some()) {
            return Ok(i);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    anyhow::bail!("XInput не увидел геймпад")
}

fn xinput(i: u32) -> Option<XINPUT_GAMEPAD> {
    unsafe {
        let mut s: XINPUT_STATE = std::mem::zeroed();
        (XInputGetState(i, &mut s) == 0).then_some(s.Gamepad)
    }
}

fn vibrate(i: u32, left: u16, right: u16) -> u32 {
    unsafe { XInputSetState(i, &XINPUT_VIBRATION { wLeftMotorSpeed: left, wRightMotorSpeed: right }) }
}

/// Виртуальный Xbox 360 без настоящего геймпада: кнопки и вибрация через XInput.
fn xbox() -> anyhow::Result<()> {
    let before = [0, 1, 2, 3].map(|i| xinput(i).is_some());
    let v = VirtualPad::plug(Default::default())?;
    let i = xinput_slot(before)?;
    println!("XInput слот {i}");
    let mut fails = 0;
    for bit in (0..16).filter(|b| *b != 10 && *b != 11) {
        let want = XState { buttons: 1 << bit, lt: 10 + bit, rt: 200, lx: -32767, ly: 32767, rx: 1234, ry: -5 };
        v.update(&want);
        std::thread::sleep(Duration::from_millis(40));
        let g = xinput(i).unwrap();
        let got = XState {
            buttons: g.wButtons,
            lt: g.bLeftTrigger,
            rt: g.bRightTrigger,
            lx: g.sThumbLX,
            ly: g.sThumbLY,
            rx: g.sThumbRX,
            ry: g.sThumbRY,
        };
        if got != want {
            fails += 1;
            println!("ожидалось {want:?}\nполучено  {got:?}");
        }
    }
    for (l, r) in [(0xFFFF, 0), (0, 0x8000), (0, 0)] {
        let code = vibrate(i, l, r);
        std::thread::sleep(Duration::from_millis(100));
        let g = v.rumble();
        println!("вибрация {l:#x}/{r:#x}: код {code}, пришло {}/{}", g.big, g.small);
        fails += (g.big != (l >> 8) as u8 || g.small != (r >> 8) as u8) as i32;
    }
    drop(v);
    std::thread::sleep(Duration::from_secs(1));
    println!("после отключения слот занят: {}", xinput(i).is_some());
    println!("ошибок: {fails}");
    Ok(())
}

/// Весь путь: игра (XInput) → виртуальный Xbox → моторы геймпада → акселерометр.
fn e2e() -> anyhow::Result<()> {
    let before = [0, 1, 2, 3].map(|i| xinput(i).is_some());
    let mut e = Engine::start(Config::default());
    let i = xinput_slot(before)?;
    println!("XInput слот {i}, {:?}", e.status());
    let Some(pad) = hid::find()? else { anyhow::bail!("геймпад не найден") };
    let sec = Duration::from_millis(1000);
    for (name, l, r) in
        [("покой", 0, 0), ("левый", 0xFFFF, 0), ("правый", 0, 0xFFFF), ("половина левого", 0x8000, 0), ("стоп", 0, 0)]
    {
        vibrate(i, l, r);
        std::thread::sleep(Duration::from_millis(400));
        println!("{name}: дрожание {:.1}", shake(&pad, sec)?);
    }
    vibrate(i, 0xFFFF, 0xFFFF);
    std::thread::sleep(Duration::from_millis(300));
    e.stop();
    std::thread::sleep(Duration::from_millis(400));
    println!("выход при включённой вибрации: дрожание {:.1}", shake(&pad, sec)?);
    Ok(())
}

/// Вибрация через уже запущенную программу.
fn live() -> anyhow::Result<()> {
    let Some(i) = (0..4).find(|i| xinput(*i).is_some()) else { anyhow::bail!("XInput не видит геймпад") };
    let Some(pad) = hid::find()? else { anyhow::bail!("геймпад не найден") };
    for (name, l, r) in [("покой", 0, 0), ("левый", 0xFFFF, 0), ("правый", 0, 0xFFFF), ("стоп", 0, 0)]
    {
        vibrate(i, l, r);
        std::thread::sleep(Duration::from_millis(400));
        println!("{name}: дрожание {:.1}", shake(&pad, Duration::from_millis(700))?);
    }
    Ok(())
}

/// Все режимы подсветки по 4 секунды, в конце пульсация, как при заряде 25 %.
fn led(pad: &hid::Pad) -> anyhow::Result<()> {
    let mut c = Config { light_speed: 80, ..Default::default() };
    let show = |rgb| pad.write(&pad.proto.output(Output { rgb, ..Default::default() }));
    for (effect, name) in Effect::ALL.into_iter().chain([(Effect::Steady, "низкий заряд")]) {
        c.effect = effect;
        let (t, mut n, mut seen) = (Instant::now(), 0, std::collections::BTreeSet::new());
        while t.elapsed() < Duration::from_secs(4) {
            let time = t.elapsed().as_secs_f32();
            let battery = match (name, effect) {
                ("низкий заряд", _) => 25,
                (_, Effect::Battery) => 95 - (time * 20.0) as u8,
                _ => 95,
            };
            let charging = effect == Effect::Battery;
            let rgb = c.led(Now { battery: Some(battery), charging, power: (time * 255.0) as u8, time });
            show(rgb)?;
            seen.insert(rgb);
            n += 1;
            std::thread::sleep(Duration::from_millis(40));
        }
        println!("{name}: кадров {n}, разных цветов {}", seen.len());
    }
    Ok(show(Config::default().led(Now::default()))?)
}

/// Наблюдение во время игры. Ничего не отправляет на геймпад.
fn watch() -> anyhow::Result<()> {
    let t0 = Instant::now();
    let say = |s: String| println!("[{:>5} с] {s}", t0.elapsed().as_secs());
    let mut seen = 0u16; // кнопки, уже дошедшие до XInput
    let mut axes = [false; 6];
    let mut slot = None;
    let mut buzzing = false;
    loop {
        let Ok(Some(pad)) = hid::find() else {
            say("геймпад недоступен".into());
            std::thread::sleep(Duration::from_secs(3));
            continue;
        };
        say(format!("геймпад на связи: {:?}", pad.link));
        let mut buf = vec![0u8; pad.input_len.max(78)];
        let off = pad.proto.motion().1;
        let (mut prev, mut sum, mut n) = (None::<[i32; 3]>, 0f64, 0u32);
        let (mut tick, mut last) = (Instant::now(), Instant::now());
        let mut battery = None;
        loop {
            match pad.read(&mut buf, Duration::from_millis(100)) {
                Ok(0) => {}
                Ok(len) => {
                    if last.elapsed() > Duration::from_millis(250) {
                        say(format!("пауза связи {} мс", last.elapsed().as_millis()));
                    }
                    last = Instant::now();
                    if let Some(b) = pad.proto.parse(&buf[..len]).and_then(|s| s.battery) {
                        if battery != Some(b) {
                            say(format!("заряд {b}%"));
                            battery = Some(b);
                        }
                        let a = [0, 2, 4].map(|i| i16::from_le_bytes([buf[off + i], buf[off + i + 1]]) as i32);
                        if let Some(p) = prev {
                            sum += (0..3).map(|i| (a[i] - p[i]).abs() as f64).sum::<f64>();
                            n += 1;
                        }
                        prev = Some(a);
                    }
                }
                Err(e) => {
                    say(format!("связь потеряна: {e}"));
                    break;
                }
            }
            let now = (0..4).find(|i| xinput(*i).is_some());
            if now != slot {
                say(format!("слот XInput: {slot:?} -> {now:?}"));
                slot = now;
            }
            if let Some(g) = now.and_then(xinput) {
                if g.wButtons & !seen != 0 {
                    say(format!("новая кнопка дошла до Windows: {:#06x}", g.wButtons & !seen));
                    seen |= g.wButtons;
                }
                let v = [
                    g.bLeftTrigger > 60,
                    g.bRightTrigger > 60,
                    g.sThumbLX.unsigned_abs() > 16000,
                    g.sThumbLY.unsigned_abs() > 16000,
                    g.sThumbRX.unsigned_abs() > 16000,
                    g.sThumbRY.unsigned_abs() > 16000,
                ];
                for (i, name) in ["LT", "RT", "левый стик X", "левый стик Y", "правый стик X", "правый стик Y"]
                    .into_iter()
                    .enumerate()
                {
                    if v[i] && !axes[i] {
                        axes[i] = true;
                        say(format!("ось дошла до Windows: {name}"));
                    }
                }
            }
            if tick.elapsed() > Duration::from_millis(500) {
                let s = sum / n.max(1) as f64;
                if (s > 90.0) != buzzing {
                    buzzing = s > 90.0;
                    say(format!(
                        "{} (дрожание {s:.0})",
                        if buzzing {
                            "вибрация началась"
                        } else {
                            "вибрация закончилась"
                        }
                    ));
                }
                (tick, sum, n) = (Instant::now(), 0.0, 0);
            }
        }
    }
}

/// Тачпад: минуту печатает изменения данных о пальцах и нажатия кнопок.
fn touch(pad: &hid::Pad) -> anyhow::Result<()> {
    let mut buf = vec![0u8; pad.input_len.max(78)];
    let off = if pad.link == Link::Usb { 1 } else { 3 };
    let (t, mut last, mut shown) = (Instant::now(), Vec::new(), Instant::now());
    while t.elapsed() < Duration::from_secs(60) {
        if pad.read(&mut buf, Duration::from_millis(200))? == 0 || (pad.link == Link::Bluetooth && buf[0] != 0x11) {
            continue;
        }
        let d = &buf[off..];
        let now = [&d[4..7], &d[32..33], &d[34..42]].concat();
        // Счётчик отчётов в старших битах байта 6 меняется всегда.
        let key: Vec<u8> = now.iter().enumerate().map(|(i, b)| if i == 2 { b & 3 } else { *b }).collect();
        if key != last && shown.elapsed() > Duration::from_millis(60) {
            println!(
                "{:>5} мс кнопки {:02x?} пакетов {} пальцы {:02x?}",
                t.elapsed().as_millis(),
                &now[..3],
                now[3],
                &now[4..]
            );
            (last, shown) = (key, Instant::now());
        }
    }
    println!("конец");
    Ok(())
}

/// Сдвигает курсор на 60 точек и обратно: доходят ли действия мыши до Windows.
fn mouse() -> anyhow::Result<()> {
    use stickmorph::touch::{send, Action::Move};
    use windows_sys::Win32::{Foundation::POINT, UI::WindowsAndMessaging::GetCursorPos};
    let at = || unsafe {
        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        (p.x, p.y)
    };
    let a = at();
    send(&[Move(60, 0)]);
    std::thread::sleep(Duration::from_millis(50));
    let b = at();
    send(&[Move(-60, 0)]);
    std::thread::sleep(Duration::from_millis(50));
    println!("курсор: {a:?} -> {b:?} -> {:?}", at());
    Ok(())
}

/// Заряд: 40 секунд, по строке в полсекунды — сколько раз пришёл каждый уровень.
fn battery(pad: &hid::Pad) -> anyhow::Result<()> {
    let mut buf = vec![0u8; pad.input_len.max(78)];
    let off = if pad.link == Link::Usb { 1 } else { 3 };
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(40) {
        let (t, mut seen, mut raw) = (Instant::now(), std::collections::BTreeMap::new(), (255u8, 0u8));
        while t.elapsed() < Duration::from_millis(500) {
            if pad.read(&mut buf, Duration::from_millis(100))? == 0 || (pad.link == Link::Bluetooth && buf[0] != 0x11) {
                continue;
            }
            let d = &buf[off..];
            *seen.entry(d[29]).or_insert(0) += 1;
            raw = (raw.0.min(d[11]), raw.1.max(d[11]));
        }
        let seen: Vec<_> = seen.iter().map(|(v, n)| format!("{v:#04x}×{n}")).collect();
        println!(
            "{:>5.1} с  байт 29: {}  байт 11: {}..{}",
            start.elapsed().as_secs_f32(),
            seen.join(" "),
            raw.0,
            raw.1
        );
    }
    Ok(())
}
