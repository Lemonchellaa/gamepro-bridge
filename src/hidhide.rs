//! Работа с HidHide: доступ программы к скрытому геймпаду и скрытие геймпада от игр.
//! Меняются только записи о геймпадах и о самой программе, другие настройки остаются.

use crate::hid::ONLY;
use crate::lang::tr;
use crate::model::PIDS;
use crate::run::{lock, run};
use anyhow::{bail, Context, Result};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;
use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};

/// Драйвер отвечает только одному собеседнику сразу.
static CLI: Mutex<()> = Mutex::new(());

/// Папка установленного HidHide.
pub fn dir() -> Result<PathBuf> {
    let dir: String = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(r"SOFTWARE\Nefarius Software Solutions e.U.\HidHide")
        .and_then(|k| k.get_value("Path"))
        .context(tr("HidHide не установлен"))?;
    Ok(PathBuf::from(dir).join("x64"))
}

/// Программа настройки HidHide.
pub fn client() -> Option<PathBuf> {
    dir().ok().map(|d| d.join("HidHideClient.exe")).filter(|p| p.is_file())
}

fn cli(args: &[&str]) -> Result<String> {
    let exe = dir()?.join("HidHideCLI.exe");
    let _one = lock(&CLI);
    run(&exe, args, Duration::from_secs(5))
}

fn me() -> Result<String> {
    Ok(std::env::current_exe()?.to_string_lossy().into_owned())
}

pub fn allow_self() -> Result<()> {
    cli(&["--app-reg", &me()?])?;
    Ok(())
}

#[derive(Debug, Default, PartialEq)]
struct State {
    /// Скрытие включено.
    active: bool,
    /// Список программ означает запрет, а не разрешение.
    inverse: bool,
    hidden: Vec<String>,
}

impl State {
    fn parse(text: &str) -> Self {
        let mut s = Self::default();
        for line in text.lines().map(str::trim) {
            match line {
                "--cloak-on" => s.active = true,
                "--inv-on" => s.inverse = true,
                _ => {}
            }
            if let Some(x) = line.strip_prefix("--dev-hide \"").and_then(|x| x.strip_suffix('"')) {
                s.hidden.push(x.into());
            }
        }
        s
    }

    fn has(&self, device: &str) -> bool {
        self.hidden.iter().any(|h| h.eq_ignore_ascii_case(device))
    }

    /// Скрыты ли все подключённые геймпады, а если их сейчас нет — хоть один прежний.
    fn covers(&self, present: &[String]) -> bool {
        let listed = match present {
            [] => self.hidden.iter().any(|h| is_pad(h)),
            all => all.iter().all(|d| self.has(d)),
        };
        self.active && !self.inverse && listed
    }
}

fn state() -> Result<State> {
    Ok(State::parse(&cli(&["--inv-state", "--cloak-state", "--dev-list"])?))
}

/// Геймпад ли это, судя по номерам в имени устройства. По кабелю и по Bluetooth они записаны по-разному.
pub fn is_pad(device: &str) -> bool {
    let d = device.to_ascii_lowercase();
    PIDS.iter()
        .any(|p| d.contains(&format!("vid_054c&pid_{p:04x}")) || d.contains(&format!("vid&0002054c_pid&{p:04x}")))
}

/// Видят ли игры только виртуальный геймпад.
pub fn hides(present: &[String]) -> Result<bool> {
    Ok(state()?.covers(present))
}

/// Прячет геймпады от всех программ, кроме разрешённых. Себя разрешает первой.
pub fn hide(present: &[String]) -> Result<()> {
    let before = state()?;
    if before.inverse {
        bail!(tr("в HidHide включён обратный список программ, выключите его там"));
    }
    let me = me()?;
    let mut args = vec!["--app-reg", &me];
    for d in present.iter().filter(|d| !before.has(d)) {
        args.extend(["--dev-hide", d]);
    }
    args.push("--cloak-on");
    cli(&args)?;
    let now = state()?;
    if !now.active || !present.iter().all(|d| now.has(d)) {
        bail!(tr("HidHide не принял настройку"));
    }
    Ok(())
}

/// Снова показывает играм все геймпады, в том числе скрытые вручную. Другие устройства не трогает.
pub fn show() -> Result<()> {
    // Проверка на поддельном геймпаде не должна показать играм настоящий.
    let only = lock(&ONLY).clone();
    let ours = |h: &String| is_pad(h) && h.to_ascii_lowercase().contains(&only);
    let pads = |s: State| s.hidden.into_iter().filter(ours).collect::<Vec<_>>();
    let listed = pads(state()?);
    if listed.is_empty() {
        return Ok(());
    }
    cli(&listed.iter().flat_map(|d| ["--dev-unhide", d]).collect::<Vec<_>>())?;
    if !pads(state()?).is_empty() {
        bail!(tr("HidHide не принял настройку"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const USB: &str = r"HID\VID_054C&PID_09CC&MI_03\8&22a46cbf&0&0000";
    const BT: &str = r"HID\{00001124-0000-1000-8000-00805f9b34fb}_VID&0002054c_PID&09cc\8&30775e95&0&0000";

    fn text(cloak: &str, inv: &str) -> String {
        format!(
            "--inv-{inv}\r\n--cloak-{cloak}\r\n--dev-hide \"{USB}\"\r\n--dev-hide \"HID\\VID_1234&PID_09CC\\1\"\r\n"
        )
    }

    #[test]
    fn answers_are_understood() {
        let s = State::parse(&text("on", "off"));
        assert!(s.active && !s.inverse && s.hidden.len() == 2);
        assert_eq!(State::parse(""), State::default());
        assert!(!State::parse(&text("off", "off")).active);
        assert!(State::parse(&text("on", "on")).inverse);
    }

    #[test]
    fn only_gamepads_are_ours() {
        assert!(is_pad(USB) && is_pad(BT) && is_pad(r"HID\VID_054C&PID_0CE6&MI_03\1"));
        for other in [r"HID\VID_1234&PID_09CC\1", r"HID\VID_054C&PID_0268\1", r"HID\VID_045E&PID_028E&IG_00\1", ""] {
            assert!(!is_pad(other), "{other}");
        }
    }

    #[test]
    fn every_connected_gamepad_must_be_hidden() {
        let s = State::parse(&text("on", "off"));
        let (usb, bt) = (USB.to_lowercase(), BT.to_string());
        assert!(s.covers(&[]) && s.covers(std::slice::from_ref(&usb)));
        assert!(!s.covers(&[usb.clone(), bt]));
        for (cloak, inv) in [("off", "off"), ("on", "on")] {
            assert!(!State::parse(&text(cloak, inv)).covers(std::slice::from_ref(&usb)));
        }
        assert!(!State { active: true, ..Default::default() }.covers(&[]));
    }
}
