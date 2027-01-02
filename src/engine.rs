//! Рабочие потоки: геймпад → Xbox 360 и вибрация обратно.

use crate::battery::{self, Alarm, Battery};
use crate::config::Config;
use crate::ds4::{Btn, Link, Output, PadState};
use crate::gyro::Gyro;
use crate::history::{self, Entry, History};
use crate::idle::Idle;
use crate::lang::trf;
use crate::light::{clock, Now};
use crate::log::log;
use crate::model::{Model, PadInfo};
use crate::run::{boost_thread, lock, Signal};
use crate::touch::{self, Mouse};
use crate::usbip::VirtualPad;
use crate::{games, hid, hidhide};
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Сколько держать виртуальный геймпад после последнего отчёта, чтобы игра не заметила короткий разрыв.
/// Дольше нельзя: Steam и игра сообщат об отключении только после этого.
const KEEP_VIRTUAL: Duration = Duration::from_secs(2);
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
/// Геймпад молчит столько: проверяем записью, на связи ли он, и повторяем проверку с этим же шагом.
const PROBE: Duration = Duration::from_millis(250);
/// Столько тишины — сообщаем об отключении, не дожидаясь Windows: она замечает обрыв Bluetooth секунд через пять.
/// Геймпад на связи шлёт отчёты сотнями в секунду, даже когда его не трогают.
const SILENT: Duration = Duration::from_millis(500);
/// Сколько ждать полный отчёт с зарядом, прежде чем сообщить о подключении без него.
const FULL: Duration = Duration::from_millis(1200);
/// Вибрация уходит почти сразу, но не чаще этого.
const MOTOR_STEP: Duration = Duration::from_millis(8);
/// Работающие моторы напоминаем: DS4 сам гасит долгую вибрацию.
const MOTOR_REPEAT: Duration = Duration::from_secs(1);
/// Цвет тоже напоминаем: Steam и игры перекрашивают геймпад, если видят его.
const LIGHT_REPEAT: Duration = Duration::from_secs(3);
/// Как часто проверять остальное (заряд, зависшая вибрация), если сигналов нет.
const IDLE: Duration = Duration::from_millis(250);
/// Как часто смотреть, не запущена ли игра со своими настройками.
const GAMES_EVERY: Duration = Duration::from_millis(1500);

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
    /// Путь игры, чей профиль сейчас действует.
    pub game: Option<String>,
}

impl Status {
    /// Заметна ли разница глазу: дрожание стиков в покое не считается.
    pub fn differs(&self, old: &Self) -> bool {
        let (a, b) = (&self.state, &old.state);
        let axes = |s: &PadState| [s.lx, s.ly, s.rx, s.ry, s.l2, s.r2];
        let still = |s: &PadState| PadState { lx: 0, ly: 0, rx: 0, ry: 0, l2: 0, r2: 0, gyro: None, ..*s };
        axes(a).iter().zip(axes(b)).any(|(x, y)| x.abs_diff(y) > 2)
            || still(a) != still(b)
            || (self.link, self.xbox, self.motors) != (old.link, old.xbox, old.motors)
            || (&self.error, &self.game) != (&old.error, &old.game)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    On,
    Off,
    /// Выключен программой: лежал без дела.
    Slept,
    /// Скоро разрядится.
    Low,
}

/// О чём сказать человеку.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Notice {
    pub event: Event,
    pub model: Model,
    pub link: Link,
    /// Последний известный заряд.
    pub battery: Option<u8>,
    pub charging: bool,
}

#[derive(Default)]
struct Shared {
    /// Все настройки вместе с профилями, как в файле.
    all: Mutex<Config>,
    /// Те, что действуют сейчас: общие или запущенной игры.
    cfg: Mutex<Config>,
    /// Путь запущенной игры с профилем.
    game: Mutex<Option<String>>,
    status: Mutex<Status>,
    test: Mutex<Option<(Motor, Instant)>>,
    virt: Mutex<Option<VirtualPad>>,
    battery: Mutex<Battery>,
    notices: Mutex<Option<mpsc::Sender<Notice>>>,
    history: Mutex<History>,
    /// Отчётов давно нет: поток записи проверяет связь.
    silent: AtomicBool,
    /// Отчёты идут. Пока их нет, виртуальный геймпад не создаём.
    live: AtomicBool,
    /// Когда пришёл последний отчёт от любого геймпада.
    heard: Mutex<Option<Instant>>,
    /// Пора пересчитать вибрацию и свет.
    wake: Arc<Signal>,
    stop: AtomicBool,
}

pub struct Engine {
    shared: Arc<Shared>,
    workers: Vec<JoinHandle<()>>,
    notices: Option<mpsc::Receiver<Notice>>,
}

impl Engine {
    pub fn start(cfg: Config) -> Self {
        let (tx, rx) = mpsc::channel();
        let shared = Shared {
            cfg: Mutex::new(cfg.clone()),
            all: Mutex::new(cfg),
            notices: Mutex::new(Some(tx)),
            history: Mutex::new(
                crate::run::my_exe().map(|exe| History::open(&exe.with_file_name("history.json"))).unwrap_or_default(),
            ),
            ..Default::default()
        };
        let shared = Arc::new(shared);
        let (pad, games) = (shared.clone(), shared.clone());
        let workers = vec![std::thread::spawn(move || pad.work()), std::thread::spawn(move || games.watch_games())];
        Self { shared, workers, notices: Some(rx) }
    }

    /// Неподвижное состояние для снимков окна, без геймпада.
    #[cfg(feature = "demo")]
    pub fn demo(cfg: Config, status: Status, history: Vec<Entry>) -> Self {
        let shared = Shared {
            history: Mutex::new(History::of(history)),
            cfg: Mutex::new(cfg.during(status.game.as_deref())),
            all: Mutex::new(cfg),
            game: Mutex::new(status.game.clone()),
            status: Mutex::new(status),
            ..Default::default()
        };
        Self { shared: Arc::new(shared), workers: Vec::new(), notices: None }
    }

    /// События о подключении; отдаются один раз.
    pub fn take_notices(&mut self) -> Option<mpsc::Receiver<Notice>> {
        self.notices.take()
    }

    pub fn status(&self) -> Status {
        let game = lock(&self.shared.game).clone();
        Status { game, ..lock(&self.shared.status).clone() }
    }

    /// Подключения и обрывы, от старых к новым, и итог за неделю.
    pub fn history(&self) -> (Vec<Entry>, history::Week) {
        let h = lock(&self.shared.history);
        (h.list().to_vec(), h.week(history::now()))
    }

    /// Все настройки вместе с профилями игр.
    pub fn config(&self) -> Config {
        lock(&self.shared.all).clone()
    }

    /// Настройки, которые действуют прямо сейчас.
    pub fn current(&self) -> Config {
        lock(&self.shared.cfg).clone()
    }

    pub fn set_config(&self, c: &Config) {
        *lock(&self.shared.all) = c.clone();
        self.shared.choose_config();
    }

    pub fn test_motor(&self, m: Motor) {
        *lock(&self.shared.test) = Some((m, Instant::now() + Duration::from_millis(900)));
        self.shared.wake.set();
    }

    /// Останавливает моторы и отключает виртуальный геймпад.
    pub fn stop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        for w in self.workers.drain(..) {
            let _ = w.join();
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Открыта ли поверх игры панель Windows: пока она впереди, отчёты геймпада до нас не доходят,
/// и тишина ещё не значит обрыв.
fn reports_held() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow};
    let mut name = [0u16; 64];
    let n = unsafe { GetClassNameW(GetForegroundWindow(), name.as_mut_ptr(), name.len() as i32) };
    let name = String::from_utf16_lossy(&name[..n.max(0) as usize]);
    matches!(name.as_str(), "Windows.UI.Core.CoreWindow" | "ApplicationFrameWindow")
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

    /// Берёт настройки запущенной игры или общие.
    fn choose_config(&self) {
        let all = lock(&self.all);
        let now = all.during(lock(&self.game).as_deref());
        *lock(&self.cfg) = now;
        drop(all);
        self.wake.set();
    }

    fn watch_games(&self) {
        let mut looked: Option<Instant> = None;
        while !self.stopping() {
            if looked.is_none_or(|t| t.elapsed() >= GAMES_EVERY) {
                looked = Some(Instant::now());
                let list = lock(&self.all).games.clone();
                let old = lock(&self.game).clone();
                let new = games::active(&list, old.as_deref());
                if new != old {
                    let name = list.iter().find(|g| Some(&g.exe) == new.as_ref()).map(|g| g.name.as_str());
                    log(&format!("профиль: {}", name.unwrap_or("общий")));
                    *lock(&self.game) = new;
                    self.choose_config();
                }
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn work(self: Arc<Self>) {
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
            let away = lock(&self.heard).map_or(Duration::MAX, |t| t.elapsed());
            if away > KEEP_VIRTUAL {
                self.drop_virtual();
            }
            // Геймпада давно нет: ищем реже, чтобы не тратить процессор.
            std::thread::sleep(Duration::from_millis(if away > KEEP_VIRTUAL { 1000 } else { 100 }));
        }
        self.drop_virtual();
    }

    fn drop_virtual(&self) {
        // Отключение ждёт драйвер, поэтому замок к этому времени уже отпущен.
        let old = lock(&self.virt).take();
        drop(old);
        lock(&self.status).xbox = false;
    }

    /// Создаёт виртуальный геймпад, если его нет или драйвер отключился. `false` — не вышло.
    fn ensure_virtual(&self) -> bool {
        if !lock(&self.virt).as_ref().is_some_and(VirtualPad::connected) {
            self.drop_virtual();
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

    fn tell(&self, event: Event, pad: &hid::Pad, charge: Option<(u8, bool)>) {
        let (now, usb, percent) = (history::now(), pad.link == Link::Usb, charge.map(|c| c.0));
        // Связь пропала с последним отчётом, а заметили это чуть позже.
        let quiet = lock(&self.heard).map_or(0, |t| t.elapsed().as_millis() as u64);
        match event {
            Event::On => lock(&self.history).on(now, usb, percent),
            Event::Off | Event::Slept => {
                lock(&self.history).off(now.saturating_sub(quiet), usb, percent, event == Event::Slept)
            }
            Event::Low => {}
        }
        if let Some(tx) = lock(&self.notices).as_ref() {
            let (battery, charging) = (charge.map(|c| c.0), charge.is_some_and(|c| c.1));
            let _ = tx.send(Notice { event, model: pad.info.model, link: pad.link, battery, charging });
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
                        let pause = if !me.live.load(Ordering::Relaxed) {
                            Duration::from_millis(50)
                        } else if me.ensure_virtual() {
                            Duration::from_secs(2)
                        } else {
                            RETRY
                        };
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
        let mut charge = None;
        // Сообщили ли о подключении: после обрыва Windows иногда отдаёт геймпад, от которого ничего не приходит.
        let mut told = false;
        self.live.store(false, Ordering::Relaxed);
        self.silent.store(false, Ordering::Relaxed);
        let (mut mouse, mut gyro, mut alarm) = (Mouse::default(), Gyro::default(), Alarm::default());
        let start = Instant::now();
        let mut idle = Idle::new(start);
        // Просили ли выключить: до следующего касания второй раз не просим.
        let (mut asked_off, mut off) = (false, Event::Off);
        while !self.stopping() {
            match pad.read(&mut buf, Duration::from_millis(100)) {
                Ok(n) => {
                    let quiet = heard.elapsed();
                    self.silent.store(n == 0 && quiet > PROBE, Ordering::Relaxed);
                    let gone = n == 0
                        && quiet > SILENT
                        && (refused.load(Ordering::Relaxed)
                            // По кабелю обрыв обычно виден сразу, поэтому там ждём дольше.
                            || (pad.link == Link::Bluetooth || quiet > KEEP_VIRTUAL) && !reports_held());
                    if gone && told {
                        told = false;
                        self.tell(off, &pad, charge);
                    }
                    if gone && quiet > KEEP_VIRTUAL && self.live.swap(false, Ordering::Relaxed) {
                        self.drop_virtual();
                    }
                    if n > 0 {
                        heard = Instant::now();
                    } else if heard.elapsed() > DEAD && refused.load(Ordering::Relaxed) {
                        log(&format!("геймпад не отвечает, ищу заново; {}", battery::note(charge)));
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
                        if let Some(b) = s.battery {
                            let first = charge.is_none();
                            charge = Some((b, s.charging));
                            if first {
                                log(&format!("при подключении {}", battery::note(charge)));
                            }
                        }
                        *lock(&self.heard) = Some(Instant::now());
                        self.live.store(true, Ordering::Relaxed);
                        // Краткий отчёт без заряда: немного ждём полный.
                        if !told && (charge.is_some() || start.elapsed() > FULL) {
                            told = true;
                            self.tell(Event::On, &pad, charge);
                        }
                        if fresh.elapsed() > STALE {
                            log(&format!("пауза связи {} мс", fresh.elapsed().as_millis()));
                        }
                        let rest = idle.step(&s, Instant::now());
                        let limit = Duration::from_secs(60 * lock(&self.cfg).auto_off as u64);
                        if rest.is_zero() {
                            (asked_off, off) = (false, Event::Off);
                        } else if !limit.is_zero() && rest >= limit && !asked_off {
                            asked_off = true;
                            let done = pad.link == Link::Bluetooth && pad.turn_off();
                            if done {
                                off = Event::Slept;
                            }
                            if pad.link == Link::Bluetooth {
                                let what = if done { "выключаю" } else { "выключить не вышло" };
                                log(&format!("геймпад лежит без дела {} мин, {what}", limit.as_secs() / 60));
                            }
                        }
                        let dt = fresh.elapsed().as_secs_f32() * 1000.0;
                        fresh = Instant::now();
                        let (rules, turn) = {
                            let c = lock(&self.cfg);
                            (c.touch_rules(), c.gyro_rules(&s))
                        };
                        let pressed = s.value(Btn::Touch) > 0;
                        touch::send(&match rules {
                            Some(r) => mouse.step(s.touch, pressed, r, start.elapsed().as_millis() as u32, dt),
                            None => mouse.stop(),
                        });
                        if let Some(a) = s.gyro.and_then(|g| gyro.step(g, turn, dt)) {
                            touch::send(&[a]);
                        }
                        self.apply(s, pad.link);
                        if s.battery.is_some() {
                            let shown = lock(&self.status).state.battery;
                            if let Some(b) = shown.filter(|b| alarm.due(*b, s.charging)) {
                                log(&format!("предупреждаю о разрядке: {}", battery::note(Some((b, false)))));
                                self.tell(Event::Low, &pad, Some((b, false)));
                            }
                        }
                    } else if fresh.elapsed() > STALE {
                        // Отчётов нет или в них пусто (адаптер без геймпада): отпускаем всё.
                        touch::send(&mouse.stop());
                        self.apply(PadState::default(), pad.link);
                        if told && pad.proto.dongle && fresh.elapsed() > FULL {
                            told = false;
                            self.tell(Event::Off, &pad, charge);
                        }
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
                    log(&format!(
                        "связь с геймпадом потеряна: {e}; {}; молчал {} мс",
                        battery::note(charge),
                        heard.elapsed().as_millis()
                    ));
                    break;
                }
            }
        }
        if told && !self.stopping() {
            self.tell(off, &pad, charge);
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
            let silent = self.silent.load(Ordering::Relaxed);
            let wait = sent.map_or(Duration::ZERO, |(p, t)| {
                let pause = pause_before(p, o);
                (if silent { pause.min(PROBE) } else { pause }).saturating_sub(t.elapsed())
            });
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
