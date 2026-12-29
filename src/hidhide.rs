//! Добавляет программу в список разрешённых HidHide. Другие его настройки не меняются.

use crate::lang::tr;
use crate::run::run;
use anyhow::{Context, Result};
use std::path::PathBuf;
use std::time::Duration;
use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};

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

pub fn allow_self() -> Result<()> {
    let me = std::env::current_exe()?;
    let cli = dir()?.join("HidHideCLI.exe");
    run(&cli, &["--app-reg", &me.to_string_lossy()], Duration::from_secs(5))?;
    Ok(())
}
