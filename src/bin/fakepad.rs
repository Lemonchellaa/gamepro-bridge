//! Поддельный геймпад по USB: проверяет весь путь программы без настоящего.
//! `fakepad dualsense | old | edge | ds4 | dongle | copy` — Windows видит геймпад, программа читает его кнопки,
//! создаёт Xbox 360, а вибрация и цвет возвращаются на подделку.
//! Второе слово `ps` — нажать и PS (откроется игровая панель Windows), `hide` — проверить скрытие от игр.
//! `old` — DualSense со старой прошивкой, `copy` — копия DualShock 4 с придуманным адресом.
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use stickmorph::ds4::{Btn, Link};
use stickmorph::engine::{Engine, Event, Status};
use stickmorph::model::{Model, DONGLE};
use stickmorph::usbip::*;
use stickmorph::{config::Config, run::lock};
use windows_sys::Win32::UI::Input::XboxController::*;

#[derive(Clone, Copy)]
struct Kind {
    model: Model,
    pid: u16,
    /// Длина выходного отчёта вместе с номером.
    out: usize,
    firmware: u16,
    /// Адрес, от младшего байта.
    address: [u8; 6],
}

#[derive(Default)]
struct State {
    report: Vec<u8>,
    /// Выходные отчёты, которые прислала программа.
    got: Vec<(Instant, Vec<u8>)>,
    pending: VecDeque<(u32, usize)>,
    socket: Option<TcpStream>,
    /// Порт драйвера USBip.
    port: Option<u32>,
    /// Отчёты не идут, запись не проходит: так ведёт себя геймпад, который драйвер убрал не до конца.
    dead: bool,
}

type Shared = Arc<Mutex<State>>;

impl Kind {
    fn dualsense(&self) -> bool {
        self.model.is_dualsense()
    }

    fn hid_descriptor(&self) -> Vec<u8> {
        let out = (self.out - 1) as u8;
        let mut d = vec![0x05, 1, 0x09, 5, 0xA1, 1, 0x85, 1];
        // Стики и курки одним блоком байт, дальше данные изготовителя: важны номера и длины отчётов.
        d.extend([0x09, 0x30, 0x09, 0x31, 0x09, 0x32, 0x09, 0x35, 0x15, 0, 0x26, 255, 0, 0x75, 8, 0x95, 4, 0x81, 2]);
        d.extend([0x06, 0, 0xFF, 0x09, 0x20, 0x95, 59, 0x81, 2]);
        d.extend([0x85, if self.dualsense() { 2 } else { 5 }, 0x09, 0x23, 0x95, out, 0x91, 2]);
        let features: &[(u8, u8)] = if self.dualsense() {
            &[(0x05, 40), (0x09, 19), (0x20, 63)]
        } else {
            &[(0x02, 36), (0x12, 15), (0xA3, 48)]
        };
        for (id, len) in features {
            d.extend([0x85, *id, 0x09, 0x24, 0x95, *len, 0xB1, 2]);
        }
        d.push(0xC0);
        d
    }

    fn config(&self) -> Vec<u8> {
        let hid = (self.hid_descriptor().len() as u16).to_le_bytes();
        let mut c = vec![9, 2, 41, 0, 1, 1, 0, 0xC0, 250];
        c.extend([9, 4, 0, 0, 2, 3, 0, 0, 0]);
        c.extend([9, 0x21, 0x11, 1, 0, 1, 0x22, hid[0], hid[1]]);
        c.extend([7, 5, 0x81, 3, 64, 0, 4]);
        c.extend([7, 5, 0x02, 3, 64, 0, 4]);
        c
    }

    /// Ответ на управляющий запрос; `None` — такого геймпад не умеет.
    fn control(&self, s: &[u8]) -> Option<Vec<u8>> {
        let text = |t: &str| {
            let mut v = vec![2 + 2 * t.len() as u8, 3];
            v.extend(t.encode_utf16().flat_map(u16::to_le_bytes));
            v
        };
        let mut d = match (s[0], s[1], s[3], s[2]) {
            (0x80, 6, 1, _) => {
                let p = self.pid.to_le_bytes();
                vec![18, 1, 0, 2, 0, 0, 0, 64, 0x4C, 0x05, p[0], p[1], 0, 1, 1, 2, 0, 1]
            }
            (0x80, 6, 2, _) => self.config(),
            (0x80, 6, 3, 0) => vec![4, 3, 9, 4],
            (0x80, 6, 3, 1) => text("Fake"),
            (0x80, 6, 3, 2) => text("Wireless Controller"),
            (0x81, 6, 0x22, _) => self.hid_descriptor(),
            (0xA1, 1, 3, id) => {
                let mut b = vec![0u8; if self.dualsense() { 64 } else { 49 }];
                b[0] = id;
                match (self.dualsense(), id) {
                    (true, 0x20) => b[44..46].copy_from_slice(&self.firmware.to_le_bytes()),
                    (false, 0xA3) => b[41..43].copy_from_slice(&self.firmware.to_le_bytes()),
                    (false, 0x12) => b[1..7].copy_from_slice(&self.address),
                    (false, 0x02) | (true, 0x05) => {}
                    _ => return None,
                }
                b
            }
            (0x80..=0x82, 0, ..) => vec![0, 0],
            (k, ..) if k & 0x80 == 0 => vec![],
            _ => return None,
        };
        d.truncate(u16::from_le_bytes([s[6], s[7]]) as usize);
        Some(d)
    }

    /// Входной отчёт USB: нажатая кнопка, курки, палец и заряд 7 делений.
    fn report(&self, press: Option<Btn>, sticks: [u8; 4], triggers: [u8; 2]) -> Vec<u8> {
        let mut d = [0u8; 63];
        d[..4].copy_from_slice(&sticks);
        let mut b = [8u8, 0, 0];
        match press {
            Some(Btn::Up) => b[0] = 0,
            Some(Btn::Right) => b[0] = 2,
            Some(Btn::Down) => b[0] = 4,
            Some(Btn::Left) => b[0] = 6,
            Some(x) => {
                let (i, mask) = match x {
                    Btn::Square => (0, 0x10),
                    Btn::Cross => (0, 0x20),
                    Btn::Circle => (0, 0x40),
                    Btn::Triangle => (0, 0x80),
                    Btn::L1 => (1, 1),
                    Btn::R1 => (1, 2),
                    Btn::Share => (1, 0x10),
                    Btn::Options => (1, 0x20),
                    Btn::L3 => (1, 0x40),
                    Btn::R3 => (1, 0x80),
                    Btn::Ps => (2, 1),
                    _ => (2, 2),
                };
                b[i] |= mask;
            }
            None => {}
        }
        // Палец в точке 960, 500.
        let finger = [0x05, 0xC0, 0x43, 0x1F, 0x80, 0, 0, 0];
        if self.dualsense() {
            d[4..6].copy_from_slice(&triggers);
            d[7..10].copy_from_slice(&b);
            d[32..40].copy_from_slice(&finger);
            d[52] = 0x07;
        } else {
            d[4..7].copy_from_slice(&b);
            d[7..9].copy_from_slice(&triggers);
            d[29] = 0x07;
            d[32] = 1;
            d[34..42].copy_from_slice(&finger);
        }
        [&[1], &d[..]].concat()
    }
}

fn serve(kind: Kind, mut s: TcpStream, shared: Shared) -> std::io::Result<()> {
    s.set_nodelay(true)?;
    let mut head = [0u8; 40];
    s.read_exact(&mut head[..8])?;
    if u16::from_be_bytes([head[2], head[3]]) != REQ_IMPORT {
        return Ok(());
    }
    s.read_exact(&mut head[8..])?;
    let mut r = op_reply(REQ_IMPORT, 0);
    r.extend(device_info([0x054C, kind.pid, 0x0100], [0; 3], 1));
    s.write_all(&r)?;
    lock(&shared).socket = Some(s.try_clone()?);
    let sender = shared.clone();
    std::thread::spawn(move || loop {
        // Как настоящий: отчёт каждые 4 мс, даже если ничего не изменилось.
        std::thread::sleep(Duration::from_millis(4));
        let mut st = lock(&sender);
        if st.dead {
            continue;
        }
        let Some((seq, len)) = st.pending.pop_front() else { continue };
        let r = st.report.clone();
        let n = r.len().min(len);
        if st.socket.as_mut().is_none_or(|s| s.write_all(&ret_submit(seq, 0, n, &r[..n])).is_err()) {
            break;
        }
    });
    let mut h = [0u8; 48];
    loop {
        s.read_exact(&mut h)?;
        let (seq, dir_in, ep, len) = (be32(&h, 4), be32(&h, 12) == 1, be32(&h, 16), be32(&h, 24) as usize);
        if be32(&h, 0) == CMD_UNLINK {
            let mut st = lock(&shared);
            let found = st.pending.iter().position(|p| p.0 == be32(&h, 20)).map(|i| st.pending.remove(i));
            s.write_all(&ret_unlink(seq, if found.is_some() { ECONNRESET } else { 0 }))?;
            continue;
        }
        let mut data = vec![0u8; if dir_in { 0 } else { len }];
        s.read_exact(&mut data)?;
        let mut st = lock(&shared);
        let reply = match (ep, dir_in) {
            (0, _) => match kind.control(&h[40..48]) {
                Some(d) if dir_in => ret_submit(seq, 0, d.len().min(len), &d[..d.len().min(len)]),
                Some(_) => ret_submit(seq, 0, len, &[]),
                None => ret_submit(seq, EPIPE, 0, &[]),
            },
            (_, true) => {
                st.pending.push_back((seq, len));
                continue;
            }
            _ if st.dead => ret_submit(seq, EPIPE, 0, &[]),
            _ => {
                st.got.push((Instant::now(), data));
                ret_submit(seq, 0, len, &[])
            }
        };
        s.write_all(&reply)?;
    }
}

/// Подключает подделку к Windows.
fn plug(kind: Kind) -> anyhow::Result<Shared> {
    let shared: Shared = Default::default();
    lock(&shared).report = kind.report(None, [128; 4], [0; 2]);
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    let sh = shared.clone();
    std::thread::spawn(move || {
        for s in listener.incoming().flatten() {
            let sh = sh.clone();
            std::thread::spawn(move || serve(kind, s, sh));
        }
    });
    let port = attach_port(port)?;
    anyhow::ensure!(port.is_some(), "USBip не назвал порт: после отключения останутся попытки его вернуть");
    lock(&shared).port = port;
    Ok(shared)
}

fn unplug(shared: &Shared) {
    let port = lock(shared).port.take();
    if let Some(p) = port {
        let _ = detach(p);
    }
    if let Some(s) = lock(shared).socket.take() {
        let _ = s.shutdown(Shutdown::Both);
    }
}

fn xinput(i: u32) -> Option<XINPUT_GAMEPAD> {
    unsafe {
        let mut s: XINPUT_STATE = std::mem::zeroed();
        (XInputGetState(i, &mut s) == 0).then_some(s.Gamepad)
    }
}

/// Запущена ли сама программа: у неё есть общее событие «показать окно».
fn app_running() -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenEventW, PROCESS_SYNCHRONIZE};
    let name: Vec<u16> = "Local\\GameProBridge.Show\0".encode_utf16().collect();
    unsafe {
        let h = OpenEventW(PROCESS_SYNCHRONIZE, 0, name.as_ptr());
        !h.is_null() && CloseHandle(h) != 0
    }
}

/// Ждёт до 12 секунд.
fn wait<T>(what: &str, mut f: impl FnMut() -> Option<T>) -> anyhow::Result<T> {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(12) {
        if let Some(x) = f() {
            return Ok(x);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    anyhow::bail!("не дождались: {what}")
}

/// Через сколько миллисекунд условие выполнилось; `None` — не выполнилось за полсекунды.
fn soon(mut ok: impl FnMut() -> bool) -> Option<u128> {
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(500) {
        if ok() {
            return Some(t.elapsed().as_millis());
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    None
}

/// Скрытие от игр: включает его в настройках движка, проверяет чужой программой и возвращает как было.
fn hiding(engine: &mut Engine, check: &mut impl FnMut(&str, bool)) -> anyhow::Result<()> {
    use stickmorph::setup::{Hiding, Setup};
    use stickmorph::{hid, hidhide};
    let device = hid::connected();
    println!("{device:?}");
    let path = format!(r"\\?\{}#{{4d1e55b2-f16f-11cf-88cb-001111000030}}", device[0].replace('\\', "#"));
    // PowerShell нет в списке разрешённых, для него всё как для игры.
    let code = "$t='[DllImport(\"kernel32.dll\",CharSet=CharSet.Unicode,SetLastError=true)] public static extern IntPtr CreateFileW(string p,uint a,uint s,IntPtr x,uint c,uint f,IntPtr h);';\
        $k=Add-Type -Name K -Namespace N -MemberDefinition $t -PassThru;\
        [long]$k::CreateFileW($env:PAD,3221225472,3,0,3,0,0) -ne -1";
    let opens = || {
        let mut shell = std::process::Command::new("powershell");
        shell.args(["-NoProfile", "-Command", code]).env("PAD", &path);
        shell.output().map(|o| String::from_utf8_lossy(&o.stdout).trim() == "True").unwrap_or(false)
    };
    check("до скрытия чужая программа открывает геймпад", opens());
    engine.set_config(&Config { hide_pad: true, touch_mouse: false, ..Default::default() });
    let hidden = wait("скрытие", || hidhide::hides(&device).ok().filter(|h| *h));
    check("движок скрыл геймпад", hidden.is_ok());
    check("чужая программа его не открывает", !opens());
    check("нашей программе он доступен", hid::find().is_ok_and(|p| p.is_some()));
    engine.set_config(&Config { touch_mouse: false, ..Default::default() });
    hidhide::show()?;
    check("после возврата открывает снова", opens());
    let switch = std::sync::Arc::new(Setup::default());
    for on in [true, false] {
        switch.set_hiding(on);
        let done =
            wait("переключатель", || Some(switch.hiding()).filter(|h| !matches!(h, Hiding::Busy(_))))?;
        check(&format!("переключатель: {on}"), done == Hiding::Known { on, fresh: true } && opens() != on);
    }
    Ok(())
}

fn main() -> anyhow::Result<()> {
    let sony = [1, 2, 3, 4, 5, 0xA4];
    let kind = match std::env::args().nth(1).as_deref() {
        Some("dualsense") => Kind { model: Model::DualSense, pid: 0x0CE6, out: 48, firmware: 0x0224, address: sony },
        Some("old") => Kind { model: Model::DualSense, pid: 0x0CE6, out: 48, firmware: 0x0110, address: sony },
        Some("edge") => Kind { model: Model::DualSenseEdge, pid: 0x0DF2, out: 64, firmware: 0x0100, address: sony },
        Some("ds4") => Kind { model: Model::DualShock4, pid: 0x05C4, out: 32, firmware: 0x0100, address: sony },
        Some("dongle") => Kind { model: Model::DualShock4, pid: DONGLE, out: 32, firmware: 0x0100, address: sony },
        Some("copy") => {
            Kind { model: Model::Gps13b, pid: 0x05C4, out: 32, firmware: 0xA007, address: [1, 2, 3, 4, 5, 0x8A] }
        }
        _ => anyhow::bail!("fakepad dualsense | old | edge | ds4 | dongle | copy"),
    };
    let (start, rest) = (Instant::now(), [128u8; 4]);
    let shared = plug(kind)?;
    // Настоящий геймпад по Bluetooth не трогаем: у него путь записан иначе.
    // К адаптеру позже добавится второй геймпад, поэтому его номер не уточняем.
    *lock(&stickmorph::hid::ONLY) =
        if kind.pid == DONGLE { "vid_054c&pid_0".into() } else { format!("vid_054c&pid_{:04x}", kind.pid) };

    let before = [0, 1, 2, 3].map(|i| xinput(i).is_some());
    // Мышь выключена: подделка не должна двигать курсор.
    let cfg = Config { touch_mouse: false, ..Default::default() };
    let (color, mut engine) = (cfg.led(Default::default()), Engine::start(cfg));
    let notices = engine.take_notices().unwrap();
    let heard = |on: bool| notices.recv_timeout(Duration::from_secs(12)).is_ok_and(|n| (n.event == Event::On) == on);
    let st =
        wait("геймпад в программе", || Some(engine.status()).filter(|s| s.state.battery.is_some()));
    if st.is_err() && engine.status().pad.is_some() {
        println!("геймпад найден, но Windows не отдаёт отчёты: не открыта ли игровая панель (Win+G)?");
    }
    let st: Status = st?;
    let info = st.pad.clone().unwrap();
    println!("{}", info.details);
    let mut bad = 0;
    let mut check = |what: &str, ok: bool| {
        println!("{} {what}", if ok { "да " } else { "НЕТ" });
        bad += !ok as u32;
    };
    check("модель определена", info.model == kind.model);
    let told = notices.recv_timeout(Duration::from_secs(1)).ok();
    check(
        "уведомление о подключении",
        told.is_some_and(|n| n.event == Event::On && n.model == kind.model && n.battery == Some(75)),
    );
    check("связь USB", st.link == Some(Link::Usb));
    check("заряд 75 %", (st.state.battery, st.state.charging) == (Some(75), false));
    check("палец на месте", st.state.touch[0].map(|f| (f.x, f.y)) == Some((960, 500)));
    let t = Instant::now();
    let slot = wait("слот XInput", || (0..4).find(|i| !before[*i as usize] && xinput(*i).is_some()))?;
    // Дольше — значит, драйвер USBip занят попытками вернуть прошлые устройства.
    let ms = t.elapsed().as_millis();
    check(&format!("Xbox 360 появился, {ms} мс"), ms < 1500);

    let buttons = [
        (Btn::Cross, XINPUT_GAMEPAD_A),
        (Btn::Circle, XINPUT_GAMEPAD_B),
        (Btn::Square, XINPUT_GAMEPAD_X),
        (Btn::Triangle, XINPUT_GAMEPAD_Y),
        (Btn::Up, XINPUT_GAMEPAD_DPAD_UP),
        (Btn::Down, XINPUT_GAMEPAD_DPAD_DOWN),
        (Btn::Left, XINPUT_GAMEPAD_DPAD_LEFT),
        (Btn::Right, XINPUT_GAMEPAD_DPAD_RIGHT),
        (Btn::L1, XINPUT_GAMEPAD_LEFT_SHOULDER),
        (Btn::R1, XINPUT_GAMEPAD_RIGHT_SHOULDER),
        (Btn::L3, XINPUT_GAMEPAD_LEFT_THUMB),
        (Btn::R3, XINPUT_GAMEPAD_RIGHT_THUMB),
        (Btn::Share, XINPUT_GAMEPAD_BACK),
        (Btn::Options, XINPUT_GAMEPAD_START),
    ];
    let (mut wrong, mut slowest) = (vec![], 0);
    for (b, want) in buttons {
        lock(&shared).report = kind.report(Some(b), rest, [0; 2]);
        match soon(|| xinput(slot).is_some_and(|g| g.wButtons == want)) {
            Some(ms) => slowest = slowest.max(ms),
            None => wrong.push(b),
        }
    }
    check(&format!("14 кнопок, до {slowest} мс, ошибки: {wrong:?}"), wrong.is_empty());
    // Запущенный рядом Stickmorph тоже видит подделку и щёлкнул бы мышью там, где стоит курсор.
    let alone = !app_running();
    if !alone {
        println!("—   тачпад не нажимаю: запущен Stickmorph");
    }
    // PS открывает игровую панель Windows, а при ней отчёты геймпада другим программам не приходят.
    let ps = std::env::args().any(|a| a == "ps");
    for b in [Btn::Ps, Btn::Touch].into_iter().filter(|b| if *b == Btn::Ps { ps } else { alone }) {
        lock(&shared).report = kind.report(Some(b), rest, [0; 2]);
        check(&format!("{b:?} видна программе"), soon(|| engine.status().state.value(b) == 255).is_some());
    }
    lock(&shared).report = kind.report(None, [0, 255, 255, 0], [90, 255]);
    let moved = |g: XINPUT_GAMEPAD| {
        let far = [-g.sThumbLX as i32, -g.sThumbLY as i32, g.sThumbRX as i32, g.sThumbRY as i32];
        far.iter().all(|v| *v > 20000) && (g.bLeftTrigger, g.bRightTrigger) == (90, 255)
    };
    check("стики и курки", soon(|| xinput(slot).is_some_and(moved)).is_some());

    if kind.pid == DONGLE {
        // Геймпад выключили с зажатыми кнопками: адаптер шлёт отчёты дальше, но в них мусор.
        let mut empty = vec![0u8; 64];
        (empty[0], empty[31]) = (1, 0x04);
        lock(&shared).report = empty;
        let idle = |g: XINPUT_GAMEPAD| {
            let axes = [g.sThumbLX, g.sThumbLY, g.sThumbRX, g.sThumbRY];
            (g.wButtons, g.bLeftTrigger, g.bRightTrigger, axes) == (0, 0, 0, [0; 4])
        };
        std::thread::sleep(Duration::from_millis(400));
        check("пустой адаптер отпускает всё", soon(|| xinput(slot).is_some_and(idle)).is_some());
        std::thread::sleep(Duration::from_millis(300));
        check("и ничего не нажимает потом", xinput(slot).is_some_and(idle));

        // Адаптер всё ещё пуст, а по кабелю подключили другой геймпад: нужен он.
        let wired = Kind { pid: 0x05C4, ..kind };
        let second = plug(wired)?;
        lock(&second).report = wired.report(Some(Btn::Cross), rest, [0; 2]);
        let seen = wait("второй геймпад", || xinput(slot).filter(|g| g.wButtons == XINPUT_GAMEPAD_A));
        check("пустой адаптер не мешает другому геймпаду", seen.is_ok());
        unplug(&second);
        let back = || engine.status().pad.filter(|p| p.details.contains("054c:0ba0"));
        check("без него снова адаптер", wait("адаптер", back).is_ok());
        let told: Vec<bool> = notices.try_iter().map(|n| n.event == Event::On).collect();
        check("уведомления: выключен, подключён другой, отключён", told == [false, true, false]);
    }

    // Где в отчёте моторы (малый, большой) и цвет.
    let (motors, light) = if kind.dualsense() { (3, 45) } else { (4, 6) };
    let last = || lock(&shared).got.last().cloned().unwrap().1;
    // Steam видит подделку и присылает свой цвет, программа должна вернуть наш.
    let ours = |r: &Vec<u8>| r.get(light..light + 3) == Some(&color[..]);
    let foreign = lock(&shared).got.iter().filter(|(_, r)| !ours(r)).count() - kind.dualsense() as usize;
    let back = wait("наш цвет", || Some(last()).filter(ours));
    check(&format!("цвет наш, чужих команд было {foreign}"), back.is_ok());
    let r = back.unwrap_or_default();
    check("длина отчёта", r.len() == kind.out);
    if kind.dualsense() {
        let first = lock(&shared).got[0].1.clone();
        check("заставка погашена первой", (first[0], first[39], first[42]) == (2, 2, 2));
        let flags = if kind.firmware == 0x0110 { (3, 0) } else { (2, 4) };
        check("способ вибрации по прошивке", (r[1], r[39]) == flags);
    }
    for (l, rr) in [(0xFFFF, 0), (0, 0xFFFF), (0x8000, 0x4000), (0, 0)] {
        unsafe { XInputSetState(slot, &XINPUT_VIBRATION { wLeftMotorSpeed: l, wRightMotorSpeed: rr }) };
        let want = [(rr >> 8) as u8, (l >> 8) as u8];
        let ms = soon(|| last()[motors..motors + 2] == want);
        check(&format!("вибрация {}/{}, {ms:?} мс", want[1], want[0]), ms.is_some());
        std::thread::sleep(Duration::from_millis(100));
    }
    while notices.try_recv().is_ok() {}
    lock(&shared).dead = true;
    let t = Instant::now();
    // О выключенном геймпаде пустого адаптера уже сообщили.
    if kind.pid != DONGLE {
        let told = heard(false);
        let ms = t.elapsed().as_millis();
        check(&format!("уведомление об отключении, {ms} мс"), told && ms < 1500);
    }
    let left = wait("закрытие молчащего", || engine.status().link.is_none().then_some(()));
    check("молчащий геймпад закрыт", left.is_ok());
    let mut r = kind.report(Some(Btn::Cross), rest, [0; 2]);
    std::mem::swap(&mut lock(&shared).report, &mut r);
    lock(&shared).dead = false;
    let back = wait("возвращение", || xinput(slot).filter(|g| g.wButtons == XINPUT_GAMEPAD_A));
    check("ожил и снова нажимает", back.is_ok());
    check("уведомление о возвращении", heard(true));
    lock(&shared).report = kind.report(None, rest, [0; 2]);
    if std::env::args().nth(2).as_deref() == Some("hide") {
        hiding(&mut engine, &mut check)?;
    }
    // Игра должна быстро узнать, что геймпада нет. Сама Windows замечает это с задержкой до 2 секунд.
    unplug(&shared);
    let t = Instant::now();
    let gone = wait("отключение Xbox 360", || xinput(slot).is_none().then_some(()));
    let ms = t.elapsed().as_millis();
    check(&format!("Xbox 360 убран после отключения, {ms} мс"), gone.is_ok() && (1500..6000).contains(&ms));
    engine.stop();
    if bad > 0 {
        for (t, r) in &lock(&shared).got {
            println!("{:>5} мс {:02x?}", t.duration_since(start).as_millis(), r);
        }
    }
    anyhow::ensure!(bad == 0, "ошибок: {bad}");
    println!("всё сошлось");
    Ok(())
}
