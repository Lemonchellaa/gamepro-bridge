//! Рабочие потоки: геймпад → Xbox 360 и вибрация обратно.

use crate::config::Config;
use crate::ds4::{build_output, parse_input, Link, Output, PadState};
use crate::log::log;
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

#[derive(Default)]
struct Shared {
    cfg: Mutex<Config>,
    status: Mutex<Status>,
    test: Mutex<Option<(Motor, Instant)>>,
    virt: Mutex<Option<VirtualPad>>,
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

    pub fn status(&self) -> Status {
        self.shared.status.lock().unwrap().clone()
    }

    pub fn config(&self) -> Config {
        self.shared.cfg.lock().unwrap().clone()
    }

    pub fn set_config(&self, c: &Config) {
        *self.shared.cfg.lock().unwrap() = c.clone();
    }

    pub fn test_motor(&self, m: Motor) {
        *self.shared.test.lock().unwrap() = Some((m, Instant::now() + Duration::from_millis(900)));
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
        while !self.stopping() {
            let found = match hid::find() {
                Err(e) if e.kind() == io::ErrorKind::PermissionDenied => match hidhide::allow_self() {
                    Ok(()) => hid::find().map_err(|e| format!("Геймпад занят другой программой: {e}")),
                    Err(e) => Err(format!("HidHide не пускает к геймпаду: {e:#}")),
                },
                r => r.map_err(|e| format!("Не удалось открыть геймпад: {e}")),
            };
            match found {
                Ok(Some(pad)) => {
                    lost = None;
                    self.status.lock().unwrap().error = None;
                    log(&format!("геймпад подключён: {:?}", pad.link));
                    self.session(Arc::new(pad));
                    let mut st = self.status.lock().unwrap();
                    *st = Status { xbox: st.xbox, ..Default::default() };
                    continue;
                }
                Ok(None) => self.status.lock().unwrap().error = None,
                Err(e) => self.status.lock().unwrap().error = Some(e),
            }
            if lost.get_or_insert_with(Instant::now).elapsed() > KEEP_VIRTUAL {
                *self.virt.lock().unwrap() = None;
                self.status.lock().unwrap().xbox = false;
            }
            std::thread::sleep(Duration::from_millis(300));
        }
        *self.virt.lock().unwrap() = None;
    }

    /// Создаёт виртуальный геймпад, если его нет или драйвер отключился.
    fn ensure_virtual(&self) {
        let alive = self.virt.lock().unwrap().as_ref().is_some_and(VirtualPad::connected);
        if !alive {
            *self.virt.lock().unwrap() = None;
            let r = VirtualPad::plug();
            log(&format!(
                "виртуальный Xbox 360: {}",
                r.as_ref().map_or_else(|e| format!("{e:#}"), |_| "подключён".into())
            ));
            let mut st = self.status.lock().unwrap();
            st.error = r.as_ref().err().map(|e| format!("{e:#}"));
            drop(st);
            *self.virt.lock().unwrap() = r.ok();
        }
        self.status.lock().unwrap().xbox = self.virt.lock().unwrap().is_some();
    }

    fn session(self: &Arc<Self>, pad: Arc<hid::Pad>) {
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
                        me.ensure_virtual();
                        for _ in 0..20 {
                            if !done.load(Ordering::Relaxed) {
                                std::thread::sleep(Duration::from_millis(100));
                            }
                        }
                    }
                })
            },
        ];
        let mut buf = vec![0u8; pad.input_len.max(78)];
        let mut fresh = Instant::now();
        while !self.stopping() {
            match pad.read(&mut buf, Duration::from_millis(100)) {
                Ok(0) => {
                    if fresh.elapsed() > STALE {
                        self.apply(PadState::default(), pad.link);
                    }
                }
                Ok(n) => {
                    if let Some(s) = parse_input(pad.link, &buf[..n]) {
                        if fresh.elapsed() > STALE {
                            log(&format!("пауза связи {} мс", fresh.elapsed().as_millis()));
                        }
                        fresh = Instant::now();
                        self.apply(s, pad.link);
                    }
                }
                Err(e) => {
                    log(&format!("связь с геймпадом потеряна: {e}"));
                    break;
                }
            }
        }
        self.apply(PadState::default(), pad.link);
        done.store(true, Ordering::Relaxed);
        for t in threads {
            let _ = t.join();
        }
    }

    fn apply(&self, s: PadState, link: Link) {
        let x = self.cfg.lock().unwrap().translate(&s);
        if let Some(v) = self.virt.lock().unwrap().as_ref() {
            v.update(&x);
        }
        let mut st = self.status.lock().unwrap();
        st.link = Some(link);
        // Короткий отчёт и пауза связи не содержат заряда: оставляем прежний.
        let (battery, charging) = (st.state.battery, st.state.charging);
        st.state = s;
        if s.battery.is_none() {
            (st.state.battery, st.state.charging) = (battery, charging);
        }
    }

    fn wanted_output(&self, t: f32) -> Output {
        let r = self.virt.lock().unwrap().as_ref().map(VirtualPad::rumble).unwrap_or_default();
        let live = r.at.is_some_and(|t| t.elapsed() < RUMBLE_TIMEOUT);
        let (mut big, mut small) = if live { (r.big, r.small) } else { (0, 0) };
        match *self.test.lock().unwrap() {
            Some((Motor::Left, t)) if Instant::now() < t => (big, small) = (255, 0),
            Some((Motor::Right, t)) if Instant::now() < t => (big, small) = (0, 255),
            _ => {}
        }
        let pad = self.status.lock().unwrap().state;
        let c = self.cfg.lock().unwrap();
        let glow = c.pulse(pad.battery, pad.charging, t);
        let rgb = c.led().map(|v| (v as f32 * glow).round() as u8);
        Output { big: c.motor(big), small: c.motor(small), rgb }
    }

    fn output_loop(&self, pad: &hid::Pad, done: &AtomicBool) {
        let mut sent: Option<(Output, Instant)> = None;
        let start = Instant::now();
        while !done.load(Ordering::Relaxed) {
            let o = self.wanted_output(start.elapsed().as_secs_f32());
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
                    self.status.lock().unwrap().motors = (o.big, o.small);
                } else {
                    std::thread::sleep(Duration::from_millis(200));
                }
            }
            std::thread::sleep(Duration::from_millis(8));
        }
        let rgb = self.cfg.lock().unwrap().led();
        let _ = pad.write(&build_output(pad.link, Output { rgb, ..Default::default() }));
    }
}
