//! Диагностика геймпада: `probe [секунды]` — чтение, `probe rumble` — моторы,
//! `probe xbox` — виртуальный Xbox 360, `probe e2e` — весь путь,
//! `probe live` — весь путь через уже запущенную программу, `probe led` — цвета и пульсация.
//! `probe watch` — наблюдение за геймпадом во время игры, печатает только события.
use gamepro_bridge::{config::Config, ds4::*, engine::Engine, hid, usbip::VirtualPad, xpad::XState};
use std::time::{Duration, Instant};
use windows_sys::Win32::UI::Input::XboxController::*;

fn main() -> anyhow::Result<()> {
    let arg = std::env::args().nth(1).unwrap_or_default();
    match arg.as_str() {
        "xbox" => return xbox(),
        "e2e" => return e2e(),
        "live" => return live(),
        "watch" => return watch(),
        _ => {}
    }
    let Some(pad) = hid::find()? else { anyhow::bail!("геймпад не найден") };
    println!("{:?} in={} out={}", pad.link, pad.input_len, pad.output_len);
    println!("полный режим: {}", pad.enable_full_reports());
    if arg == "led" {
        return led(&pad);
    }
    if arg == "rumble" {
        return rumble(&pad);
    }
    let run = Duration::from_secs(arg.parse().unwrap_or(3));
    let (t, mut n, mut bad, mut last, mut gap) = (Instant::now(), 0u32, 0u32, None, Duration::ZERO);
    let mut buf = vec![0u8; pad.input_len.max(78)];
    let mut prev = Instant::now();
    while t.elapsed() < run {
        let len = pad.read(&mut buf, Duration::from_millis(500))?;
        if len == 0 {
            println!("нет данных 500 мс");
            continue;
        }
        gap = gap.max(prev.elapsed());
        prev = Instant::now();
        if buf[0] == 0x11 && crc32(0xA1, &buf[..74]).to_le_bytes() != buf[74..78] {
            bad += 1;
        }
        n += 1;
        let s = parse_input(pad.link, &buf[..len]);
        let pressed = s.map(|s| Btn::ALL.into_iter().filter(|b| s.value(*b) > 0).collect::<Vec<_>>());
        if pressed != last {
            println!("{:?} {s:?} {pressed:?}", t.elapsed());
            last = pressed;
        }
    }
    println!("отчётов={n} id={:#x} ошибок CRC={bad} макс. пауза={gap:?}", buf[0]);
    Ok(())
}

/// Дрожание корпуса по акселерометру: средний модуль разницы соседних отсчётов.
fn shake(pad: &hid::Pad, time: Duration) -> anyhow::Result<f64> {
    let (t, mut prev, mut sum, mut n) = (Instant::now(), None::<[i32; 3]>, 0f64, 0u32);
    let mut buf = vec![0u8; pad.input_len.max(78)];
    let off = if pad.link == Link::Usb { 1 } else { 3 } + 18;
    while t.elapsed() < time {
        if pad.read(&mut buf, Duration::from_millis(200))? == 0 || (pad.link == Link::Bluetooth && buf[0] != 0x11) {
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
        let r = build_output(pad.link, Output { big, small, rgb: [0, 0, 255] });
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
    let v = VirtualPad::plug()?;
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

/// Все цвета программы, затем пульсация, как при заряде 25 %.
fn led(pad: &hid::Pad) -> anyhow::Result<()> {
    let show = |rgb| pad.write(&build_output(pad.link, Output { rgb, ..Default::default() }));
    let mut c = Config::default();
    for color in [
        [0x22, 0xB8, 0xB0],
        [0x4F, 0xB3, 0x5A],
        [0xE0, 0x9A, 0x2B],
        [0xE5, 0x53, 0x4B],
        [0xD7, 0x65, 0xB4],
        [0x4D, 0x8D, 0xFF],
    ] {
        c.color = color;
        println!("{color:?} -> {:?}", c.led());
        show(c.led())?;
        std::thread::sleep(Duration::from_millis(900));
    }
    let (t, mut n) = (Instant::now(), 0);
    while t.elapsed() < Duration::from_secs(6) {
        let k = c.pulse(Some(25), false, t.elapsed().as_secs_f32());
        show(c.led().map(|v| (v as f32 * k).round() as u8))?;
        n += 1;
        std::thread::sleep(Duration::from_millis(40));
    }
    println!("пульсация: отправлено {n} кадров без ошибок");
    Ok(show(c.led())?)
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
        let off = if pad.link == Link::Usb { 1 } else { 3 } + 18;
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
                    if let Some(b) = parse_input(pad.link, &buf[..len]).and_then(|s| s.battery) {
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
