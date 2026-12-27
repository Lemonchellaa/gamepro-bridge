//! Значок в трее со своим потоком и очередью сообщений.

use crate::{icon, window, SharedEngine, TITLE};
use gamepro_bridge::log::log;
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub fn spawn(engine: SharedEngine) {
    std::thread::spawn(move || {
        if let Err(e) = run() {
            log(&format!("значок в трее не создан: {e:#}"));
            return;
        }
        engine.lock().unwrap().stop();
        std::process::exit(0);
    });
}

/// Возвращается, когда пользователь выбрал «Выход».
fn run() -> anyhow::Result<()> {
    let (open, quit) = (MenuItem::new("Открыть", true, None), MenuItem::new("Выход", true, None));
    let menu = Menu::with_items(&[&open, &quit])?;
    let quit_id = quit.id().clone();
    MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
        if e.id == quit_id {
            unsafe { PostQuitMessage(0) };
        } else {
            window::request_show();
        }
    }));
    TrayIconEvent::set_event_handler(Some(|e| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
            window::request_show();
        }
    }));
    let _tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip(TITLE)
        .with_icon(tray_icon::Icon::from_rgba(icon::rgba(32), 32, 32)?)
        .build()?;
    unsafe {
        let mut m: MSG = std::mem::zeroed();
        while GetMessageW(&mut m, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
    Ok(())
}
