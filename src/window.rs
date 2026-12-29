//! Один экземпляр, показ окна, автозапуск.

use std::path::Path;
use std::ptr::null;
use stickmorph::log::log;
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND, WAIT_OBJECT_0};
use windows_sys::Win32::Graphics::Dwm::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
use winreg::RegKey;

pub const TRAY_ARG: &str = "--tray";
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const RUN_NAME: &str = "Stickmorph";
/// Так запись называлась до версии 0.9.0.
const OLD_RUN_NAME: &str = "GameProBridge";

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Общее для всех экземпляров событие «показать окно».
pub struct ShowEvent(HANDLE);
unsafe impl Send for ShowEvent {}

impl ShowEvent {
    pub fn wait(&self) -> bool {
        unsafe { WaitForSingleObject(self.0, INFINITE) == WAIT_OBJECT_0 }
    }
}

fn show_event() -> (HANDLE, bool) {
    unsafe {
        // Прежнее имя программы: с ним версии до 0.9.0 и новая не запустятся вместе.
        let h = CreateEventW(null(), 0, 0, wide("Local\\GameProBridge.Show").as_ptr());
        (h, GetLastError() == ERROR_ALREADY_EXISTS)
    }
}

/// `None` — программа уже запущена, её попросили показать окно.
pub fn first_instance() -> Option<ShowEvent> {
    let (h, exists) = show_event();
    if exists {
        unsafe {
            AllowSetForegroundWindow(ASFW_ANY);
            SetEvent(h);
        }
        return None;
    }
    Some(ShowEvent(h))
}

pub fn request_show() {
    let (h, _) = show_event();
    unsafe {
        SetEvent(h);
        CloseHandle(h);
    }
}

fn find() -> HWND {
    // Класс окон winit: не спутать с чужим окном с тем же заголовком.
    unsafe { FindWindowW(wide("Window Class").as_ptr(), wide(crate::TITLE).as_ptr()) }
}

/// Окно программы для системных вопросов.
pub fn handle() -> isize {
    find() as isize
}

/// Выводит открытое окно вперёд; `false`, если окна сейчас нет.
pub fn reveal() -> bool {
    let h = find();
    if h.is_null() {
        return false;
    }
    unsafe {
        if IsIconic(h) != 0 {
            ShowWindow(h, SW_RESTORE);
        }
        SetForegroundWindow(h);
    }
    true
}

/// Свёрнуто ли окно: тогда рисовать незачем.
pub fn minimized() -> bool {
    let h = find();
    !h.is_null() && unsafe { IsIconic(h) != 0 }
}

fn autostart_command() -> std::io::Result<String> {
    Ok(format!("\"{}\" {TRAY_ARG}", stickmorph::run::my_exe()?.display()))
}

/// Включён ли автозапуск именно этого файла: запись на старый путь не считается.
pub fn autostart() -> bool {
    let saved = RegKey::predef(HKEY_CURRENT_USER).open_subkey(RUN_KEY).and_then(|k| k.get_value::<String, _>(RUN_NAME));
    matches!((saved, autostart_command()), (Ok(a), Ok(b)) if a.eq_ignore_ascii_case(&b))
}

pub fn set_autostart(on: bool) -> std::io::Result<()> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN_KEY)?;
    if on {
        key.set_value(RUN_NAME, &autostart_command()?)
    } else {
        match key.delete_value(RUN_NAME) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            r => r,
        }
    }
}

/// Наша ли это запись автозапуска: ведёт на этот файл или на уже переименованный прежний.
fn ours(command: &str, exe: &Path) -> bool {
    let path = Path::new(command.trim_start_matches('"').split('"').next().unwrap_or_default());
    path.as_os_str().eq_ignore_ascii_case(exe.as_os_str()) || !path.exists()
}

/// Переносит автозапуск, включённый под прежним названием. Выключенный в диспетчере задач остаётся выключенным.
pub fn move_autostart() {
    let user = RegKey::predef(HKEY_CURRENT_USER);
    let Ok(run) = user.open_subkey_with_flags(RUN_KEY, KEY_READ | KEY_WRITE) else {
        return;
    };
    let (Ok(old), Ok(exe)) = (run.get_value::<String, _>(OLD_RUN_NAME), stickmorph::run::my_exe()) else {
        return;
    };
    if !ours(&old, &exe) {
        return;
    }
    if let Ok(approved) = user.open_subkey_with_flags(APPROVED_KEY, KEY_READ | KEY_WRITE) {
        if let Ok(state) = approved.get_raw_value(OLD_RUN_NAME) {
            let _ = approved.set_raw_value(RUN_NAME, &state);
            let _ = approved.delete_value(OLD_RUN_NAME);
        }
    }
    match set_autostart(true).and_then(|()| run.delete_value(OLD_RUN_NAME)) {
        Ok(()) => log("автозапуск перенесён на новое название"),
        Err(e) => log(&format!("автозапуск не перенесён: {e}")),
    }
}

/// Открывает страницу в браузере или программу.
pub fn browse(url: &str) {
    let (verb, url) = (wide("open"), wide(url));
    unsafe { ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), url.as_ptr(), null(), null(), SW_SHOWNORMAL) };
}

/// winit уничтожает окно сообщением самому себе, поэтому после выхода из eframe
/// очередь нужно дочитать, иначе на экране останется неживое окно.
pub fn finish_close() {
    unsafe {
        let mut m: MSG = std::mem::zeroed();
        for _ in 0..100 {
            while PeekMessageW(&mut m, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
            if find().is_null() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        // Драйвер видеокарты остаётся загруженным; его память до следующего открытия не нужна, отдаём её Windows.
        SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

/// Размытый рабочий стол под окном и скруглённые углы. `false`, если Windows так не умеет:
/// тогда фон окна должен быть сплошным.
pub fn backdrop(dark: bool) -> bool {
    let h = find();
    let set = |attr: i32, value: i32| unsafe {
        DwmSetWindowAttribute(h, attr as u32, (&value as *const i32).cast(), size_of::<i32>() as u32) >= 0
    };
    set(DWMWA_USE_IMMERSIVE_DARK_MODE, dark as i32);
    set(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND);
    // Рамку в окно не растягиваем: Windows нарисовала бы под нашими кнопками свои.
    set(DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_TRANSIENTWINDOW)
}

/// Включены ли анимации в настройках Windows.
pub fn animations() -> bool {
    let mut on: i32 = 1;
    unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&mut on as *mut i32).cast(), 0) };
    on != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_autostart_is_recognized() {
        let exe = std::env::current_exe().unwrap();
        assert!(ours(&format!("\"{}\" --tray", exe.display()).to_uppercase(), &exe));
        assert!(ours(r#""C:\нет такой папки\GameProBridge.exe" --tray"#, &exe));
        // Другая копия программы на месте: её автозапуск не трогаем.
        assert!(!ours(r#""C:\Windows\explorer.exe" --tray"#, &exe));
    }
}
