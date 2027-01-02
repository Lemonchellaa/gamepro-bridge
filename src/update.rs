//! Обновления по воздуху из релизов GitHub.
//!
//! Релизы скачивает системный curl без входа в GitHub. Если репозиторий закрыт, помогает установленный
//! GitHub CLI (`gh`), в котором пользователь уже вошёл: ключ доступа программа не видит и не хранит.
//!
//! Замену выполняет сам скачанный файл с ключом `--install`: ждёт выхода старой версии, ставит себя
//! на её место и запускает. Если новая версия сразу падает, возвращает прежнюю.

use crate::lang::{tr, trf, Lang};
use crate::log::log;
use crate::run::{lock, run};
use anyhow::{bail, Context, Result};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const REPO: &str = "Lemonchellaa/stickmorph";
/// Имена файла в релизе. Второе — прежнее: по нему обновления находят версии до 0.9.0,
/// поэтому выпуск прикладывает одну и ту же сборку под обоими именами.
const ASSETS: [&str; 2] = ["Stickmorph.exe", "GameProBridge.exe"];
/// Локальный релиз для проверки обновления, задаётся только при сборке.
const TEST_RELEASE: Option<&str> = option_env!("STICKMORPH_RELEASE");
const FIRST_CHECK: Duration = Duration::from_secs(20);
const CHECK_EVERY: Duration = Duration::from_secs(6 * 3600);
/// Сколько новая версия должна проработать, чтобы считаться исправной.
const TRIAL: Duration = Duration::from_secs(8);

pub const INSTALL_ARG: &str = "--install";
pub const UPDATED_ARG: &str = "--updated";
pub const FAILED_ARG: &str = "--update-failed";

/// Версию можно подменить при сборке (STICKMORPH_VERSION), чтобы проверить обновление на настоящем релизе.
pub fn version() -> &'static str {
    option_env!("STICKMORPH_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"))
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Release {
    pub version: String,
    pub notes: String,
    tag: String,
    asset: String,
    url: String,
    size: u64,
    sha256: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Phase {
    #[default]
    Idle,
    /// Программу поставил winget, он же её и обновляет.
    Winget,
    Checking,
    UpToDate,
    Available(Release),
    Downloading(Release),
    /// Скачано и проверено, программа закрывается для замены.
    Restarting,
    /// Текст ошибки и релиз, если не удалась именно установка.
    Failed(String, Option<Release>),
}

fn parse_version(s: &str) -> Option<[u32; 3]> {
    let mut parts = s.trim().trim_start_matches('v').split('.').map(|p| p.parse().ok());
    let v = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(v)
}

fn is_newer(candidate: &str, current: &str) -> bool {
    matches!((parse_version(candidate), parse_version(current)), (Some(a), Some(b)) if a > b)
}

fn parse_release(json: &str) -> Result<Release> {
    #[derive(Deserialize)]
    struct Asset {
        name: String,
        browser_download_url: String,
        size: u64,
        digest: Option<String>,
    }
    #[derive(Deserialize)]
    struct Gh {
        tag_name: String,
        body: Option<String>,
        assets: Vec<Asset>,
    }
    let r: Gh = serde_json::from_str(json).context(tr("непонятный ответ GitHub"))?;
    let a = ASSETS.iter().find_map(|n| r.assets.iter().find(|a| a.name == *n)).context(tr("в релизе нет программы"))?;
    // Без контрольной суммы не ставим: проверить скачанное было бы нечем.
    let sha256 =
        a.digest.as_deref().and_then(|d| d.strip_prefix("sha256:")).context(tr("у релиза нет контрольной суммы"))?;
    Ok(Release {
        version: r.tag_name.trim_start_matches('v').to_string(),
        notes: r.body.unwrap_or_default().replace("\r\n", "\n"),
        sha256: sha256.to_ascii_lowercase(),
        tag: r.tag_name,
        asset: a.name.clone(),
        url: a.browser_download_url.clone(),
        size: a.size,
    })
}

fn gh() -> Option<PathBuf> {
    let fixed = std::env::var_os("ProgramFiles").map(|p| PathBuf::from(p).join(r"GitHub CLI\gh.exe"));
    let path = std::env::var_os("PATH").unwrap_or_default();
    fixed.into_iter().chain(std::env::split_paths(&path).map(|p| p.join("gh.exe"))).find(|p| p.is_file())
}

pub fn curl(args: &[&str], timeout: Duration) -> Result<String> {
    let exe = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into()))
        .join(r"System32\curl.exe");
    let mut all =
        vec!["-fsSL", "--proto", if TEST_RELEASE.is_some() { "=file" } else { "=https" }, "--connect-timeout", "15"];
    all.extend(args);
    run(&exe, &all, timeout)
}

/// Сначала анонимно, затем через `gh`; в журнал попадают обе причины отказа.
fn either(via_curl: impl Fn() -> Result<String>, via_gh: impl Fn(&Path) -> Result<String>) -> Result<String> {
    via_curl().or_else(|first| {
        let second = match gh() {
            Some(exe) => match via_gh(&exe) {
                Ok(s) => return Ok(s),
                Err(e) => format!("{e:#}"),
            },
            None => "GitHub CLI не установлен".into(),
        };
        log(&format!("обновления: {first:#}; {second}"));
        bail!(tr("GitHub недоступен или нет доступа к релизам"))
    })
}

fn latest() -> Result<Release> {
    let t = Duration::from_secs(40);
    let api = format!("repos/{REPO}/releases/latest");
    let url = TEST_RELEASE.map_or_else(|| format!("https://api.github.com/{api}"), String::from);
    let json = either(|| curl(&[&url], t), |exe| run(exe, &["api", &api], t))?;
    parse_release(&json)
}

fn verify(file: &Path, r: &Release) -> Result<()> {
    let data = std::fs::read(file)?;
    if data.len() as u64 != r.size {
        bail!(tr("файл скачался не полностью"));
    }
    if !data.starts_with(b"MZ") {
        bail!(tr("скачанный файл не программа"));
    }
    if format!("{:x}", Sha256::digest(&data)) != r.sha256 {
        bail!(tr("контрольная сумма не совпала"));
    }
    Ok(())
}

fn download(r: &Release, to: &Path) -> Result<()> {
    let dest = to.to_string_lossy().to_string();
    let t = Duration::from_secs(600);
    either(
        || curl(&["-o", &dest, &r.url], t),
        |exe| run(exe, &["release", "download", &r.tag, "-R", REPO, "-p", &r.asset, "-O", &dest, "--clobber"], t),
    )?;
    verify(to, r).inspect_err(|_| {
        let _ = std::fs::remove_file(to);
    })
}

/// Копия из папки пакетов winget. Самому её менять нельзя: winget сверяет файл с каталогом
/// и откажется обновлять или удалять изменённый.
fn from_winget(exe: &Path) -> bool {
    let parts: Vec<String> = exe.iter().map(|p| p.to_string_lossy().to_lowercase()).collect();
    parts.windows(2).any(|w| w[0] == "winget" && w[1] == "packages")
}

fn new_path(exe: &Path) -> PathBuf {
    exe.with_extension("new.exe")
}

/// Настоящая программа, если запустили скачанную для обновления копию. Копию потом удаляют,
/// поэтому ни ярлык, ни автозапуск не должны вести на неё.
pub fn real_program(exe: &Path) -> Option<PathBuf> {
    const END: &str = ".new.exe";
    let name = exe.file_name()?.to_string_lossy().into_owned();
    let (stem, end) = name.split_at_checked(name.len().checked_sub(END.len())?)?;
    let real = exe.with_file_name(format!("{stem}.exe"));
    (end.eq_ignore_ascii_case(END) && real.is_file()).then_some(real)
}

fn old_path(exe: &Path) -> PathBuf {
    exe.with_extension("old.exe")
}

#[derive(Default)]
pub struct Updater {
    phase: Mutex<Phase>,
}

impl Updater {
    #[cfg(feature = "demo")]
    pub fn demo(phase: Phase) -> Arc<Self> {
        Arc::new(Self { phase: Mutex::new(phase) })
    }

    /// Проверяет вскоре после запуска и дальше раз в 6 часов. Сам ничего не устанавливает.
    pub fn start() -> Arc<Self> {
        let me = Arc::new(Self::default());
        if crate::run::my_exe().is_ok_and(|exe| from_winget(&exe)) {
            *lock(&me.phase) = Phase::Winget;
            return me;
        }
        let u = me.clone();
        std::thread::spawn(move || {
            std::thread::sleep(FIRST_CHECK);
            if let Ok(exe) = crate::run::my_exe() {
                // К этому времени программа, которая ставила обновление, уже закончила.
                // Но если уже ставится следующее, его файлы не трогаем.
                let phase = lock(&u.phase);
                if !matches!(*phase, Phase::Downloading(_) | Phase::Restarting) {
                    let _ = std::fs::remove_file(new_path(&exe));
                    let _ = std::fs::remove_file(old_path(&exe));
                }
            }
            loop {
                u.check(false);
                std::thread::sleep(CHECK_EVERY);
            }
        });
        me
    }

    pub fn phase(&self) -> Phase {
        lock(&self.phase).clone()
    }

    /// Доступный релиз, пока его не начали ставить.
    pub fn available(&self) -> Option<Release> {
        match self.phase() {
            Phase::Available(r) | Phase::Failed(_, Some(r)) => Some(r),
            _ => None,
        }
    }

    pub fn check_async(self: &Arc<Self>) {
        let me = self.clone();
        std::thread::spawn(move || me.check(true));
    }

    fn check(&self, manual: bool) {
        let before = {
            let mut p = lock(&self.phase);
            if matches!(*p, Phase::Winget | Phase::Checking | Phase::Downloading(_) | Phase::Restarting) {
                return;
            }
            let before = p.clone();
            // Фоновая проверка не убирает с экрана уже найденное обновление.
            if manual || !matches!(before, Phase::Available(_) | Phase::Failed(_, Some(_))) {
                *p = Phase::Checking;
            }
            before
        };
        self.checked(latest(), manual, before);
    }

    fn checked(&self, found: Result<Release>, manual: bool, before: Phase) {
        let next = match found {
            Ok(r) if is_newer(&r.version, version()) => {
                log(&format!("обновления: доступна версия {}", r.version));
                Phase::Available(r)
            }
            Ok(_) => Phase::UpToDate,
            Err(e) if manual => Phase::Failed(format!("{e:#}"), None),
            // Фоновая неудача (например, нет сети) не должна прятать уже найденное обновление.
            Err(_) => before,
        };
        let mut p = lock(&self.phase);
        // Пока проверяли, обновление могли начать ставить.
        if !matches!(*p, Phase::Downloading(_) | Phase::Restarting) {
            *p = next;
        }
    }

    /// Скачивает и проверяет обновление, затем зовёт `quit`: замена начнётся, когда программа выйдет.
    pub fn install_async(self: &Arc<Self>, in_tray: bool, quit: impl FnOnce() + Send + 'static) {
        let r = {
            let mut p = lock(&self.phase);
            let (Phase::Available(r) | Phase::Failed(_, Some(r))) = &*p else {
                return;
            };
            let r = r.clone();
            *p = Phase::Downloading(r.clone());
            r
        };
        let me = self.clone();
        std::thread::spawn(move || {
            let go = || -> Result<()> {
                let exe = crate::run::my_exe()?;
                let new = new_path(&exe);
                download(&r, &new)?;
                let mut cmd = Command::new(&new);
                cmd.arg(INSTALL_ARG).arg(std::process::id().to_string()).arg(&exe);
                if in_tray {
                    cmd.arg("--tray");
                }
                let mut child = cmd.spawn().context(tr("новая версия не запускается"))?;
                std::thread::sleep(Duration::from_millis(700));
                if child.try_wait()?.is_some() {
                    bail!(tr("новая версия не запускается"));
                }
                Ok(())
            };
            match go() {
                Ok(()) => {
                    log(&format!("обновления: ставлю {} вместо {}", r.version, version()));
                    *lock(&me.phase) = Phase::Restarting;
                    quit();
                }
                Err(e) => {
                    log(&format!("обновления: не установлено: {e:#}"));
                    *lock(&me.phase) =
                        Phase::Failed(trf("Обновление не установилось: {}", &[&format!("{e:#}")]), Some(r));
                }
            }
        });
    }
}

/// Ждёт завершения процесса; `false`, если он не вышел за отведённое время.
fn wait_exit(pid: u32, timeout: Duration) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};
    unsafe {
        let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if h.is_null() {
            return true;
        }
        let done = WaitForSingleObject(h, timeout.as_millis() as u32) == WAIT_OBJECT_0;
        CloseHandle(h);
        done
    }
}

/// Антивирус и сама Windows могут ненадолго удерживать файл.
fn retry<T>(mut f: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    let start = Instant::now();
    loop {
        match f() {
            Err(_) if start.elapsed() < Duration::from_secs(5) => std::thread::sleep(Duration::from_millis(200)),
            r => return r,
        }
    }
}

/// Ставит `new` на место `target`, прежняя версия остаётся в `*.old.exe`. При ошибке всё как было.
fn swap(new: &Path, target: &Path) -> Result<()> {
    let old = old_path(target);
    let _ = std::fs::remove_file(&old);
    retry(|| std::fs::rename(target, &old)).context("не удалось убрать прежнюю версию")?;
    if let Err(e) = retry(|| std::fs::copy(new, target)) {
        let _ = std::fs::remove_file(target);
        retry(|| std::fs::rename(&old, target)).context("не удалось вернуть прежнюю версию")?;
        return Err(e).context("не удалось записать новую версию");
    }
    Ok(())
}

fn rollback(target: &Path) -> Result<()> {
    retry(|| std::fs::remove_file(target))?;
    retry(|| std::fs::rename(old_path(target), target))?;
    Ok(())
}

/// Режим `--install <pid> <файл> [--tray]`: выполняется скачанной копией.
pub fn install_main(args: &[String]) {
    let (Some(pid), Some(target)) = (args.first().and_then(|p| p.parse().ok()), args.get(1).map(PathBuf::from)) else {
        return;
    };
    let extra: Vec<&String> = args[2..].iter().collect();
    if !wait_exit(pid, Duration::from_secs(40)) {
        log("обновления: прежняя версия не закрылась, замена отменена");
        return;
    }
    let start = |flag: &str| Command::new(&target).arg(flag).args(&extra).spawn();
    let result = (|| -> Result<()> {
        swap(&crate::run::my_exe()?, &target)?;
        let mut child = match start(UPDATED_ARG) {
            Ok(c) => c,
            Err(e) => {
                rollback(&target)?;
                return Err(e.into());
            }
        };
        let t = Instant::now();
        while t.elapsed() < TRIAL {
            if let Some(code) = child.try_wait()? {
                if code.success() {
                    break; // пользователь сам закрыл программу
                }
                rollback(&target)?;
                bail!("новая версия упала ({code}), возвращена прежняя");
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        Ok(())
    })();
    match result {
        Ok(()) => log(&format!("обновления: версия {} установлена", version())),
        Err(e) => {
            log(&format!("обновления: {e:#}"));
            let _ = start(FAILED_ARG);
        }
    }
}

/// Описание версии на нужном языке: части начинаются заголовками «# Русский», «# Українська», «# English».
/// Если такой части нет, берётся первая; описание без частей возвращается целиком.
pub fn notes_in(md: &str, lang: Lang) -> String {
    let mut parts: Vec<(Lang, String)> = Vec::new();
    for line in md.lines() {
        let head = line.strip_prefix('#').map(|l| l.trim_start_matches('#').trim());
        match (Lang::ALL.iter().find(|x| head == Some(x.1)), parts.last_mut()) {
            (Some(x), _) => parts.push((x.0, String::new())),
            (None, Some(p)) => p.1 += &format!("{line}\n"),
            _ => {}
        }
    }
    let part = parts.iter().find(|p| p.0 == lang).or(parts.first());
    part.map_or(md, |p| &p.1).to_string()
}

/// Текст релиза без разметки Markdown.
pub fn plain_notes(md: &str) -> String {
    md.lines()
        .map(|l| {
            let l = l.trim_end().replace("**", "").replace('`', "");
            match l.strip_prefix("- ").or_else(|| l.strip_prefix("* ")) {
                Some(x) => format!("• {x}"),
                None => l.trim_start_matches('#').trim_start().to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json(digest: &str) -> String {
        format!(
            r##"{{"tag_name":"v0.3.0","body":"# Новое\r\n- **Раз**","assets":[
            {{"name":"other.zip","browser_download_url":"x","size":1,"digest":null}},
            {{"name":"Stickmorph.exe","browser_download_url":"https://e/x.exe","size":5,"digest":{digest}}}]}}"##
        )
    }

    #[test]
    fn winget_copy_is_recognized() {
        let pkg =
            r"Microsoft\WinGet\Packages\Lemonchellaa.Stickmorph_Microsoft.Winget.Source_8wekyb3d8bbwe\Stickmorph.exe";
        assert!(from_winget(&Path::new(r"C:\Users\a\AppData\Local").join(pkg)));
        assert!(from_winget(Path::new(r"C:\Program Files\winget\packages\x\Stickmorph.exe")));
        assert!(!from_winget(Path::new(r"D:\Packages\Stickmorph.exe")));
        assert!(!from_winget(Path::new(r"D:\WinGet\Stickmorph.exe")));
        let u = Updater { phase: Mutex::new(Phase::Winget) };
        u.check(true);
        assert_eq!(u.phase(), Phase::Winget);
    }

    #[test]
    fn check_does_not_interrupt_installation() {
        let r = Release { version: "99.0.0".into(), ..Default::default() };
        let u = Updater { phase: Mutex::new(Phase::Downloading(r.clone())) };
        u.checked(Ok(r.clone()), false, Phase::Available(r.clone()));
        assert_eq!(u.phase(), Phase::Downloading(r.clone()));
        *lock(&u.phase) = Phase::Checking;
        u.checked(Err(anyhow::anyhow!("нет сети")), false, Phase::Available(r.clone()));
        assert_eq!(u.phase(), Phase::Available(r));
    }

    #[test]
    fn versions() {
        assert!(is_newer("v0.10.0", "0.9.9"));
        assert!(!is_newer("0.2.0", "0.2.0"));
        assert!(!is_newer("0.1.9", "0.2.0"));
        for bad in ["", "1.2", "1.2.3.4", "1.2.x", "latest"] {
            assert!(!is_newer(bad, "0.0.1"), "{bad}");
        }
    }

    #[test]
    fn release_requires_checksum() {
        let r = parse_release(&json(r#""sha256:ABCD""#)).unwrap();
        assert_eq!((r.version.as_str(), r.sha256.as_str(), r.size), ("0.3.0", "abcd", 5));
        assert_eq!(plain_notes(&r.notes), "Новое\n• Раз");
        assert!(parse_release(&json("null")).is_err());
        assert!(parse_release("{}").is_err());
    }

    #[test]
    fn both_file_names_are_accepted() {
        let new = json(r#""sha256:00""#);
        assert_eq!(parse_release(&new).unwrap().asset, "Stickmorph.exe");
        let old = new.replace("Stickmorph.exe", "GameProBridge.exe");
        assert_eq!(parse_release(&old).unwrap().asset, "GameProBridge.exe");
        let both = new.replace("other.zip", "GameProBridge.exe");
        assert_eq!(parse_release(&both).unwrap().asset, "Stickmorph.exe");
        assert!(parse_release(&new.replace("Stickmorph.exe", "x.exe")).is_err());
    }

    #[test]
    fn notes_follow_language() {
        let md = "# Русский\n- раз\n# English\n## New\n- one\n";
        assert_eq!(notes_in(md, Lang::En), "## New\n- one\n");
        assert_eq!(notes_in(md, Lang::Uk), "- раз\n");
        assert_eq!(notes_in("## Новое\n- раз", Lang::En), "## Новое\n- раз");
    }

    #[test]
    fn verify_swap_and_rollback() {
        let dir = std::env::temp_dir().join(format!("stickmorph-upd-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (exe, new) = (dir.join("a.exe"), dir.join("a.new.exe"));
        assert_eq!(real_program(&new), None);
        std::fs::write(&exe, "old").unwrap();
        assert_eq!(real_program(&new), Some(exe.clone()));
        assert_eq!(real_program(&exe), None);
        std::fs::write(&new, "MZnew").unwrap();
        let mut r = parse_release(&json(r#""sha256:00""#)).unwrap();
        assert!(verify(&new, &r).is_err());
        r.sha256 = format!("{:x}", Sha256::digest(b"MZnew"));
        verify(&new, &r).unwrap();
        r.size = 4;
        assert!(verify(&new, &r).is_err());

        swap(&new, &exe).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"MZnew");
        rollback(&exe).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"old");
        // Нет новой версии: прежняя остаётся на месте.
        assert!(swap(&dir.join("missing.exe"), &exe).is_err());
        assert_eq!(std::fs::read(&exe).unwrap(), b"old");
    }
}
