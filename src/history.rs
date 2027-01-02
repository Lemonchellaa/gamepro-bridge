//! История связи: когда геймпад подключался, пропадал и сколько у него было заряда.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};

/// Сколько событий храним.
const LIMIT: usize = 300;
/// Вернулся быстрее — связь обрывалась; дольше — геймпад, скорее всего, выключили.
const BACK: u64 = 60_000;
const WEEK: u64 = 7 * 24 * 3600 * 1000;
/// При таком заряде обрыв легко объясняется аккумулятором.
const WEAK: u8 = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    On,
    Lost,
    /// Программа выключила его сама: лежал без дела.
    Slept,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// Миллисекунды с 1970 года.
    pub at: u64,
    pub kind: Kind,
    #[serde(default)]
    pub usb: bool,
    #[serde(default)]
    pub charge: Option<u8>,
    /// Через сколько вернулся (0 — не вернулся).
    #[serde(default)]
    pub ms: u64,
}

impl Entry {
    /// Обрыв, а не выключение: геймпад сразу вернулся.
    pub fn dropped(&self) -> bool {
        self.kind == Kind::Lost && self.ms > 0 && !self.usb
    }
}

#[derive(Debug, Default)]
pub struct History {
    path: Option<PathBuf>,
    list: Vec<Entry>,
}

/// Итог за неделю.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Week {
    pub drops: usize,
    /// Из них с почти пустым аккумулятором.
    pub weak: usize,
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

impl History {
    /// Читает файл; непонятный или отсутствующий — пустая история.
    pub fn open(path: &Path) -> Self {
        let list = std::fs::read(path).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default();
        Self { path: Some(path.into()), list }
    }

    /// История в памяти, без файла.
    pub fn of(list: Vec<Entry>) -> Self {
        Self { path: None, list }
    }

    /// От старых к новым.
    pub fn list(&self) -> &[Entry] {
        &self.list
    }

    pub fn on(&mut self, at: u64, usb: bool, charge: Option<u8>) {
        match self.list.last_mut() {
            Some(e) if e.kind == Kind::Lost && e.ms == 0 && e.usb == usb && at.saturating_sub(e.at) <= BACK => {
                e.ms = at.saturating_sub(e.at).max(1);
                self.save();
            }
            _ => self.add(Entry { at, kind: Kind::On, usb, charge, ms: 0 }),
        }
    }

    pub fn off(&mut self, at: u64, usb: bool, charge: Option<u8>, slept: bool) {
        let kind = if slept { Kind::Slept } else { Kind::Lost };
        self.add(Entry { at, kind, usb, charge, ms: 0 });
    }

    pub fn week(&self, now: u64) -> Week {
        let drops = self.list.iter().filter(|e| e.dropped() && now.saturating_sub(e.at) < WEEK);
        let weak = drops.clone().filter(|e| e.charge.is_some_and(|c| c <= WEAK)).count();
        Week { drops: drops.count(), weak }
    }

    fn add(&mut self, e: Entry) {
        self.list.push(e);
        let extra = self.list.len().saturating_sub(LIMIT);
        self.list.drain(..extra);
        self.save();
    }

    fn save(&self) {
        let Some(path) = &self.path else { return };
        let tmp = path.with_extension("tmp");
        let text = serde_json::to_string(&self.list).unwrap_or_default();
        if let Err(e) = std::fs::write(&tmp, text).and_then(|()| std::fs::rename(&tmp, path)) {
            crate::log::log(&format!("история связи не сохранилась: {e}"));
        }
    }
}

/// Месяц, день, час и минута по часам компьютера.
pub fn local(at: u64) -> Option<[u16; 4]> {
    // FILETIME считает по 100 нс с 1601 года.
    let t = at.checked_add(11_644_473_600_000)?.checked_mul(10_000)?;
    let file = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 };
    unsafe {
        let (mut utc, mut here): (SYSTEMTIME, SYSTEMTIME) = (std::mem::zeroed(), std::mem::zeroed());
        let ok = FileTimeToSystemTime(&file, &mut utc) != 0
            && SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut here) != 0;
        ok.then_some([here.wMonth, here.wDay, here.wHour, here.wMinute])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: u64 = 60_000;

    #[test]
    fn quick_return_is_a_drop_and_late_one_is_not() {
        let mut h = History::default();
        h.on(0, false, Some(50));
        h.off(MIN, false, Some(48), false);
        h.on(MIN + 4000, false, Some(48));
        assert_eq!(h.list().len(), 2);
        assert!(h.list()[1].dropped() && h.list()[1].ms == 4000);
        h.off(10 * MIN, false, Some(10), false);
        h.on(30 * MIN, false, Some(10));
        assert!(!h.list()[2].dropped() && h.list()[3].kind == Kind::On);
        // Выключенный программой и включённый кнопкой PS — не обрыв.
        h.off(40 * MIN, false, None, true);
        h.on(40 * MIN + 5000, false, None);
        assert_eq!(h.list().len(), 6);
        assert_eq!(h.week(41 * MIN), Week { drops: 1, weak: 0 });
        assert_eq!(h.week(WEEK * 2), Week::default());
    }

    #[test]
    fn weak_battery_is_counted_and_cable_is_not() {
        let mut h = History::default();
        for (t, usb, charge) in [(0, false, 9), (10, false, 60), (20, true, 9)] {
            h.off(t * MIN, usb, Some(charge), false);
            h.on(t * MIN + 1000, usb, Some(charge));
        }
        // Кабель выдёргивают руками, это не обрыв связи.
        assert_eq!(h.week(21 * MIN), Week { drops: 2, weak: 1 });
    }

    #[test]
    fn file_keeps_the_latest() {
        let path = std::env::temp_dir().join(format!("stickmorph-history-{}.json", std::process::id()));
        let mut h = History::open(&path);
        for i in 0..LIMIT as u64 + 5 {
            h.off(i * 10 * MIN, false, None, true);
        }
        let again = History::open(&path);
        assert_eq!(again.list(), h.list());
        assert_eq!((again.list().len(), again.list()[0].at), (LIMIT, 50 * MIN));
        std::fs::write(&path, "{oops").unwrap();
        assert!(History::open(&path).list().is_empty());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn local_time_is_readable() {
        let [month, day, hour, minute] = local(now()).unwrap();
        assert!((1..=12).contains(&month) && (1..=31).contains(&day) && hour < 24 && minute < 60);
        assert_eq!(local(u64::MAX), None);
    }
}
