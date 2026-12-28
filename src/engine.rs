//! Рабочие потоки: геймпад → Xbox 360 и вибрация обратно.

use crate::battery::Battery;
use crate::config::Config;
use crate::ds4::{build_output, parse_input, Btn, Link, Output, PadState};
use crate::light::{clock, Now};
use crate::log::log;
use crate::run::{boost_thread, lock};
use crate::touch::{self, Mouse};
use crate::usbip::VirtualPad;
use crate::{hid, hidhide};
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Сколько держать виртуальный геймпад после обрыва, чтобы игра не заметила короткий разрыв.
const KEEP_VIRTUAL: Duration = Duration::from_secs(15);
/// Если игра столько не присылала команд, вибрация считается зависшей.
const RUMBLE_TIMEOUT: Duration = Duration::from_secs(10);
/// Нет отчётов дольше этого — отпускаем все кнопки.
const STALE: Duration = Duration::from_millis(500);
/// Как часто повторять запуск HidHideCLI и подключение USBip после неудачи.
const RETRY: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motor {
    Left,
    Right,
}

#[derive(Clone, Debug, Default)]
pub struct Status {
    pub link: Option<Link>,
    pub xbox: bool,
    pub state: PadState,
    pub motors: (u8, u8),
    pub error: Option<String>,
}

impl Status {
    /// Заметна ли разница глазу: дрожание стиков в покое не считается.
    pub fn differs(&self, old: &Self) -> bool {
        let (a, b) = (&self.state, &old.state);
        let axes = |s: &PadState| [s.lx, s.ly, s.rx, s.ry, s.l2, s.r2];
        let still = |s: &PadState| PadState { lx: 0, ly: 0, rx: 0, ry: 0, l2: 0, r2: 0, ..s.clone() };
        axes(a).iter().zip(axes(b)).any(|(x, y)| x.abs_diff(y) > 2)
            || still(a) != still(b)
            || (self.link, self.xbox, self.motors) != (old.link, old.xbox, old.motors)
            || self.error != old.error
    }
}

#[derive(Default)]
struct Shared {
    cfg: Mutex<Config>,
    status: Mutex<Status>,
    test: Mutex<Option<(Motor, Instant)>>,
    virt: Mutex<Option<VirtualPad>>,
    battery: Mutex<Battery>,
    stop: AtomicBool,
}

pub struct Engine {
    shared: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
}

impl Engine {
    pub fn start(cfg: Config) -> Self {
        let shared = Arc::new(Shared { cfg: Mutex::new(cfg), ..Default::default() });
        let s = shared.clone();
        Self { shared, worker: Some(std::thread::spawn(move || s.work())) }
    }

    /// Неподвижное состояние для снимков окна, без геймпада.
    #[cfg(feature = "demo")]
    pub fn demo(cfg: Config, status: Status) -> Self {
        let shared = Shared { cfg: Mutex::new(cfg), status: Mutex::new(status), ..Default::default() };
        Self { shared: Arc::new(shared), worker: None }
    }

    pub fn status(&self) -> Status {
        lock(&self.shared.status).clone()
    }

    pub fn config(&self) -> Config {
        lock(&self.shared.cfg).clone()
    }

    pub fn set_config(&self, c: &Config) {
        *lock(&self.shared.cfg) = c.clone();
    }

    pub fn test_motor(&self, m: Motor) {
        *lock(&self.shared.test) = Some((m, Instant::now() + Duration::from_millis(900)));
    }

    /// Останавливает моторы и отключает виртуальный геймпад.
    pub fn stop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Shared {
    fn stopping(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    fn work(self: Arc<Self>) {
        let mut lost: Option<Instant> = None;
        let mut allowed: Option<Instant> = None;
        while !self.stopping() {
            let found = match hid::find() {
                Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {
                    // Каждая попытка запускает HidHideCLI, поэтому не чаще раза в RETRY.
                    if allowed.is_some_and(|t| t.elapsed() < RETRY) {
                        std::thread::sleep(Duration::from_millis(300));
                        continue;
                    }
                    allowed = Some(Instant::now());
                    match hidhide::allow_self() {
                        Ok(()) => hid::find().map_err(|e| format!("Геймпад занят другой программой: {e}")),
                        Err(e) => Err(format!("HidHide не пускает к геймпаду: {e:#}")),
                    }
                }
                r => r.map_err(|e| format!("Не удалось открыть геймпад: {e}")),
            };
            match found {
                Ok(Some(pad)) => {
                    lost = None;
                    lock(&self.status).error = None;
                    log(&format!("геймпад подключён: {:?}", pad.link));
                    self.session(Arc::new(pad));
                    let mut st = lock(&self.status);
                    *st = Status { xbox: st.xbox, ..Default::default() };
                    continue;
                }
                Ok(None) => lock(&self.status).error = None,
                Err(e) => {
                    if lock(&self.status).error.as_ref() != Some(&e) {
                        log(&e);
                    }
                    lock(&self.status).error = Some(e);
                }
            }
            let away = lost.get_or_insert_with(Instant::now).elapsed();
            if away > KEEP_VIRTUAL {
                *lock(&self.virt) = None;
                lock(&self.status).xbox = false;
            }
            // Геймпада давно нет: ищем реже, чтобы не тратить процессор.
            std::thread::sleep(Duration::from_millis(if away > KEEP_VIRTUAL { 1000 } else { 300 }));
        }
        *lock(&self.virt) = None;
    }

    /// Создаёт виртуальный геймпад, если его нет или драйвер отключился. `false` — не вышло.
    fn ensure_virtual(&self) -> bool {
        if !lock(&self.virt).as_ref().is_some_and(VirtualPad::connected) {
            *lock(&self.virt) = None;
            lock(&self.status).xbox = false;
            let r = VirtualPad::plug();
            let error = r.as_ref().err().map(|e| format!("{e:#}"));
            let mut st = lock(&self.status);
            if error.is_none() || st.error != error {
                log(&format!("виртуальный Xbox 360: {}", error.as_deref().unwrap_or("подключён")));
            }
            st.error = error;
            drop(st);
            *lock(&self.virt) = r.ok();
        }
        let ok = lock(&self.virt).is_some();
        lock(&self.status).xbox = ok;
        ok
    }

    fn session(self: &Arc<Self>, pad: Arc<hid::Pad>) {
        boost_thread();
        pad.enable_full_reports();
        let done = Arc::new(AtomicBool::new(false));
        let threads = [
            {
                let (me, pad, done) = (self.clone(), pad.clone(), done.clone());
                std::thread::spawn(move || me.output_loop(&pad, &done))
            },
            {
                // Отдельный поток: подключение через USBip не должно задерживать чтение.
                let (me, done) = (self.clone(), done.clone());
                std::thread::spawn(move || {
                    while !done.load(Ordering::Relaxed) {
                        let pause = if me.ensure_virtual() { Duration::from_secs(2) } else { RETRY };
                        let until = Instant::now() + pause;
                        while !done.load(Ordering::Relaxed) && Instant::now() < until {
                            std::thread::sleep(Duration::from_millis(100));
                        }
                    }
                })
            },
        ];
        let mut buf = vec![0u8; pad.input_len.max(78)];
        let mut fresh = Instant::now();
        let mut asked = Instant::now();
        let mut mouse = Mouse::default();
        let start = Instant::now();
        while !self.stopping() {
            match pad.read(&mut buf, Duration::from_millis(100)) {
                Ok(0) => {
                    if fresh.elapsed() > STALE {
                        touch::send(&mouse.stop());
                        self.apply(PadState::default(), pad.link);
                    }
                }
                Ok(n) => {
                    // Геймпад остался в кратком режиме без заряда: просим полный ещё раз.
                    if pad.link == Link::Bluetooth && buf[0] == 0x01 && asked.elapsed() > Duration::from_secs(1) {
                        asked = Instant::now();
                        pad.enable_full_reports();
                    }
                    if let Some(s) = parse_input(pad.link, &buf[..n]) {
                        if fresh.elapsed() > STALE {
                            log(&format!("пауза связи {} мс", fresh.elapsed().as_millis()));
                        }
                        let dt = fresh.elapsed().as_secs_f32() * 1000.0;
                        fresh = Instant::now();
                        let rules = lock(&self.cfg).touch_rules();
                        let pressed = s.value(Btn::Touch) > 0;
                        touch::send(&match rules {
                            Some(r) => mouse.step(s.touch, pressed, r, start.elapsed().as_millis() as u32, dt),
                            None => mouse.stop(),
                        });
                        self.apply(s, pad.link);
                    }
                }
                Err(e) => {
                    log(&format!("связь с геймпадом потеряна: {e}"));
                    break;
                }
            }
        }
        touch::send(&mouse.stop());
        self.apply(PadState::default(), pad.link);
        done.store(true, Ordering::Relaxed);
        for t in threads {
            let _ = t.join();
        }
    }

    fn apply(&self, mut s: PadState, link: Link) {
        s.battery = s.battery.map(|b| lock(&self.battery).steady(b, s.charging, Instant::now()));
        let x = lock(&self.cfg).translate(&s);
        if let Some(v) = lock(&self.virt).as_ref() {
            v.update(&x);
        }
        let mut st = lock(&self.status);
        st.link = Some(link);
        // Короткий отчёт и пауза связи не содержат заряда: оставляем прежний.
        let (battery, charging) = (st.state.battery, st.state.charging);
        st.state = s;
        if s.battery.is_none() {
            (st.state.battery, st.state.charging) = (battery, charging);
        }
    }

    fn wanted_output(&self) -> Output {
        let r = lock(&self.virt).as_ref().map(VirtualPad::rumble).unwrap_or_default();
        let live = r.at.is_some_and(|t| t.elapsed() < RUMBLE_TIMEOUT);
        let (mut big, mut small) = if live { (r.big, r.small) } else { (0, 0) };
        match *lock(&self.test) {
            Some((Motor::Left, t)) if Instant::now() < t => (big, small) = (255, 0),
            Some((Motor::Right, t)) if Instant::now() < t => (big, small) = (0, 255),
            _ => {}
        }
        let pad = lock(&self.status).state;
        let c = lock(&self.cfg);
        let (big, small) = (c.motor(big), c.motor(small));
        let now = Now { battery: pad.battery, charging: pad.charging, power: big.max(small), time: clock() };
        Output { big, small, rgb: c.led(now) }
    }

    fn output_loop(&self, pad: &hid::Pad, done: &AtomicBool) {
        let mut sent: Option<(Output, Instant)> = None;
        while !done.load(Ordering::Relaxed) {
            let o = self.wanted_output();
            // Работающие моторы напоминаем раз в секунду: DS4 сам гасит долгую вибрацию.
            // Вибрация уходит сразу, а смена цвета не чаще 25 раз в секунду: Bluetooth нужен кнопкам.
            let due = sent.is_none_or(|(p, t)| {
                let age = t.elapsed().as_millis();
                let motors = (p.big, p.small) != (o.big, o.small);
                motors || (p.rgb != o.rgb && age >= 40) || ((o.big | o.small) != 0 && age > 1000)
            });
            if due {
                if pad.write(&build_output(pad.link, o)).is_ok() {
                    sent = Some((o, Instant::now()));
                    lock(&self.status).motors = (o.big, o.small);
                } else {
                    std::thread::sleep(Duration::from_millis(200));
                }
            }
            std::thread::sleep(Duration::from_millis(8));
        }
        let rgb = lock(&self.cfg).led(Now::default());
        let _ = pad.write(&build_output(pad.link, Output { rgb, ..Default::default() }));
    }
}
