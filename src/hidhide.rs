//! Добавляет программу в список разрешённых HidHide. Другие его настройки не меняются.

use crate::lang::tr;
use crate::run::run;
use anyhow::{Context, Result};
use std::path::PathBuf;
use std::time::Duration;
use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};

pub fn allow_self() -> Result<()> {
    let dir: String = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(r"SOFTWARE\Nefarius Software Solutions e.U.\HidHide")
        .and_then(|k| k.get_value("Path"))
        .context(tr("HidHide не установлен"))?;
    let me = std::env::current_exe()?;
    let cli = PathBuf::from(dir).join(r"x64\HidHideCLI.exe");
    run(&cli, &["--app-reg", &me.to_string_lossy()], Duration::from_secs(5))?;
    Ok(())
}
