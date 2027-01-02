//! Установка драйверов из окна программы: usbip-win2 (виртуальный геймпад) и HidHide.
//!
//! Файлы скачиваются со страниц авторов на GitHub. Версия и контрольная сумма записаны здесь, поэтому
//! запустится только тот установщик, с которым программу проверяли. Права администратора нужны
//! установщику, а не программе: Windows спрашивает о них сама. Уже установленное не меняется.

use crate::lang::{tr, trf};
use crate::log::log;
use crate::run::lock;
use crate::{hid, hidhide, update, usbip};
use anyhow::{bail, Result};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::Read;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Usbip,
    HidHide,
}

struct Package {
    file: &'static str,
    url: &'static str,
    size: u64,
    sha256: &'static str,
    /// Без вопросов и без перезагрузки: о ней решает пользователь.
    args: &'static str,
}

impl Part {
    pub const ALL: [Part; 2] = [Part::Usbip, Part::HidHide];

    pub fn name(self) -> &'static str {
        match self {
            Part::Usbip => "USBip 0.9.8.1",
            Part::HidHide => "HidHide 1.5.230",
        }
    }

    /// Название без версии.
    pub fn short(self) -> &'static str {
        self.name().split(' ').next().unwrap_or_default()
    }

    fn package(self) -> Package {
        match self {
            // Только драйвер и usbip.exe, без окна, отладочных файлов и набора разработчика.
            Part::Usbip => Package {
                file: "USBip-0.9.8.1-x64.exe",
                url: "https://github.com/vadimgrn/usbip-win2/releases/download/v.0.9.8.1/USBip-0.9.8.1-x64.exe",
                size: 26_083_632,
                sha256: "38cad6d4432b52d5bb9409d9ad03b72fdffc4ada4cd3a48fbeca1a2752a8518a",
                args: "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP- /COMPONENTS=\"main,client\" /TASKS=\"vcredist\"",
            },
            // На GitHub суммы нет, эта взята из каталога Microsoft winget.
            Part::HidHide => Package {
                file: "HidHide_1.5.230_x64.exe",
                url: "https://github.com/nefarius/HidHide/releases/download/v1.5.230.0/HidHide_1.5.230_x64.exe",
                size: 8_078_016,
                sha256: "f4bbbcb82e6258641b887c74bc81c4c5f66e4aa811808dfc304347687b7605f6",
                args: "/exenoui /qn /norestart",
            },
        }
    }

    fn installed(self) -> bool {
        match self {
            Part::Usbip => usbip::installed(),
            Part::HidHide => hidhide::dir().is_ok(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Step {
    #[default]
    Idle,
    /// Скачано процентов.
    Downloading(u8),
    /// Windows спрашивает разрешение или установщик уже работает.
    Installing,
    /// Установлено только что: драйверу нужна перезагрузка.
    Done,
    Failed(String),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub installed: bool,
    pub step: Step,
}

impl Item {
    pub fn busy(&self) -> bool {
        matches!(self.step, Step::Downloading(_) | Step::Installing)
    }
}

/// Состояние обоих драйверов в порядке `Part::ALL`.
pub type Items = [Item; 2];

/// Скрытие геймпада от игр.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Hiding {
    /// Ещё не узнали.
    #[default]
    Unknown,
    /// Как сейчас; `fresh` — только что переключили.
    Known {
        on: bool,
        fresh: bool,
    },
    Busy(bool),
    Failed(String),
}

#[derive(Default)]
pub struct Setup {
    items: Mutex<Items>,
    hiding: Mutex<Hiding>,
}

impl Setup {
    pub fn new() -> Arc<Self> {
        let me = Arc::new(Self::default());
        me.refresh();
        me
    }

    #[cfg(feature = "demo")]
    pub fn demo(items: Items, hiding: Hiding) -> Arc<Self> {
        Arc::new(Self { items: Mutex::new(items), hiding: Mutex::new(hiding) })
    }

    pub fn items(&self) -> Items {
        lock(&self.items).clone()
    }

    pub fn hiding(&self) -> Hiding {
        lock(&self.hiding).clone()
    }

    /// Узнаёт у HidHide, скрыт ли геймпад.
    pub fn look_at_hiding(self: &Arc<Self>) {
        self.ask_hidhide(None);
    }

    /// Прячет подключённые геймпады от игр или показывает снова.
    pub fn set_hiding(self: &Arc<Self>, on: bool) {
        self.ask_hidhide(Some(on));
    }

    fn ask_hidhide(self: &Arc<Self>, change: Option<bool>) {
        // Снимки окна не должны менять настоящий HidHide.
        #[cfg(feature = "demo")]
        if let Some(on) = change {
            *lock(&self.hiding) = Hiding::Known { on, fresh: true };
            return;
        }
        {
            let mut h = lock(&self.hiding);
            if matches!(*h, Hiding::Busy(_)) {
                return;
            }
            if let Some(on) = change {
                *h = Hiding::Busy(on);
            }
        }
        let me = self.clone();
        std::thread::spawn(move || {
            let result = match change {
                None => hidhide::hides(&hid::connected()).map(|on| Hiding::Known { on, fresh: false }),
                Some(on) => if on { hidhide::hide(&hid::connected()) } else { hidhide::show() }
                    .map(|()| Hiding::Known { on, fresh: true }),
            };
            match (&result, change) {
                (Err(e), _) => log(&format!("HidHide: {e:#}")),
                (_, Some(on)) => log(if on {
                    "геймпад скрыт от игр"
                } else {
                    "геймпад снова виден играм"
                }),
                _ => {}
            }
            let mut h = lock(&me.hiding);
            // Пока узнавали состояние, его могли начать менять.
            if change.is_some() || !matches!(*h, Hiding::Busy(_)) {
                *h = result.unwrap_or_else(|e| Hiding::Failed(format!("{e:#}")));
            }
        });
    }

    /// Драйвер могли поставить или удалить без нас.
    pub fn refresh(&self) {
        let now = Part::ALL.map(Part::installed);
        let mut items = lock(&self.items);
        for (item, now) in items.iter_mut().zip(now) {
            item.installed = now;
            // Удалили сразу после установки или, наоборот, поставили сами после неудачи.
            if (item.step == Step::Done && !now) || (matches!(item.step, Step::Failed(_)) && now) {
                item.step = Step::Idle;
            }
        }
    }

    fn step(&self, part: Part, step: Step) {
        lock(&self.items)[part as usize].step = step;
    }

    /// Скачивает, проверяет и запускает установщик. `window` — окно, поверх которого Windows
    /// спросит разрешение. Два установщика сразу не запускаются.
    pub fn install_async(self: &Arc<Self>, part: Part, window: isize) {
        {
            let mut items = lock(&self.items);
            if items[part as usize].installed || items.iter().any(Item::busy) {
                return;
            }
            items[part as usize].step = Step::Downloading(0);
        }
        let me = self.clone();
        std::thread::spawn(move || {
            let result = me.install(part, window);
            me.refresh();
            match result {
                Ok(()) => {
                    log(&format!("установка: {} готов", part.name()));
                    me.step(part, Step::Done);
                }
                Err(e) => {
                    log(&format!("установка: {}: {e:#}", part.name()));
                    me.step(part, Step::Failed(format!("{e:#}")));
                }
            }
        });
    }

    fn install(&self, part: Part, window: isize) -> Result<()> {
        let p = part.package();
        let path = temp(p.file)?;
        let result = (|| {
            download(&p, &path, |percent| self.step(part, Step::Downloading(percent)))?;
            // Пока файл открыт, его нельзя изменить или подменить: запустится именно проверенный.
            let _guard = verify(&path, &p)?;
            self.step(part, Step::Installing);
            log(&format!("установка: запускаю {}", p.file));
            finished(launch(&path, p.args, "runas", window)?)?;
            if !part.installed() {
                bail!(tr("установщик закончил, но драйвер не появился"));
            }
            Ok(())
        })();
        let _ = std::fs::remove_file(&path);
        result
    }
}

fn temp(file: &str) -> Result<PathBuf> {
    let dir = std::env::temp_dir().join("Stickmorph");
    std::fs::create_dir_all(&dir)?;
    Ok(dir.join(file))
}

fn download(p: &Package, to: &Path, mut progress: impl FnMut(u8)) -> Result<()> {
    let _ = std::fs::remove_file(to);
    let (url, dest) = (p.url.to_string(), to.to_string_lossy().to_string());
    let job = std::thread::spawn(move || update::curl(&["-o", &dest, &url], Duration::from_secs(900)));
    while !job.is_finished() {
        std::thread::sleep(Duration::from_millis(150));
        let have = std::fs::metadata(to).map_or(0, |m| m.len());
        progress((have * 100 / p.size).min(100) as u8);
    }
    if let Err(e) = job.join().unwrap_or_else(|_| bail!("curl")) {
        log(&format!("установка: {e:#}"));
        bail!(tr("не удалось скачать, проверьте интернет"));
    }
    Ok(())
}

/// Сверяет размер и контрольную сумму. Возвращённый файл закрыт для записи и удаления другими.
fn verify(path: &Path, p: &Package) -> Result<File> {
    const FILE_SHARE_READ: u32 = 1;
    let mut file = File::options().read(true).share_mode(FILE_SHARE_READ).open(path)?;
    let mut data = Vec::new();
    file.read_to_end(&mut data)?;
    if data.len() as u64 != p.size {
        bail!(tr("файл скачался не полностью"));
    }
    if format!("{:x}", Sha256::digest(&data)) != p.sha256 {
        bail!(tr("контрольная сумма не совпала"));
    }
    Ok(file)
}

/// Запускает программу и ждёт её завершения. `verb` «runas» просит права администратора.
fn launch(exe: &Path, args: &str, verb: &str, window: isize) -> Result<u32> {
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_CANCELLED};
    use windows_sys::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE};
    use windows_sys::Win32::UI::Shell::{
        ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
    };
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (file, args, verb) = (wide(&exe.to_string_lossy()), wide(args), wide(verb));
    unsafe {
        let com = CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32) >= 0;
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
        info.hwnd = window as _;
        info.lpVerb = verb.as_ptr();
        info.lpFile = file.as_ptr();
        info.lpParameters = args.as_ptr();
        let ok = ShellExecuteExW(&mut info) != 0;
        let error = GetLastError();
        if com {
            CoUninitialize();
        }
        if !ok || info.hProcess.is_null() {
            if error == ERROR_CANCELLED {
                bail!(tr("Windows не получила разрешение на установку"));
            }
            bail!(trf("установщик не запустился, код {}", &[&error]));
        }
        let mut code = 0;
        WaitForSingleObject(info.hProcess, INFINITE);
        GetExitCodeProcess(info.hProcess, &mut code);
        CloseHandle(info.hProcess);
        Ok(code)
    }
}

/// Что означает код завершения установщика.
fn finished(code: u32) -> Result<()> {
    match code {
        // 3010 и 1641: установлено, нужна перезагрузка.
        0 | 3010 | 1641 => Ok(()),
        1618 => bail!(tr("Windows сейчас устанавливает другую программу, попробуйте позже")),
        _ => bail!(trf("установщик сообщил об ошибке, код {}", &[&code])),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, data: &[u8]) -> PathBuf {
        let path = std::env::temp_dir().join(format!("stickmorph-setup-{}-{name}", std::process::id()));
        std::fs::write(&path, data).unwrap();
        path
    }

    #[test]
    fn packages_are_pinned() {
        for part in Part::ALL {
            let p = part.package();
            assert!(p.url.starts_with("https://github.com/") && p.url.ends_with(p.file));
            assert!(p.sha256.len() == 64 && p.sha256.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')));
            // Компьютер нельзя перезагружать без спроса.
            assert!(p.args.to_lowercase().contains("/norestart"));
            let version = part.name().split(' ').nth(1).unwrap();
            assert!(p.file.contains(version), "{version}");
        }
    }

    #[test]
    fn only_the_right_file_passes_and_it_cannot_be_replaced() {
        let path = file("a.exe", b"installer");
        let sha: &'static str = Box::leak(format!("{:x}", Sha256::digest(b"installer")).into_boxed_str());
        let good = Package { file: "", url: "", size: 9, sha256: sha, args: "" };
        assert!(verify(&path, &Package { size: 8, ..good }).is_err());
        let good = Package { file: "", url: "", size: 9, sha256: sha, args: "" };
        {
            let _guard = verify(&path, &good).unwrap();
            assert!(std::fs::write(&path, b"malicious").is_err());
            assert!(std::fs::remove_file(&path).is_err());
            assert!(std::fs::rename(&path, path.with_extension("old")).is_err());
        }
        std::fs::write(&path, b"malicious").unwrap();
        assert!(verify(&path, &good).is_err());
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn exit_codes() {
        for ok in [0, 3010, 1641] {
            assert!(finished(ok).is_ok());
        }
        for bad in [1, 2, 5, 1602, 1603, 1618] {
            assert!(finished(bad).is_err());
        }
    }

    /// Тот же путь запуска, но без прав администратора; проверенный файл при этом открыт.
    #[test]
    fn launches_a_guarded_file_and_reads_its_code() {
        let data = std::fs::read(r"C:\Windows\System32\cmd.exe").unwrap();
        let path = file("cmd.exe", &data);
        let sha: &'static str = Box::leak(format!("{:x}", Sha256::digest(&data)).into_boxed_str());
        let p = Package { file: "", url: "", size: data.len() as u64, sha256: sha, args: "" };
        {
            let _guard = verify(&path, &p).unwrap();
            assert_eq!(launch(&path, "/c exit 3010", "open", 0).unwrap(), 3010);
        }
        assert!(launch(&path.with_extension("missing.exe"), "", "open", 0).is_err());
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn installed_driver_is_left_alone_and_one_at_a_time() {
        let s = Arc::new(Setup::default());
        lock(&s.items)[0].installed = true;
        s.install_async(Part::Usbip, 0);
        assert_eq!(s.items()[0].step, Step::Idle);
        s.step(Part::Usbip, Step::Installing);
        s.install_async(Part::HidHide, 0);
        assert_eq!(s.items()[1].step, Step::Idle);
    }

    /// Скачивает настоящие установщики (34 МБ), но не запускает: `cargo test --lib -- --ignored genuine`.
    #[test]
    #[ignore]
    fn downloads_are_genuine() {
        std::thread::scope(|s| {
            for part in Part::ALL {
                s.spawn(move || {
                    let p = part.package();
                    let path = file(p.file, b"");
                    let mut seen = Vec::new();
                    download(&p, &path, |x| seen.push(x)).unwrap();
                    verify(&path, &p).unwrap();
                    assert!(seen.is_sorted(), "{seen:?}");
                    println!("{}: {} замеров хода, файл {}", part.name(), seen.len(), path.display());
                });
            }
        });
    }
}
