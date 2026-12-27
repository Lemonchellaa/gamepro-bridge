#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod icon;
mod tray;
mod ui;
mod window;

use eframe::egui;
use gamepro_bridge::{config::Config, engine::Engine};
use std::sync::{mpsc, Arc, Mutex};

pub const TITLE: &str = "GamePro Bridge";
pub type SharedEngine = Arc<Mutex<Engine>>;

fn main() -> anyhow::Result<()> {
    let Some(show) = window::first_instance() else { return Ok(()) };
    let engine: SharedEngine = Arc::new(Mutex::new(Engine::start(Config::load(&Config::path()))));
    tray::spawn(engine.clone());

    let (tx, open) = mpsc::channel();
    if !std::env::args().any(|a| a == window::TRAY_ARG) {
        tx.send(())?;
    }
    std::thread::spawn(move || {
        while show.wait() {
            if !window::reveal() && tx.send(()).is_err() {
                break;
            }
        }
    });

    // В трее окна нет совсем: не тратятся ни процессор, ни видеопамять.
    while open.recv().is_ok() {
        run_window(engine.clone()).map_err(|e| anyhow::anyhow!("{e}"))?;
        window::finish_close();
        while open.try_recv().is_ok() {}
        if !engine.lock().unwrap().config().close_to_tray {
            break;
        }
    }
    engine.lock().unwrap().stop();
    Ok(())
}

fn run_window(engine: SharedEngine) -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(TITLE)
            .with_inner_size([940.0, 540.0])
            .with_resizable(false)
            .with_maximize_button(false)
            .with_icon(egui::IconData { rgba: icon::rgba(64), width: 64, height: 64 }),
        // Частоту кадров задаёт само окно; ожидание vsync в драйвере зря грузит процессор.
        vsync: false,
        run_and_return: true,
        ..Default::default()
    };
    eframe::run_native(TITLE, options, Box::new(|cc| Ok(Box::new(ui::App::new(cc, engine)))))
}
