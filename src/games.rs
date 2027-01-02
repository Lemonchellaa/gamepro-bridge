//! Какая из игр с профилем сейчас запущена и какие программы открыты.

use crate::config::Game;
use std::path::Path;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{CloseHandle, HWND, INVALID_HANDLE_VALUE, LPARAM};
use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::Controls::Dialogs::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Окна самой Windows: в них не играют.
const SYSTEM: [&str; 7] = [
    "explorer.exe",
    "applicationframehost.exe",
    "textinputhost.exe",
    "systemsettings.exe",
    "shellexperiencehost.exe",
    "startmenuexperiencehost.exe",
    "searchhost.exe",
];
const LONGEST_NAME: usize = 40;

/// Запущенная программа.
#[derive(Clone, Debug, PartialEq)]
struct Process {
    id: u32,
    /// Имя файла без папки.
    file: String,
}

/// Открытое окно, для которого можно завести профиль.
#[derive(Clone, Debug, PartialEq)]
pub struct Open {
    pub name: String,
    pub exe: String,
}

fn text(buf: &[u16]) -> String {
    String::from_utf16_lossy(&buf[..buf.iter().position(|c| *c == 0).unwrap_or(buf.len())])
}

/// Имя файла из полного пути.
pub fn file_of(exe: &str) -> &str {
    exe.rsplit(['\\', '/']).next().unwrap_or(exe)
}

fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

fn processes() -> Vec<Process> {
    let mut out = Vec::new();
    unsafe {
        let all = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if all == INVALID_HANDLE_VALUE {
            return out;
        }
        let mut p: PROCESSENTRY32W = std::mem::zeroed();
        p.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(all, &mut p) != 0;
        while more {
            out.push(Process { id: p.th32ProcessID, file: text(&p.szExeFile) });
            more = Process32NextW(all, &mut p) != 0;
        }
        CloseHandle(all);
    }
    out
}

/// Полный путь программы; защита игры может его не отдать.
fn path_of(id: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id);
        if h.is_null() {
            return None;
        }
        let (mut buf, mut n) = ([0u16; 1024], 1024);
        let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut n) != 0;
        CloseHandle(h);
        ok.then(|| String::from_utf16_lossy(&buf[..n as usize]))
    }
}

fn owner(window: HWND) -> u32 {
    let mut id = 0;
    unsafe { GetWindowThreadProcessId(window, &mut id) };
    id
}

/// Путь из профиля игры, которая сейчас запущена. `now` — игра, чей профиль уже действует.
pub fn active(games: &[Game], now: Option<&str>) -> Option<String> {
    if games.is_empty() {
        return None;
    }
    let front = owner(unsafe { GetForegroundWindow() });
    choose(games, &processes(), front, now, path_of)
}

/// Важнее всего игра, которая впереди. Если впереди что-то другое, действующий профиль остаётся,
/// пока его игра не закрыта: сворачивание ничего не меняет.
fn choose(
    games: &[Game],
    running: &[Process],
    front: u32,
    now: Option<&str>,
    path: impl Fn(u32) -> Option<String>,
) -> Option<String> {
    let profile = |p: &Process| {
        let mut fit = games.iter().filter(|g| same(file_of(&g.exe), &p.file));
        let first = fit.clone().next()?;
        // Одинаковые имена бывают у разных игр, тогда решает папка.
        if fit.clone().nth(1).is_none() {
            return Some(first);
        }
        let real = path(p.id);
        fit.find(|g| real.as_ref().is_some_and(|r| same(r, &g.exe))).or(Some(first))
    };
    let found: Vec<(u32, &Game)> = running.iter().filter_map(|p| Some((p.id, profile(p)?))).collect();
    let by = |ok: &dyn Fn(&(u32, &Game)) -> bool| found.iter().find(|x| ok(x)).map(|x| x.1.exe.clone());
    by(&|x| x.0 == front).or_else(|| by(&|x| Some(x.1.exe.as_str()) == now)).or_else(|| by(&|_| true))
}

/// Открытые окна, по одному на программу.
pub fn open_windows() -> Vec<Open> {
    unsafe extern "system" fn add(window: HWND, out: LPARAM) -> i32 {
        let out = &mut *(out as *mut Vec<(HWND, String)>);
        let (mut name, mut cloaked) = ([0u16; 256], 0u32);
        let n = GetWindowTextW(window, name.as_mut_ptr(), name.len() as i32);
        DwmGetWindowAttribute(window, DWMWA_CLOAKED as u32, (&mut cloaked as *mut u32).cast(), 4);
        let tool = GetWindowLongW(window, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW != 0;
        if n > 0 && IsWindowVisible(window) != 0 && cloaked == 0 && !tool && GetWindow(window, GW_OWNER).is_null() {
            out.push((window, text(&name)));
        }
        1
    }
    let mut all: Vec<(HWND, String)> = Vec::new();
    unsafe { EnumWindows(Some(add), &mut all as *mut _ as LPARAM) };
    let mut out: Vec<Open> = Vec::new();
    for (window, title) in all {
        let id = owner(window);
        let Some(exe) = path_of(id).filter(|_| id != std::process::id()) else { continue };
        // Другая копия этой же программы тоже не игра.
        let me = same(file_of(&exe), "stickmorph.exe");
        let known = me || SYSTEM.iter().any(|s| same(s, file_of(&exe))) || out.iter().any(|o| same(&o.exe, &exe));
        if !known {
            out.push(Open { name: name_of(&exe, Some(&title)), exe });
        }
    }
    out
}

/// Как назвать профиль: папка игры в Steam, заголовок окна или имя файла.
pub fn name_of(exe: &str, title: Option<&str>) -> String {
    let parts: Vec<&str> = exe.split(['\\', '/']).collect();
    let steam = parts.windows(3).find(|w| same(w[0], "steamapps") && same(w[1], "common")).map(|w| w[2]);
    let stem = Path::new(file_of(exe)).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let name = steam.or(title.map(str::trim).filter(|t| !t.is_empty())).unwrap_or(&stem);
    name.chars().take(LONGEST_NAME).collect()
}

/// Спрашивает файл обычным окном Windows: какой открыть или, если дано имя `save`, куда сохранить.
/// Ждёт ответа, поэтому звать из своего потока.
pub fn ask_file(window: isize, filter: &str, pattern: &str, save: Option<&str>) -> Option<String> {
    let filter: Vec<u16> = format!("{filter}\0{pattern}\0\0").encode_utf16().collect();
    let kind: Vec<u16> = pattern.trim_start_matches("*.").encode_utf16().chain([0]).collect();
    let mut file = [0u16; 1024];
    // Последний ноль остаётся на месте.
    for (to, from) in file[..1023].iter_mut().zip(save.unwrap_or_default().encode_utf16()) {
        *to = from;
    }
    unsafe {
        let mut ask: OPENFILENAMEW = std::mem::zeroed();
        ask.lStructSize = size_of::<OPENFILENAMEW>() as u32;
        ask.hwndOwner = if window == 0 { null_mut() } else { window as HWND };
        ask.lpstrFilter = filter.as_ptr();
        ask.lpstrFile = file.as_mut_ptr();
        ask.nMaxFile = file.len() as u32;
        // Без OFN_NOCHANGEDIR окно сменило бы текущую папку всей программы.
        ask.Flags = OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_HIDEREADONLY;
        ask.lpstrDefExt = kind.as_ptr();
        let ok = if save.is_some() {
            ask.Flags |= OFN_OVERWRITEPROMPT;
            GetSaveFileNameW(&mut ask)
        } else {
            ask.Flags |= OFN_FILEMUSTEXIST;
            GetOpenFileNameW(&mut ask)
        };
        (ok != 0).then(|| text(&file))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Tune;

    fn game(exe: &str) -> Game {
        Game { name: String::new(), exe: exe.into(), set: Tune::default() }
    }

    fn run(id: u32, file: &str) -> Process {
        Process { id, file: file.into() }
    }

    #[test]
    fn running_game_is_found_and_kept() {
        let (a, b) = (r"D:\A\a.exe", r"D:\B\b.exe");
        let games = [game(a), game(b)];
        let pick = |all: &[Process], front, now| choose(&games, all, front, now, |_| None);
        assert_eq!(pick(&[run(1, "steam.exe")], 1, Some(a)), None);
        // Запустилась, но окно ещё не впереди.
        assert_eq!(pick(&[run(1, "steam.exe"), run(2, "B.EXE")], 1, None).as_deref(), Some(b));
        // Обе открыты: та, что впереди, а со свёрнутыми — прежняя.
        let both = [run(1, "a.exe"), run(2, "b.exe"), run(3, "chrome.exe")];
        assert_eq!(pick(&both, 2, Some(a)).as_deref(), Some(b));
        assert_eq!(pick(&both, 3, Some(b)).as_deref(), Some(b));
        assert_eq!(pick(&both, 3, None).as_deref(), Some(a));
    }

    #[test]
    fn same_file_name_is_told_by_folder() {
        let games = [game(r"D:\One\game.exe"), game(r"D:\Two\game.exe")];
        let pick = |real: Option<&str>| choose(&games, &[run(7, "game.exe")], 7, None, |_| real.map(str::to_string));
        assert_eq!(pick(Some(r"d:\two\Game.exe")).as_deref(), Some(r"D:\Two\game.exe"));
        // Путь закрыт защитой игры: берём первый.
        assert_eq!(pick(None).as_deref(), Some(r"D:\One\game.exe"));
    }

    #[test]
    fn names_are_readable() {
        assert_eq!(name_of(r"D:\Steam\steamapps\common\Hades II\Ship\Hades2.exe", Some("x")), "Hades II");
        assert_eq!(name_of(r"D:\Games\game.exe", Some(" Моя игра ")), "Моя игра");
        assert_eq!(name_of(r"D:\Games\witcher3.exe", None), "witcher3");
        assert_eq!(name_of(r"D:\g.exe", Some(&"я".repeat(90))).chars().count(), LONGEST_NAME);
    }

    #[test]
    fn this_process_is_listed_with_its_path() {
        let me = std::env::current_exe().unwrap().to_string_lossy().into_owned();
        assert!(processes().iter().any(|p| p.id == std::process::id() && same(&p.file, file_of(&me))));
        assert!(same(&path_of(std::process::id()).unwrap(), &me));
        let games = [game(&me)];
        assert_eq!(active(&games, None), Some(me));
        open_windows();
    }
}
