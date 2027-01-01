//! Рабочие потоки: геймпад → Xbox 360 и вибрация обратно.

use crate::battery::Battery;
use crate::config::Config;
use crate::ds4::{Btn, Link, Output, PadState};
use crate::lang::trf;
use crate::light::{clock, Now};
use crate::log::log;
use crate::model::PadInfo;
use crate::run::{boost_thread, lock, Signal};
use crate::touch::{self, Mouse};
use crate::usbip::VirtualPad;
use crate::{hid, hidhide};
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Сколько держать виртуальный геймпад после обрыва, чтобы игра не заметила короткий разрыв.
const KEEP_VIRTUAL: Duration = Duration::from_secs(15);
/// Если игра столько не присылала команд, вибрация считается зависшей.
const RUMBLE_TIMEOUT: Duration = Duration::from_secs(10);
/// Нет отчётов дольше этого — отпускаем все кнопки.
const STALE: Duration = Duration::from_millis(500);
/// Столько без единого отчёта и с неудачной записью — геймпада уже нет, хотя Windows о нём не сообщила.
/// Пока он открыт, она не уберёт его и не подключит следующий.
const DEAD: Duration = Duration::from_secs(3);
/// Как часто пустой адаптер Sony проверяет, не подключён ли геймпад иначе.
const DONGLE_LOOK: Duration = Duration::from_secs(2);
/// Как часто повторять запуск HidHideCLI и подключение USBip после неудачи.
const RETRY: Duration = Duration::from_secs(10);
const HIDE_RETRY: Duration = Duration::from_secs(30);
/// Смена цвета не чаще 25 раз в секунду: Bluetooth нужен кнопкам.
const LIGHT_STEP: Duration = Duration::from_millis(40);
/// Вибрация уходит почти сразу, но не чаще этого.
const MOTOR_STEP: Duration = Duration::from_millis(8);
/// Работающие моторы напоминаем: DS4 сам гасит долгую вибрацию.
const MOTOR_REPEAT: Duration = Duration::from_secs(1);
/// Цвет тоже напоминаем: Steam и игры перекрашивают геймпад, если видят его.
const LIGHT_REPEAT: Duration = Duration::from_secs(3);
/// Как часто проверять остальное (заряд, зависшая вибрация), если сигналов нет.
const IDLE: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motor {
    Left,
    Right,
}

#[derive(Clone, Debug, Default)]
pub struct Status {
    pub link: Option<Link>,
    pub pad: Option<Arc<PadInfo>>,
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
        let still = |s: &PadState| PadState { lx: 0, ly: 0, rx: 0, ry: 0, l2: 0, r2: 0, ..*s };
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
    /// Пора пересчитать вибрацию и свет.
    wake: Arc<Signal>,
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
        self.shared.wake.set();
    }

    pub fn test_motor(&self, m: Motor) {
        *lock(&self.shared.test) = Some((m, Instant::now() + Duration::from_millis(900)));
        self.shared.wake.set();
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

/// Сколько выждать после прошлой отправки `old`, прежде чем слать `new`.
fn pause_before(old: Output, new: Output) -> Duration {
    if (old.big, old.small) != (new.big, new.small) {
        MOTOR_STEP
    } else if old.rgb != new.rgb {
        LIGHT_STEP
    } else if (new.big | new.small) != 0 {
        MOTOR_REPEAT
    } else {
        LIGHT_REPEAT
    }
}

impl Shared {
    fn stopping(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    fn work(self: Arc<Self>) {
        let mut lost: Option<Instant> = None;
        let mut allowed: Option<Instant> = None;
        let mut last_pad = String::new();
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
                        Ok(()) => hid::find().map_err(|e| trf("Геймпад занят другой программой: {}", &[&e])),
                        Err(e) => Err(trf("HidHide не пускает к геймпаду: {}", &[&format!("{e:#}")])),
                    }
                }
                r => r.map_err(|e| trf("Не удалось открыть геймпад: {}", &[&e])),
            };
            match found {
                Ok(Some(pad)) => {
                    lost = None;
                    if pad.path != last_pad {
                        // Заряд прежнего геймпада к этому не относится.
                        *lock(&self.battery) = Battery::default();
                        last_pad.clone_from(&pad.path);
                    }
                    lock(&self.status).error = None;
                    log(&format!("геймпад подключён: {}", pad.info.details));
                    lock(&self.status).pad = Some(Arc::new(pad.info.clone()));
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
            let r = VirtualPad::plug(self.wake.clone());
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

    /// Прячет от игр геймпады, которых не было в прошлый раз: например, к Bluetooth добавился кабель.
    /// При неудаче (HidHide занят своим окном) пробует снова через `HIDE_RETRY`.
    fn hide_new(&self, known: &mut Vec<String>, failed: &mut Option<Instant>) {
        if !lock(&self.cfg).hide_pad {
            known.clear();
            *failed = None;
            return;
        }
        let now = hid::connected();
        if now == *known || failed.is_some_and(|t| t.elapsed() < HIDE_RETRY) {
            return;
        }
        match hidhide::hide(&now) {
            // Пока прятали, скрытие выключили: возвращаем как просили.
            Ok(()) if !lock(&self.cfg).hide_pad => {
                if let Err(e) = hidhide::show() {
                    log(&format!("геймпад остался скрыт: {e:#}"));
                }
            }
            Ok(()) => {
                log(&format!("скрыто от игр геймпадов: {}", now.len()));
                *known = now;
                *failed = None;
            }
            Err(e) => {
                if failed.is_none() {
                    log(&format!("геймпад не скрыт: {e:#}"));
                }
                *failed = Some(Instant::now());
            }
        }
    }

    fn session(self: &Arc<Self>, pad: Arc<hid::Pad>) {
        boost_thread();
        pad.enable_full_reports();
        let done = Arc::new(AtomicBool::new(false));
        let refused = Arc::new(AtomicBool::new(false));
        // Пока отправитель жив, геймпад подключён; его удаление сразу будит поток.
        let (alive, gone) = mpsc::channel::<()>();
        let threads = [
            {
                let (me, pad, done, refused) = (self.clone(), pad.clone(), done.clone(), refused.clone());
                std::thread::spawn(move || me.output_loop(&pad, &done, &refused))
            },
            {
                // Отдельный поток: подключение через USBip не должно задерживать чтение.
                let me = self.clone();
                std::thread::spawn(move || {
                    let (mut hidden, mut failed) = (Vec::new(), None);
                    loop {
                        let pause = if me.ensure_virtual() { Duration::from_secs(2) } else { RETRY };
                        me.hide_new(&mut hidden, &mut failed);
                        if gone.recv_timeout(pause) != Err(mpsc::RecvTimeoutError::Timeout) {
                            break;
                        }
                    }
                })
            },
        ];
        let mut buf = vec![0u8; pad.input_len.max(78)];
        let mut fresh = Instant::now();
        let mut heard = Instant::now();
        let mut asked = Instant::now();
        let mut looked = Instant::now();
        let mut mouse = Mouse::default();
        let start = Instant::now();
        while !self.stopping() {
            match pad.read(&mut buf, Duration::from_millis(100)) {
                Ok(n) => {
                    if n > 0 {
                        heard = Instant::now();
                    } else if heard.elapsed() > DEAD && refused.load(Ordering::Relaxed) {
                        log("геймпад не отвечает, ищу заново");
                        break;
                    }
                    // Геймпад остался в кратком режиме без заряда: просим полный ещё раз.
                    if n > 0
                        && pad.link == Link::Bluetooth
                        && buf[0] == 0x01
                        && asked.elapsed() > Duration::from_secs(1)
                    {
                        asked = Instant::now();
                        pad.enable_full_reports();
                    }
                    if let Some(s) = pad.proto.parse(&buf[..n]) {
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
                    } else if fresh.elapsed() > STALE {
                        // Отчётов нет или в них пусто (адаптер без геймпада): отпускаем всё.
                        touch::send(&mouse.stop());
                        self.apply(PadState::default(), pad.link);
                        if pad.proto.dongle && looked.elapsed() > DONGLE_LOOK {
                            looked = Instant::now();
                            if hid::besides_dongle() {
                                log("адаптер пуст, перехожу на другой геймпад");
                                break;
                            }
                        }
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
        self.wake.set();
        drop(alive);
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

    /// Что сейчас отправить геймпаду и через сколько это может измениться без сигнала.
    fn wanted_output(&self) -> (Output, Duration) {
        let r = lock(&self.virt).as_ref().map(VirtualPad::rumble).unwrap_or_default();
        let live = r.at.is_some_and(|t| t.elapsed() < RUMBLE_TIMEOUT);
        let (mut big, mut small) = if live { (r.big, r.small) } else { (0, 0) };
        let mut next = IDLE;
        let test = *lock(&self.test);
        if let Some((motor, left)) = test.and_then(|(m, t)| Some((m, t.checked_duration_since(Instant::now())?))) {
            (big, small) = if motor == Motor::Left { (255, 0) } else { (0, 255) };
            next = next.min(left);
        }
        let pad = lock(&self.status).state;
        let c = lock(&self.cfg);
        let (big, small) = (c.motor(big), c.motor(small));
        let now = Now { battery: pad.battery, charging: pad.charging, power: big.max(small), time: clock() };
        if c.light_moves(pad.battery, pad.charging) {
            next = next.min(LIGHT_STEP);
        }
        (Output { big, small, rgb: c.led(now) }, next)
    }

    fn output_loop(&self, pad: &hid::Pad, done: &AtomicBool, refused: &AtomicBool) {
        if let Some(r) = pad.proto.greeting() {
            let _ = pad.write(&r);
        }
        let mut sent: Option<(Output, Instant)> = None;
        while !done.load(Ordering::Relaxed) {
            let (o, mut next) = self.wanted_output();
            let wait = sent.map_or(Duration::ZERO, |(p, t)| pause_before(p, o).saturating_sub(t.elapsed()));
            if !wait.is_zero() {
                next = next.min(wait);
            } else if pad.write(&pad.proto.output(o)).is_ok() {
                sent = Some((o, Instant::now()));
                refused.store(false, Ordering::Relaxed);
                lock(&self.status).motors = (o.big, o.small);
            } else {
                refused.store(true, Ordering::Relaxed);
                std::thread::sleep(Duration::from_millis(200));
            }
            self.wake.wait(next.max(Duration::from_millis(1)));
        }
        let rgb = lock(&self.cfg).led(Now::default());
        let _ = pad.write(&pad.proto.output(Output { rgb, ..Default::default() }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_is_sent_only_when_needed() {
        let still = Output { rgb: [1, 2, 3], ..Default::default() };
        let buzz = Output { big: 9, ..still };
        assert_eq!(pause_before(still, still), LIGHT_REPEAT);
        assert_eq!(pause_before(still, Output { rgb: [9, 9, 9], ..still }), LIGHT_STEP);
        assert_eq!(pause_before(buzz, buzz), MOTOR_REPEAT);
        // Остановка мотора важнее цвета.
        assert_eq!(pause_before(buzz, Output { rgb: [9, 9, 9], ..still }), MOTOR_STEP);
    }

    #[test]
    fn next_look_depends_on_what_is_going_on() {
        let s = Shared::default();
        assert_eq!(s.wanted_output().1, IDLE);
        lock(&s.cfg).effect = crate::light::Effect::Rainbow;
        assert_eq!(s.wanted_output().1, LIGHT_STEP);
        *lock(&s.test) = Some((Motor::Right, Instant::now() + Duration::from_millis(20)));
        let (o, next) = s.wanted_output();
        assert!((o.big, o.small) == (0, 255) && next <= Duration::from_millis(20));
        *lock(&s.test) = Some((Motor::Right, Instant::now() - Duration::from_millis(20)));
        assert_eq!(s.wanted_output().0.small, 0);
    }
}
