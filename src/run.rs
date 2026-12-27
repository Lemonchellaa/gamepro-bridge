//! Запуск вспомогательных программ без окна консоли и с ограничением по времени.

use anyhow::{bail, Context, Result};
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn run(exe: &Path, args: &[&str], timeout: Duration) -> Result<String> {
    let name = exe.file_name().unwrap_or_default().to_string_lossy();
    // Закрытый stdin обязателен: HidHideCLI иначе ждёт ввода и держит драйвер занятым.
    let mut child = Command::new(exe)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .with_context(|| format!("не удалось запустить {name}"))?;
    let start = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait()? {
            break s;
        }
        if start.elapsed() > timeout {
            let _ = child.kill();
            let _ = child.wait();
            bail!("{name} не ответил за {} с", timeout.as_secs());
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    child.stdout.take().unwrap().read_to_end(&mut out)?;
    child.stderr.take().unwrap().read_to_end(&mut err)?;
    if !status.success() {
        bail!("{name}: {}", String::from_utf8_lossy(if err.is_empty() { &out } else { &err }).trim());
    }
    Ok(String::from_utf8_lossy(&out).trim().to_string())
}
