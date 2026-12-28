//! Запуск вспомогательных программ без окна консоли и с ограничением по времени.

use crate::lang::trf;
use anyhow::{bail, Context, Result};
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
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
        .with_context(|| trf("не удалось запустить {}", &[&name]))?;
    // Читаем параллельно: иначе большой ответ заполнит канал и программа зависнет.
    let (out, err) = (drain(child.stdout.take()), drain(child.stderr.take()));
    let start = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait()? {
            break s;
        }
        if start.elapsed() > timeout {
            let _ = child.kill();
            let _ = child.wait();
            bail!(trf("{} не ответил за {} с", &[&name, &timeout.as_secs()]));
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let (out, err) = (out.join().unwrap_or_default(), err.join().unwrap_or_default());
    if !status.success() {
        bail!("{name}: {}", String::from_utf8_lossy(if err.is_empty() { &out } else { &err }).trim());
    }
    Ok(String::from_utf8_lossy(&out).trim().to_string())
}

fn drain(pipe: Option<impl Read + Send + 'static>) -> JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut data = Vec::new();
        if let Some(mut p) = pipe {
            let _ = p.read_to_end(&mut data);
        }
        data
    })
}

/// Мьютекс, который переживает панику в другом потоке: сбой окна не должен отключать геймпад.
pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Будит поток, который ждёт изменений, вместо постоянного опроса.
#[derive(Default)]
pub struct Signal {
    on: Mutex<bool>,
    cv: Condvar,
}

impl Signal {
    pub fn set(&self) {
        *lock(&self.on) = true;
        self.cv.notify_one();
    }

    /// Возвращается по сигналу или через `time`. Сигнал, пришедший до вызова, не теряется.
    pub fn wait(&self, time: Duration) {
        let on = lock(&self.on);
        let (mut on, _) = self.cv.wait_timeout_while(on, time, |on| !*on).unwrap_or_else(|e| e.into_inner());
        *on = false;
    }
}

/// Поток, передающий нажатия, не должен ждать, пока игра занимает процессор.
pub fn boost_thread() {
    use windows_sys::Win32::System::Threading::*;
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_output_does_not_hang() {
        let cmd = Path::new(r"C:\Windows\System32\cmd.exe");
        let out = run(
            cmd,
            &["/c", "for /L %i in (1,1,6000) do @echo 0123456789012345678901234567890123456789"],
            Duration::from_secs(20),
        );
        assert!(out.unwrap().len() > 200_000);
    }

    #[test]
    fn signal_is_not_lost_and_wakes_at_once() {
        let s = std::sync::Arc::new(Signal::default());
        let t = Instant::now();
        s.set();
        s.wait(Duration::from_secs(5));
        let other = s.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            other.set();
        });
        s.wait(Duration::from_secs(5));
        assert!(t.elapsed() < Duration::from_secs(2));
        s.wait(Duration::from_millis(30));
        assert!(t.elapsed() >= Duration::from_millis(70));
    }

    #[test]
    fn failure_and_timeout_are_errors() {
        let cmd = Path::new(r"C:\Windows\System32\cmd.exe");
        assert!(run(cmd, &["/c", "exit 3"], Duration::from_secs(5)).is_err());
        let t = Instant::now();
        assert!(run(
            Path::new(r"C:\Windows\System32\ping.exe"),
            &["-n", "20", "127.0.0.1"],
            Duration::from_millis(300)
        )
        .is_err());
        assert!(t.elapsed() < Duration::from_secs(5));
    }
}
