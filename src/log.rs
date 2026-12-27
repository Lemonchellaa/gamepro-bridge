//! Журнал связи bridge.log рядом с программой, время UTC.

use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};

const LIMIT: u64 = 512 * 1024;

pub fn log(text: &str) {
    let Ok(exe) = std::env::current_exe() else { return };
    let path = exe.with_file_name("bridge.log");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > LIMIT) {
        let _ = std::fs::rename(&path, path.with_extension("old.log"));
    }
    let s = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() % 86400;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{:02}:{:02}:{:02} {text}", s / 3600, s / 60 % 60, s % 60);
    }
}
