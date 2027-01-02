//! Один экземпляр, показ окна, автозапуск.

use std::path::Path;
use std::ptr::{null, null_mut};
use stickmorph::log::log;
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, LocalFree, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, HANDLE, HWND, RECT, WAIT_OBJECT_0,
};
use windows_sys::Win32::Graphics::Dwm::*;
use windows_sys::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
use winreg::RegKey;

pub const TRAY_ARG: &str = "--tray";
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const ONCE_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\RunOnce";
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

/// Прежнее имя программы: с ним версии до 0.9.0 и новая не запустятся вместе.
const SHOW_EVENT: &str = "Local\\GameProBridge.Show";
/// Событие доступно пользователю, администраторам и системе: иначе обычный запуск не видит копию,
/// запущенную от имени администратора, и рядом начинает работать вторая.
const SHOW_ACCESS: &str = "D:(A;;0x1F0003;;;IU)(A;;0x1F0003;;;BA)(A;;0x1F0003;;;SY)";

/// Событие и код Windows: `ERROR_ALREADY_EXISTS`, если оно уже было.
fn event(name: &str, access: &str) -> (HANDLE, u32) {
    unsafe {
        let mut sd = std::ptr::null_mut();
        let access = wide(access);
        ConvertStringSecurityDescriptorToSecurityDescriptorW(access.as_ptr(), SDDL_REVISION_1, &mut sd, null_mut());
        let size = size_of::<SECURITY_ATTRIBUTES>() as u32;
        let sa = SECURITY_ATTRIBUTES { nLength: size, lpSecurityDescriptor: sd, bInheritHandle: 0 };
        let h = CreateEventW(&sa, 0, 0, wide(name).as_ptr());
        let code = GetLastError();
        LocalFree(sd);
        (h, code)
    }
}

/// Запущена ли программа. Закрытое для нас событие тоже значит, что да: так бывает у прежних версий.
fn running(code: u32) -> bool {
    matches!(code, ERROR_ALREADY_EXISTS | ERROR_ACCESS_DENIED)
}

/// `None` — программа уже запущена, её попросили показать окно.
pub fn first_instance() -> Option<ShowEvent> {
    let (h, code) = event(SHOW_EVENT, SHOW_ACCESS);
    if running(code) {
        unsafe {
            AllowSetForegroundWindow(ASFW_ANY);
            SetEvent(h);
        }
        return None;
    }
    Some(ShowEvent(h))
}

pub fn request_show() {
    let (h, _) = event(SHOW_EVENT, SHOW_ACCESS);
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

/// Не видно ли окна совсем: свёрнуто или целиком закрыто другим, например игрой на весь экран.
pub fn unseen() -> bool {
    /// Сквозь такие окна может быть видно нас: значок записи, счётчик кадров поверх экрана.
    const GLASS: u32 = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOREDIRECTIONBITMAP;
    let ours = find();
    if ours.is_null() {
        return false;
    }
    unsafe {
        let mut me = std::mem::zeroed();
        if IsIconic(ours) != 0 {
            return true;
        }
        if GetWindowRect(ours, &mut me) == 0 {
            return false;
        }
        let mut above = GetWindow(ours, GW_HWNDPREV);
        while !above.is_null() {
            let (mut r, mut cloaked) = (std::mem::zeroed(), 0u32);
            if IsWindowVisible(above) != 0
                && IsIconic(above) == 0
                && GetWindowLongW(above, GWL_EXSTYLE) as u32 & GLASS == 0
                && GetWindowRect(above, &mut r) != 0
                && covers(&r, &me)
            {
                // Спрятанные окна магазинных программ Windows считает видимыми.
                DwmGetWindowAttribute(above, DWMWA_CLOAKED as u32, (&raw mut cloaked).cast(), 4);
                if cloaked == 0 {
                    return true;
                }
            }
            above = GetWindow(above, GW_HWNDPREV);
        }
    }
    false
}

fn covers(big: &RECT, small: &RECT) -> bool {
    big.left <= small.left && big.top <= small.top && big.right >= small.right && big.bottom >= small.bottom
}

fn autostart_command() -> std::io::Result<String> {
    Ok(format!("\"{}\" {TRAY_ARG}", stickmorph::run::my_exe()?.display()))
}

fn user() -> RegKey {
    RegKey::predef(HKEY_CURRENT_USER)
}

/// Включён ли автозапуск именно этого файла: запись на старый путь не считается,
/// выключенная в диспетчере задач тоже.
pub fn autostart() -> bool {
    autostart_in(&user())
}

fn autostart_in(user: &RegKey) -> bool {
    let saved = user.open_subkey(RUN_KEY).and_then(|k| k.get_value::<String, _>(RUN_NAME));
    // Нечётный первый байт — выключено в диспетчере задач или параметрах Windows.
    let state = user.open_subkey(APPROVED_KEY).and_then(|k| k.get_raw_value(RUN_NAME));
    let off = state.is_ok_and(|v| v.bytes.first().is_some_and(|b| b & 1 != 0));
    !off && matches!((saved, autostart_command()), (Ok(a), Ok(b)) if a.eq_ignore_ascii_case(&b))
}

pub fn set_autostart(on: bool) -> std::io::Result<()> {
    set_autostart_in(&user(), on)
}

fn set_autostart_in(user: &RegKey, on: bool) -> std::io::Result<()> {
    let gone = |r: std::io::Result<()>| match r {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        r => r,
    };
    if !on {
        let (key, _) = user.create_subkey(RUN_KEY)?;
        return gone(key.delete_value(RUN_NAME));
    }
    write_autostart(user)?;
    // Иначе запрет из диспетчера задач остался бы в силе.
    gone(user.open_subkey_with_flags(APPROVED_KEY, KEY_WRITE).and_then(|k| k.delete_value(RUN_NAME)))
}

fn write_autostart(user: &RegKey) -> std::io::Result<()> {
    user.create_subkey(RUN_KEY)?.0.set_value(RUN_NAME, &autostart_command()?)
}

/// Автозапуск, включённый у копии для обновления, переводит на настоящую программу.
pub fn leave_copy(real: &Path) {
    let Ok(run) = user().open_subkey_with_flags(RUN_KEY, KEY_READ | KEY_WRITE) else {
        return;
    };
    if let (Ok(saved), Ok(mine)) = (run.get_value::<String, _>(RUN_NAME), autostart_command()) {
        if saved.eq_ignore_ascii_case(&mine) {
            let _ = run.set_value(RUN_NAME, &format!("\"{}\" {TRAY_ARG}", real.display()));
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
    let user = user();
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
    match write_autostart(&user).and_then(|()| run.delete_value(OLD_RUN_NAME)) {
        Ok(()) => log("автозапуск перенесён на новое название"),
        Err(e) => log(&format!("автозапуск не перенесён: {e}")),
    }
}

/// Перезагружает компьютер и просит Windows один раз открыть программу после входа.
#[cfg_attr(feature = "demo", allow(dead_code))]
pub fn reboot() -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    let exe = format!("\"{}\"", stickmorph::run::my_exe()?.display());
    let (once, _) = user().create_subkey(ONCE_KEY)?;
    once.set_value(RUN_NAME, &exe)?;
    log("перезагрузка по кнопке в помощнике");
    // С нулевой задержкой Windows не закрывает силой программы с несохранённым.
    let mut run = std::process::Command::new("shutdown.exe");
    match run.args(["/r", "/t", "0"]).creation_flags(CREATE_NO_WINDOW).status() {
        Ok(s) if s.success() => Ok(()),
        r => {
            let _ = once.delete_value(RUN_NAME);
            Err(r.err().unwrap_or_else(|| std::io::Error::other("shutdown.exe")))
        }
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

/// Тёмная ли тема у программ в настройках Windows.
pub fn dark_apps() -> bool {
    let key = user().open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    key.and_then(|k| k.get_value::<u32, _>("AppsUseLightTheme")).is_ok_and(|light| light == 0)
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
    fn copy_run_by_administrator_counts_as_running() {
        let name = format!("Local\\Stickmorph.Test.{}", std::process::id());
        // Сюда нельзя никому: таким обычная копия видит событие программы, запущенной администратором.
        let (closed, code) = event(&format!("{name}.closed"), "D:(D;;GA;;;WD)");
        assert!(!closed.is_null() && !running(code));
        let (h, code) = event(&format!("{name}.closed"), SHOW_ACCESS);
        assert!(h.is_null() && running(code), "{code}");
        // А наше событие видно, и повторный запуск его находит.
        let (first, code) = event(&name, SHOW_ACCESS);
        assert!(!first.is_null() && !running(code));
        let (second, code) = event(&name, SHOW_ACCESS);
        assert!(!second.is_null() && running(code));
        for h in [closed, first, second] {
            unsafe { CloseHandle(h) };
        }
    }

    #[test]
    fn autostart_respects_task_manager_and_can_be_turned_back_on() {
        // Своя ветка реестра: настоящий автозапуск проверка не трогает.
        let path = format!(r"Software\StickmorphTest{}", std::process::id());
        let (root, _) = user().create_subkey(&path).unwrap();
        set_autostart_in(&root, true).unwrap();
        assert!(autostart_in(&root));
        let (approved, _) = root.create_subkey(APPROVED_KEY).unwrap();
        let state = |b: u8| winreg::RegValue { vtype: winreg::enums::REG_BINARY, bytes: vec![b, 0, 0, 0] };
        approved.set_raw_value(RUN_NAME, &state(2)).unwrap();
        assert!(autostart_in(&root));
        approved.set_raw_value(RUN_NAME, &state(3)).unwrap();
        let seen_off = !autostart_in(&root);
        set_autostart_in(&root, true).unwrap();
        let back_on = autostart_in(&root) && approved.get_raw_value(RUN_NAME).is_err();
        set_autostart_in(&root, false).unwrap();
        let off = !autostart_in(&root);
        user().delete_subkey_all(&path).unwrap();
        assert!(seen_off && back_on && off, "{seen_off} {back_on} {off}");
    }

    #[test]
    fn old_autostart_is_recognized() {
        let exe = std::env::current_exe().unwrap();
        assert!(ours(&format!("\"{}\" --tray", exe.display()).to_uppercase(), &exe));
        assert!(ours(r#""C:\нет такой папки\GameProBridge.exe" --tray"#, &exe));
        // Другая копия программы на месте: её автозапуск не трогаем.
        assert!(!ours(r#""C:\Windows\explorer.exe" --tray"#, &exe));
    }
}
