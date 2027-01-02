#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(feature = "demo")]
mod demo;
mod icon;
mod toast;
mod tray;
mod ui;
mod widgets;
mod window;

use eframe::egui;
use std::sync::atomic::AtomicBool;
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;
use stickmorph::lang::{tr, trf};
use stickmorph::log::{log, log_panics};
use stickmorph::run::lock;
use stickmorph::setup::Setup;
use stickmorph::update::{self, Updater};
use stickmorph::{config::Config, engine::Engine};

pub const TITLE: &str = "Stickmorph";

/// Общее для окна и значка в трее.
#[derive(Clone)]
pub struct Shared {
    pub engine: Arc<Mutex<Engine>>,
    pub updater: Arc<Updater>,
    pub setup: Arc<Setup>,
    /// Окно свёрнуто или закрыто другим, рисовать незачем.
    pub unseen: Arc<AtomicBool>,
}

fn main() {
    #[cfg(feature = "demo")]
    {
        if demo::toast() {
            return;
        }
        run_window(demo::shared(), demo::get("note")).unwrap();
        std::process::exit(0);
    }
    #[cfg(not(feature = "demo"))]
    app();
}

#[cfg_attr(feature = "demo", allow(dead_code))]
fn app() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    log_panics();
    if args.first().is_some_and(|a| a == update::INSTALL_ARG) {
        return update::install_main(&args[1..]);
    }
    // Копию для обновления открыли сами, например из Проводника: запускаем настоящую программу.
    if let Some(real) = stickmorph::run::my_exe().ok().and_then(|exe| update::real_program(&exe)) {
        window::leave_copy(&real);
        // Обновилась сама копия: настоящая программа осталась прежней, переносим новую и туда.
        if args.iter().any(|a| a == update::UPDATED_ARG) {
            if let Err(e) = stickmorph::run::my_exe().and_then(|me| std::fs::copy(me, &real)) {
                log(&format!("обновления: {} не заменён: {e}", real.display()));
            }
        }
        if std::process::Command::new(&real).args(&args).spawn().is_ok() {
            return;
        }
    }
    // Сборка для проверки отката неудачного обновления.
    if option_env!("STICKMORPH_BREAK").is_some() {
        std::process::exit(3);
    }
    let Some(show) = window::first_instance() else {
        return;
    };
    let has = |flag: &str| args.iter().any(|a| a == flag);
    log(&format!("запуск, версия {}", update::version()));

    window::move_autostart();

    let cfg = Config::load(&Config::path());
    cfg.apply_lang();
    let shared = Shared {
        engine: Arc::new(Mutex::new(Engine::start(cfg))),
        updater: Updater::start(),
        setup: Setup::new(),
        unseen: Default::default(),
    };
    tray::spawn(shared.clone());
    toast::spawn(shared.clone());

    let (tx, open) = mpsc::channel();
    if !has(window::TRAY_ARG) {
        let _ = tx.send(());
    }
    std::thread::spawn(move || {
        while show.wait() {
            if !window::reveal() && tx.send(()).is_err() {
                break;
            }
        }
    });
    let mut note = if has(update::UPDATED_ARG) {
        Some(trf("Программа обновлена до версии {}", &[&update::version()]))
    } else if has(update::FAILED_ARG) {
        Some(tr("Обновление не установилось, работает прежняя версия. Подробности в bridge.log").into())
    } else {
        None
    };

    // В трее окна нет совсем: не тратятся ни процессор, ни видеопамять.
    while open.recv().is_ok() {
        // Сбой графики не повод отключать геймпад: остаёмся в трее.
        if let Err(e) = run_window(shared.clone(), note.take()) {
            log(&format!("окно не открылось: {e}"));
        } else if !lock(&shared.engine).config().close_to_tray {
            break;
        }
        window::finish_close();
        while open.try_recv().is_ok() {}
    }
    // Значок убирает и процесс завершает поток трея; если его нет, выходим сами.
    if tray::quit() {
        std::thread::sleep(Duration::from_secs(30));
    }
    lock(&shared.engine).stop();
}

fn run_window(shared: Shared, note: Option<String>) -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(TITLE)
            .with_inner_size(ui::SIZE * ui::zoom())
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_maximize_button(false)
            .with_icon(egui::IconData { rgba: icon::rgba(64, false), width: 64, height: 64 }),
        // Частоту кадров задаёт само окно; ожидание vsync в драйвере зря грузит процессор.
        vsync: false,
        run_and_return: true,
        ..Default::default()
    };
    eframe::run_native(TITLE, options, Box::new(|cc| Ok(Box::new(ui::App::new(cc, shared, note)))))
}
