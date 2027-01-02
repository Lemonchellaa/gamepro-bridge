//! Виртуальный Xbox 360: USB/IP-сервер на 127.0.0.1, к которому подключается драйвер USBip-win2.

use crate::lang::tr;
use crate::run::{boost_thread, lock, run, Signal};
use crate::xpad;
use anyhow::{bail, Context, Result};
use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const VERSION: u16 = 0x0111;
pub const REQ_DEVLIST: u16 = 0x8005;
pub const REQ_IMPORT: u16 = 0x8003;
pub const CMD_SUBMIT: u32 = 1;
pub const CMD_UNLINK: u32 = 2;
const RET_SUBMIT: u32 = 3;
const RET_UNLINK: u32 = 4;
pub const EPIPE: i32 = -32;
pub const ECONNRESET: i32 = -104;
const BUS_ID: &str = "1-1";

#[derive(Clone, Copy, Debug, Default)]
pub struct Rumble {
    pub big: u8,
    pub small: u8,
    /// Когда игра последний раз прислала команду.
    pub at: Option<Instant>,
}

#[derive(Default)]
struct State {
    socket: Option<TcpStream>,
    /// Ожидающие запросы на чтение: (номер, конечная точка, длина).
    pending: VecDeque<(u32, u32, usize)>,
    report: Option<[u8; 20]>,
    dirty: bool,
    rumble: Rumble,
}

impl State {
    fn flush(&mut self) -> io::Result<()> {
        if !self.dirty {
            return Ok(());
        }
        let (Some(report), Some(sock)) = (self.report, self.socket.as_mut()) else {
            return Ok(());
        };
        if let Some(i) = self.pending.iter().position(|p| p.1 == 1) {
            let (seq, _, len) = self.pending.remove(i).unwrap();
            sock.write_all(&ret_submit(seq, 0, len.min(20), &report[..len.min(20)]))?;
            self.dirty = false;
        }
        Ok(())
    }
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    stop: AtomicBool,
    /// Срабатывает, когда игра меняет вибрацию.
    rumbled: Arc<Signal>,
}

fn driver() -> Result<PathBuf> {
    let exe = PathBuf::from(std::env::var_os("ProgramFiles").unwrap_or_else(|| r"C:\Program Files".into()))
        .join(r"USBip\usbip.exe");
    if !exe.exists() {
        bail!(tr("не установлен драйвер USBip (usbip-win2)"));
    }
    Ok(exe)
}

pub fn installed() -> bool {
    driver().is_ok()
}

/// Возвращает номер порта, который драйвер дал устройству.
fn attach(exe: &Path, port: u16) -> Result<Option<u32>> {
    let out = run(
        exe,
        &["-t", &port.to_string(), "attach", "--terse", "-r", "127.0.0.1", "-b", BUS_ID, "--once"],
        Duration::from_secs(10),
    )
    .context(tr("USBip не подключил виртуальный геймпад"))?;
    Ok(out.trim().parse().ok())
}

/// Отключает устройство командой драйверу. Если просто закрыть соединение, драйвер даже с `--once` ещё долго
/// пытается его вернуть, а новые подключения ждут в очереди за этими попытками по 5–10 секунд и дольше.
pub fn detach(port: u32) -> Result<()> {
    run(&driver()?, &["detach", "-p", &port.to_string()], Duration::from_secs(3)).map(|_| ())
}

/// Подключает к Windows устройство, которое отвечает на этом порту.
pub fn attach_port(port: u16) -> Result<Option<u32>> {
    attach(&driver()?, port)
}

pub struct VirtualPad {
    shared: Arc<Shared>,
    /// Порт драйвера, к которому подключён геймпад.
    port: Option<u32>,
}

impl VirtualPad {
    pub fn plug(rumbled: Arc<Signal>) -> Result<Self> {
        let exe = driver()?;
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let port = listener.local_addr()?.port();
        listener.set_nonblocking(true)?;
        let mut pad = Self { shared: Arc::new(Shared { rumbled, ..Default::default() }), port: None };
        let shared = pad.shared.clone();
        std::thread::spawn(move || {
            // Драйвер подключается один раз (--once), после этого слушать больше некого.
            while !shared.stop.load(Ordering::Relaxed) && lock(&shared.state).socket.is_none() {
                match listener.accept() {
                    Ok((s, _)) => {
                        let shared = shared.clone();
                        std::thread::spawn(move || {
                            let _ = serve(s, &shared);
                        });
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(20)),
                }
            }
        });
        pad.port = attach(&exe, port)?;
        let start = Instant::now();
        while !pad.connected() {
            if start.elapsed() > Duration::from_secs(5) {
                bail!(tr("драйвер USBip не подключился к программе"));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        Ok(pad)
    }

    pub fn connected(&self) -> bool {
        lock(&self.shared.state).socket.is_some()
    }

    pub fn update(&self, x: &xpad::XState) {
        let mut s = lock(&self.shared.state);
        let r = x.report();
        if s.report != Some(r) {
            s.report = Some(r);
            s.dirty = true;
            if s.flush().is_err() {
                // Ответ мог уйти частично, поток данных испорчен: движок подключит геймпад заново.
                if let Some(sock) = s.socket.take() {
                    let _ = sock.shutdown(Shutdown::Both);
                }
            }
        }
    }

    pub fn rumble(&self) -> Rumble {
        lock(&self.shared.state).rumble
    }
}

impl Drop for VirtualPad {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        // Если соединения уже нет, порт свободен и его мог занять кто-то другой.
        if let Some(port) = self.port.filter(|_| self.connected()) {
            let _ = detach(port);
        }
        if let Some(s) = lock(&self.shared.state).socket.take() {
            let _ = s.shutdown(Shutdown::Both);
        }
    }
}

pub fn be32(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes(b[at..at + 4].try_into().unwrap())
}

pub fn ret_submit(seq: u32, status: i32, actual: usize, data: &[u8]) -> Vec<u8> {
    let mut r = vec![0u8; 48];
    r[0..4].copy_from_slice(&RET_SUBMIT.to_be_bytes());
    r[4..8].copy_from_slice(&seq.to_be_bytes());
    r[20..24].copy_from_slice(&status.to_be_bytes());
    r[24..28].copy_from_slice(&(actual as u32).to_be_bytes());
    r.extend_from_slice(data);
    r
}

pub fn ret_unlink(seq: u32, status: i32) -> Vec<u8> {
    let mut r = vec![0u8; 48];
    r[0..4].copy_from_slice(&RET_UNLINK.to_be_bytes());
    r[4..8].copy_from_slice(&seq.to_be_bytes());
    r[20..24].copy_from_slice(&status.to_be_bytes());
    r
}

/// Описание устройства: [изготовитель, модель, версия], класс, число интерфейсов.
pub fn device_info(ids: [u16; 3], class: [u8; 3], interfaces: u8) -> Vec<u8> {
    let mut d = vec![0u8; 256 + 32];
    let path = b"/stickmorph/1-1";
    d[..path.len()].copy_from_slice(path);
    d[256..256 + BUS_ID.len()].copy_from_slice(BUS_ID.as_bytes());
    for v in [1u32, 1, 2] {
        d.extend(v.to_be_bytes()); // шина, устройство, full speed
    }
    for v in ids {
        d.extend(v.to_be_bytes());
    }
    d.extend(class);
    d.extend([1, 1, interfaces]);
    d
}

fn xbox_info() -> Vec<u8> {
    device_info([xpad::VID, xpad::PID, xpad::BCD], [0xFF; 3], xpad::INTERFACES.len() as u8)
}

pub fn op_reply(code: u16, status: u32) -> Vec<u8> {
    let mut r = VERSION.to_be_bytes().to_vec();
    r.extend((code & 0x7FFF).to_be_bytes());
    r.extend(status.to_be_bytes());
    r
}

fn serve(mut s: TcpStream, shared: &Shared) -> io::Result<()> {
    s.set_nonblocking(false)?;
    s.set_nodelay(true)?;
    s.set_write_timeout(Some(Duration::from_secs(1)))?;
    let mut head = [0u8; 8];
    s.read_exact(&mut head)?;
    match u16::from_be_bytes([head[2], head[3]]) {
        REQ_DEVLIST => {
            let mut r = op_reply(REQ_DEVLIST, 0);
            r.extend(1u32.to_be_bytes());
            r.extend(xbox_info());
            for i in xpad::INTERFACES {
                r.extend([i[0], i[1], i[2], 0]);
            }
            s.write_all(&r)
        }
        REQ_IMPORT => {
            let mut bus = [0u8; 32];
            s.read_exact(&mut bus)?;
            let known = bus.starts_with(BUS_ID.as_bytes()) && bus[BUS_ID.len()] == 0;
            {
                let mut st = lock(&shared.state);
                if !known || st.socket.is_some() || shared.stop.load(Ordering::Relaxed) {
                    return s.write_all(&op_reply(REQ_IMPORT, 1));
                }
                let mut r = op_reply(REQ_IMPORT, 0);
                r.extend(xbox_info());
                s.write_all(&r)?;
                st.pending.clear();
                st.dirty = st.report.is_some();
                st.socket = Some(s.try_clone()?);
            }
            let res = urb_loop(s, shared);
            let mut st = lock(&shared.state);
            st.socket = None;
            st.pending.clear();
            st.rumble = Rumble::default();
            shared.rumbled.set();
            res
        }
        _ => Ok(()),
    }
}

fn urb_loop(mut s: TcpStream, shared: &Shared) -> io::Result<()> {
    boost_thread();
    let mut h = [0u8; 48];
    loop {
        s.read_exact(&mut h)?;
        let (cmd, seq, dir_in, ep) = (be32(&h, 0), be32(&h, 4), be32(&h, 12) == 1, be32(&h, 16));
        match cmd {
            CMD_SUBMIT => {
                let len = be32(&h, 24) as usize;
                if len > 1 << 20 {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                let mut data = vec![0u8; if dir_in { 0 } else { len }];
                s.read_exact(&mut data)?;
                let mut st = lock(&shared.state);
                let reply = if ep == 0 {
                    match xpad::control(h[40..48].try_into().unwrap()) {
                        Some(d) if dir_in => ret_submit(seq, 0, d.len().min(len), &d[..d.len().min(len)]),
                        Some(_) => ret_submit(seq, 0, len, &[]),
                        None => ret_submit(seq, EPIPE, 0, &[]),
                    }
                } else if dir_in {
                    // Как у настоящего геймпада: ответ будет, когда изменится состояние.
                    st.pending.push_back((seq, ep, len));
                    st.flush()?;
                    continue;
                } else {
                    if let Some((big, small)) = xpad::parse_rumble(&data) {
                        st.rumble = Rumble { big, small, at: Some(Instant::now()) };
                        shared.rumbled.set();
                    }
                    ret_submit(seq, 0, len, &[])
                };
                s.write_all(&reply)?;
            }
            CMD_UNLINK => {
                let target = be32(&h, 20);
                let mut st = lock(&shared.state);
                let found = st.pending.iter().position(|p| p.0 == target).map(|i| st.pending.remove(i));
                s.write_all(&ret_unlink(seq, if found.is_some() { ECONNRESET } else { 0 }))?;
            }
            _ => return Err(io::ErrorKind::InvalidData.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn submit(seq: u32, dir_in: bool, ep: u32, len: u32, setup: [u8; 8]) -> Vec<u8> {
        let mut h = Vec::new();
        for v in [CMD_SUBMIT, seq, 0x10001, dir_in as u32, ep, 0, len, 0, 0, 0] {
            h.extend(v.to_be_bytes());
        }
        h.extend(setup);
        h
    }

    fn reply(c: &mut TcpStream, data: usize) -> (u32, u32, i32, Vec<u8>) {
        let mut h = [0u8; 48];
        c.read_exact(&mut h).unwrap();
        let mut d = vec![0u8; data];
        c.read_exact(&mut d).unwrap();
        (be32(&h, 0), be32(&h, 4), be32(&h, 20) as i32, d)
    }

    #[test]
    fn full_session() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut c = TcpStream::connect(l.local_addr().unwrap()).unwrap();
        c.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let pad = VirtualPad { shared: Arc::default(), port: None };
        let (srv, sh) = (l.accept().unwrap().0, pad.shared.clone());
        let t = std::thread::spawn(move || serve(srv, &sh));

        let mut req = vec![0x01, 0x11, 0x80, 0x03, 0, 0, 0, 0];
        req.extend(*b"1-1");
        req.resize(40, 0);
        c.write_all(&req).unwrap();
        let mut r = [0u8; 320];
        c.read_exact(&mut r).unwrap();
        assert_eq!(r[..8], [0x01, 0x11, 0, 3, 0, 0, 0, 0]);
        assert_eq!(r[308..314], [0x04, 0x5E, 0x02, 0x8E, 0x01, 0x14]);

        c.write_all(&submit(1, true, 0, 18, [0x80, 6, 0, 1, 0, 0, 18, 0])).unwrap();
        let (kind, seq, st, d) = reply(&mut c, 18);
        assert_eq!((kind, seq, st, d[0]), (RET_SUBMIT, 1, 0, 18));

        // Чтение ждёт изменения состояния, отменённый запрос не получает данных.
        c.write_all(&submit(2, true, 1, 32, [0; 8])).unwrap();
        let mut un = submit(3, false, 0, 0, [0; 8]);
        un[..4].copy_from_slice(&CMD_UNLINK.to_be_bytes());
        un[20..24].copy_from_slice(&2u32.to_be_bytes());
        c.write_all(&un).unwrap();
        assert_eq!(reply(&mut c, 0), (RET_UNLINK, 3, ECONNRESET, vec![]));
        c.write_all(&submit(4, true, 1, 32, [0; 8])).unwrap();
        pad.update(&xpad::XState { buttons: xpad::btn::A, ..Default::default() });
        let (_, seq, _, d) = reply(&mut c, 20);
        assert_eq!((seq, d[3]), (4, 0x10));

        let mut out = submit(5, false, 1, 8, [0; 8]);
        out.extend([0, 8, 0, 200, 50, 0, 0, 0]);
        c.write_all(&out).unwrap();
        reply(&mut c, 0);
        assert_eq!((pad.rumble().big, pad.rumble().small), (200, 50));

        // После обрыва вибрация сбрасывается.
        drop(c);
        let _ = t.join();
        assert_eq!(pad.rumble().big, 0);
        assert!(!pad.connected());
    }
}
