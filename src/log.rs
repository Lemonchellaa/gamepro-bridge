//! Журнал bridge.log рядом с программой.

use std::io::Write;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;

const LIMIT: u64 = 512 * 1024;

pub fn log(text: &str) {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let path = exe.with_file_name("bridge.log");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > LIMIT) {
        let _ = std::fs::rename(&path, path.with_extension("old.log"));
    }
    let t = unsafe {
        let mut t = std::mem::zeroed();
        GetLocalTime(&mut t);
        t
    };
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(
            f,
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02} {text}",
            t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
        );
    }
}

/// Паника любого потока попадает в журнал: консоли у программы нет.
pub fn log_panics() {
    std::panic::set_hook(Box::new(|p| log(&format!("ВНУТРЕННЯЯ ОШИБКА: {p}"))));
}
