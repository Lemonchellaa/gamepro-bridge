//! Значок в трее со своим потоком и очередью сообщений.

use crate::{icon, window, Shared, TITLE};
use gamepro_bridge::lang::{self, tr, trf};
use gamepro_bridge::log::log;
use gamepro_bridge::run::lock;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

static THREAD: AtomicU32 = AtomicU32::new(0);

pub fn spawn(shared: Shared) {
    std::thread::spawn(move || {
        run(&shared);
        lock(&shared.engine).stop();
        log("выход");
        std::process::exit(0);
    });
}

/// Просит поток трея убрать значок и завершить программу; `false`, если поток ещё не готов.
pub fn quit() -> bool {
    let id = THREAD.load(Ordering::Acquire);
    id != 0 && unsafe { PostThreadMessageW(id, WM_QUIT, 0, 0) != 0 }
}

fn image(badge: bool) -> tray_icon::Icon {
    tray_icon::Icon::from_rgba(icon::rgba(32, badge), 32, 32).expect("размер значка верный")
}

fn build(menu: &Menu) -> Result<TrayIcon, tray_icon::Error> {
    TrayIconBuilder::new()
        .with_menu(Box::new(menu.clone()))
        .with_menu_on_left_click(false)
        .with_tooltip(TITLE)
        .with_icon(image(false))
        .build()
}

/// Возвращается, когда программу попросили закрыть.
fn run(shared: &Shared) {
    unsafe {
        let mut m: MSG = std::mem::zeroed();
        // Создаёт очередь сообщений до того, как поток объявит себя готовым.
        PeekMessageW(&mut m, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
        THREAD.store(GetCurrentThreadId(), Ordering::Release);
    }
    let open = MenuItem::new(tr("Открыть"), true, None);
    let update = MenuItem::new(tr("Проверить обновления"), true, None);
    let exit = MenuItem::new(tr("Выход"), true, None);
    let menu = Menu::new();
    for item in [&open, &update, &exit] {
        let _ = menu.append(item);
    }
    let (exit_id, update_id, updater) = (exit.id().clone(), update.id().clone(), shared.updater.clone());
    MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
        if e.id == exit_id {
            quit();
            return;
        }
        if e.id == update_id && updater.available().is_none() {
            updater.check_async();
        }
        window::request_show(); // ход проверки и список изменений показывает окно
    }));
    TrayIconEvent::set_event_handler(Some(|e| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
            window::request_show();
        }
    }));

    let mut tray = build(&menu);
    if let Err(e) = &tray {
        log(&format!("значок в трее пока не создан: {e}"));
    }
    let mut shown = (None::<String>, lang::get());
    unsafe {
        SetTimer(std::ptr::null_mut(), 0, 2000, None);
        let mut m: MSG = std::mem::zeroed();
        while GetMessageW(&mut m, std::ptr::null_mut(), 0, 0) > 0 {
            if m.message == WM_TIMER && m.hwnd.is_null() {
                // При входе в Windows панель задач бывает ещё не готова.
                if tray.is_err() {
                    tray = build(&menu);
                    shown.0 = None;
                }
                let new = (shared.updater.available().map(|r| r.version), lang::get());
                if let (Ok(t), true) = (&tray, new != shown) {
                    let _ = t.set_icon(Some(image(new.0.is_some())));
                    let (tip, item) = match &new.0 {
                        Some(v) => (trf("{}: доступна версия {}", &[&TITLE, v]), trf("Обновить до версии {}…", &[v])),
                        None => (TITLE.to_string(), tr("Проверить обновления").to_string()),
                    };
                    let _ = t.set_tooltip(Some(tip));
                    update.set_text(item);
                    open.set_text(tr("Открыть"));
                    exit.set_text(tr("Выход"));
                    shown = new;
                }
                continue;
            }
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
    drop(tray);
    std::thread::sleep(Duration::from_millis(50));
}
