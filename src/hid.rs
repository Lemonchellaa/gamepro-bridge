//! Доступ к геймпаду через Win32 HID.

use crate::ds4::Link;
use crate::hidhide::is_pad;
use crate::model::{Model, PadInfo, Protocol, DONGLE, PIDS, SONY};
use crate::run::lock;
use std::io;
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use std::time::Duration;
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::*;
use windows_sys::Win32::Devices::HumanInterfaceDevice::*;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

/// Для диагностики: брать только геймпады, в пути которых есть эта строка.
pub static ONLY: Mutex<String> = Mutex::new(String::new());

struct Handle(HANDLE);
unsafe impl Send for Handle {}
unsafe impl Sync for Handle {}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

pub struct Pad {
    file: Handle,
    /// События ожидания: создавать их на каждый из сотен отчётов в секунду накладно.
    reading: Mutex<Handle>,
    writing: Mutex<Handle>,
    pub link: Link,
    pub path: String,
    pub proto: Protocol,
    pub info: PadInfo,
    pub input_len: usize,
    pub output_len: usize,
    feature_len: usize,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn candidate_paths() -> Vec<String> {
    let mut out = Vec::new();
    unsafe {
        let mut guid = std::mem::zeroed();
        HidD_GetHidGuid(&mut guid);
        let set = SetupDiGetClassDevsW(&guid, null(), null_mut(), DIGCF_PRESENT | DIGCF_DEVICEINTERFACE);
        if set as isize == -1 {
            return out;
        }
        for i in 0.. {
            let mut iface: SP_DEVICE_INTERFACE_DATA = std::mem::zeroed();
            iface.cbSize = size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;
            if SetupDiEnumDeviceInterfaces(set, null(), &guid, i, &mut iface) == 0 {
                break;
            }
            let mut need = 0u32;
            SetupDiGetDeviceInterfaceDetailW(set, &iface, null_mut(), 0, &mut need, null_mut());
            if need < 8 {
                continue;
            }
            let mut buf = vec![0u64; (need as usize).div_ceil(8)];
            let detail = buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*detail).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            if SetupDiGetDeviceInterfaceDetailW(set, &iface, detail, need, null_mut(), null_mut()) != 0 {
                let chars =
                    std::slice::from_raw_parts((detail as *const u8).add(4) as *const u16, (need as usize - 4) / 2);
                let end = chars.iter().position(|c| *c == 0).unwrap_or(chars.len());
                let path = String::from_utf16_lossy(&chars[..end]).to_lowercase();
                if path.contains("054c") && path.contains(lock(&ONLY).as_str()) {
                    out.push(path);
                }
            }
        }
        SetupDiDestroyDeviceInfoList(set);
    }
    out
}

/// Имя устройства в Windows по пути к нему: `\\?\hid#a#b#{вид}` → `HID\a\b`.
fn instance(path: &str) -> Option<String> {
    let (body, _) = path.strip_prefix(r"\\?\")?.rsplit_once("#{")?;
    Some(body.replace('#', "\\"))
}

/// Имена всех подключённых геймпадов: один и тот же может быть виден и по Bluetooth, и по кабелю.
pub fn connected() -> Vec<String> {
    candidate_paths().iter().filter_map(|p| instance(p)).filter(|d| is_pad(d)).collect()
}

/// `Ok(None)` — геймпада нет; `PermissionDenied` — его закрыл HidHide.
pub fn find() -> io::Result<Option<Pad>> {
    first(&dongle_last(candidate_paths()), open)
}

fn is_dongle(path: &str) -> bool {
    path.contains(&format!("pid_{DONGLE:04x}"))
}

/// Адаптер Sony виден и без геймпада, поэтому сам геймпад важнее.
fn dongle_last(mut paths: Vec<String>) -> Vec<String> {
    paths.sort_by_key(|p| is_dongle(p));
    paths
}

/// Есть ли доступный геймпад, подключённый не через адаптер Sony.
pub fn besides_dongle() -> bool {
    let paths: Vec<String> = candidate_paths().into_iter().filter(|p| !is_dongle(p)).collect();
    matches!(first(&paths, open), Ok(Some(_)))
}

/// Первый открывшийся геймпад. Отказ другого устройства Sony (клавиатура, пульт, кнопки наушников)
/// ничего не значит: иначе программа жаловалась бы на занятый геймпад, которого нет.
fn first<T>(paths: &[String], mut open: impl FnMut(&str) -> io::Result<Option<T>>) -> io::Result<Option<T>> {
    let mut denied = None;
    for path in paths {
        match open(path) {
            Ok(Some(pad)) => return Ok(Some(pad)),
            Err(e) if is_pad(path) => denied = Some(e),
            _ => {}
        }
    }
    denied.map_or(Ok(None), Err)
}

fn open(path: &str) -> io::Result<Option<Pad>> {
    unsafe {
        let h = CreateFileW(
            wide(path).as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            null(),
            OPEN_EXISTING,
            FILE_FLAG_OVERLAPPED,
            null_mut(),
        );
        if h == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        let file = Handle(h);
        let mut attr: HIDD_ATTRIBUTES = std::mem::zeroed();
        attr.Size = size_of::<HIDD_ATTRIBUTES>() as u32;
        let mut pre = std::mem::zeroed();
        if HidD_GetAttributes(h, &mut attr) == 0 || HidD_GetPreparsedData(h, &mut pre) == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut caps: HIDP_CAPS = std::mem::zeroed();
        HidP_GetCaps(pre, &mut caps);
        HidD_FreePreparsedData(pre);
        if attr.VendorID != SONY || !PIDS.contains(&attr.ProductID) || caps.UsagePage != 1 || caps.Usage != 5 {
            return Ok(None);
        }
        HidD_SetNumInputBuffers(h, 3); // меньше очередь — меньше задержка
        let link = if path.contains("{00001124") { Link::Bluetooth } else { Link::Usb };
        let event = || {
            let e = CreateEventW(null(), 1, 0, null());
            if e.is_null() {
                return Err(io::Error::last_os_error());
            }
            Ok(Mutex::new(Handle(e)))
        };
        let mut pad = Pad {
            file,
            reading: event()?,
            writing: event()?,
            link,
            path: path.into(),
            proto: Protocol::new(link, false, false),
            info: PadInfo { model: Model::Other, details: String::new() },
            input_len: caps.InputReportByteLength as usize,
            output_len: caps.OutputReportByteLength as usize,
            feature_len: caps.FeatureReportByteLength as usize,
        };
        pad.identify(attr.ProductID);
        Ok(Some(pad))
    }
}

impl Pad {
    /// Определяет модель и прошивку.
    fn identify(&mut self, pid: u16) {
        let model = Model::detect(pid, self.address());
        let word = |b: &[u8], at: usize| u16::from_le_bytes([b[at], b[at + 1]]);
        let mut new_rumble = false;
        let firmware = if model.is_dualsense() {
            self.feature(0x20, 64).map(|b| {
                new_rumble = model == Model::DualSenseEdge || word(&b, 44) >= 0x0215;
                format!("{:04x}, hw {:04x}{:04x}", word(&b, 44), word(&b, 26), word(&b, 24))
            })
        } else {
            self.feature(0xA3, 49).map(|b| format!("{:04x}, hw {:04x}", word(&b, 41), word(&b, 35)))
        };
        self.proto = Protocol::new(self.link, model.is_dualsense(), new_rumble);
        self.proto.dongle = pid == DONGLE;
        let details = format!(
            "{SONY:04x}:{pid:04x} {:?}, {:?}, fw {}, reports {}/{}/{}",
            self.link,
            model,
            firmware.as_deref().unwrap_or("?"),
            self.input_len,
            self.output_len,
            self.feature_len
        );
        self.info = PadInfo { model, details };
    }

    /// Первый байт адреса Bluetooth: по нему видно, заводской он или придуманный.
    fn address(&self) -> Option<u8> {
        let serial = &self.strings()[2];
        let known = serial.len() == 12 && serial.bytes().any(|c| c != b'0');
        let first = known.then(|| u8::from_str_radix(serial.get(..2)?, 16).ok()).flatten();
        // По кабелю серийного номера нет, адрес лежит в отдельном отчёте задом наперёд.
        first.or_else(|| self.feature(0x12, 16).filter(|b| b[1..7] != [0; 6]).map(|b| b[6]))
    }

    /// Отключает геймпад от Bluetooth, и он гаснет. По кабелю выключать нечего.
    pub fn turn_off(&self) -> bool {
        self.link == Link::Bluetooth
            && crate::bluetooth::address(&self.strings()[2]).is_some_and(crate::bluetooth::disconnect)
    }

    /// Запрос калибровки переводит геймпад по Bluetooth в полный режим отчётов.
    pub fn enable_full_reports(&self) -> bool {
        (!self.proto.dualsense && self.feature(0x02, 37).is_some()) || self.feature(0x05, 41).is_some()
    }

    /// `Ok(0)` — за отведённое время данных не было.
    pub fn read(&self, buf: &mut [u8], timeout: Duration) -> io::Result<usize> {
        self.transfer(&self.reading, timeout, |h, ov| unsafe {
            ReadFile(h, buf.as_mut_ptr(), buf.len() as u32, null_mut(), ov)
        })
    }

    pub fn write(&self, data: &[u8]) -> io::Result<()> {
        // По кабелю Windows принимает только отчёт объявленной длины (у DualSense Edge он длиннее).
        let mut data = std::borrow::Cow::from(data);
        if self.link == Link::Usb && data.len() < self.output_len {
            data.to_mut().resize(self.output_len, 0);
        }
        let n = self.transfer(&self.writing, Duration::from_millis(500), |h, ov| unsafe {
            WriteFile(h, data.as_ptr(), data.len() as u32, null_mut(), ov)
        })?;
        if n == 0 {
            return Err(io::ErrorKind::TimedOut.into());
        }
        Ok(())
    }

    /// Запись через управляющий канал.
    pub fn set_output_report(&self, data: &[u8]) -> io::Result<()> {
        if unsafe { HidD_SetOutputReport(self.file.0, data.as_ptr() as _, data.len() as u32) } != 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }

    fn transfer(
        &self,
        event: &Mutex<Handle>,
        timeout: Duration,
        start: impl FnOnce(HANDLE, *mut OVERLAPPED) -> BOOL,
    ) -> io::Result<usize> {
        let event = lock(event);
        unsafe {
            let mut ov: OVERLAPPED = std::mem::zeroed();
            ov.hEvent = event.0;
            if start(self.file.0, &mut ov) == 0 && GetLastError() != ERROR_IO_PENDING {
                return Err(io::Error::last_os_error());
            }
            if WaitForSingleObject(event.0, timeout.as_millis() as u32) != WAIT_OBJECT_0 {
                CancelIoEx(self.file.0, &ov);
            }
            // Ждём завершения и после отмены: ядро ещё может писать в буфер.
            let mut n = 0;
            if GetOverlappedResult(self.file.0, &ov, &mut n, 1) == 0 {
                let e = io::Error::last_os_error();
                return if e.raw_os_error() == Some(ERROR_OPERATION_ABORTED as i32) { Ok(0) } else { Err(e) };
            }
            Ok(n as usize)
        }
    }
}

impl Pad {
    /// Номера и длины отчётов, которые геймпад сам объявил: (вид, номер, байт данных).
    pub fn reports(&self) -> Vec<(&'static str, u8, u32)> {
        let mut out = Vec::new();
        unsafe {
            let mut pre = std::mem::zeroed();
            if HidD_GetPreparsedData(self.file.0, &mut pre) == 0 {
                return out;
            }
            for (name, kind) in [("вход", HidP_Input), ("выход", HidP_Output), ("настройка", HidP_Feature)]
            {
                let mut n = 128u16;
                let mut caps: Vec<HIDP_VALUE_CAPS> = vec![std::mem::zeroed(); n as usize];
                HidP_GetValueCaps(kind, caps.as_mut_ptr(), &mut n, pre);
                for c in &caps[..n as usize] {
                    let bytes = c.BitSize as u32 * c.ReportCount as u32 / 8;
                    match out.iter_mut().find(|(k, id, _)| *k == name && *id == c.ReportID) {
                        Some(x) => x.2 += bytes,
                        None => out.push((name, c.ReportID, bytes)),
                    }
                }
            }
            HidD_FreePreparsedData(pre);
        }
        out
    }

    /// Имя, изготовитель и серийный номер (по Bluetooth это адрес), как их сообщает геймпад.
    pub fn strings(&self) -> [String; 3] {
        [HidD_GetProductString, HidD_GetManufacturerString, HidD_GetSerialNumberString].map(|get| {
            let mut b = [0u16; 127];
            if unsafe { get(self.file.0, b.as_mut_ptr() as _, size_of_val(&b) as u32) } == 0 {
                return String::new();
            }
            String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())])
        })
    }

    /// Читает отчёт настройки; буфер не короче `len`.
    pub fn feature(&self, id: u8, len: usize) -> Option<Vec<u8>> {
        // Одним драйверам нужна точная длина, другим — наибольшая из объявленных.
        [len, self.feature_len.max(len)].into_iter().find_map(|n| {
            let mut b = vec![0u8; n];
            b[0] = id;
            (unsafe { HidD_GetFeature(self.file.0, b.as_mut_ptr() as _, n as u32) } != 0).then_some(b)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn other_sony_devices_are_not_a_busy_gamepad() {
        let denied = || Err::<Option<u8>, _>(io::ErrorKind::PermissionDenied.into());
        let headset =
            r"\\?\hid#{00001124-0000-1000-8000-00805f9b34fb}_vid&0002054c_pid&0cd3&col01#9&1&0&0000#{x}".to_string();
        let pad = r"\\?\hid#vid_054c&pid_09cc&mi_03#8&22a46cbf&0&0000#{x}".to_string();
        assert!(matches!(first(std::slice::from_ref(&headset), |_| denied()), Ok(None)));
        let both = [pad, headset];
        assert_eq!(first(&both, |_| denied()).unwrap_err().kind(), io::ErrorKind::PermissionDenied);
        // Один закрыт, другой открылся: работаем с ним.
        assert_eq!(first(&both, |p| if is_pad(p) { Ok(Some(1)) } else { denied() }).unwrap(), Some(1));
    }

    #[test]
    fn dongle_does_not_hide_a_real_gamepad() {
        let path = |pid: &str| format!(r"\\?\hid#vid_054c&pid_{pid}&mi_03#8&1&0&0000#{{x}}");
        let paths = dongle_last(vec![path("0ba0"), path("09cc"), path("0ce6")]);
        assert_eq!(paths, [path("09cc"), path("0ce6"), path("0ba0")]);
    }

    #[test]
    fn device_names_match_hidhide() {
        let bt = r"\\?\hid#{00001124-0000-1000-8000-00805f9b34fb}_vid&0002054c_pid&09cc#8&30775e95&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
        let want = r"HID\{00001124-0000-1000-8000-00805f9b34fb}_VID&0002054c_PID&09cc\8&30775e95&0&0000";
        assert!(instance(bt).unwrap().eq_ignore_ascii_case(want));
        let usb = r"\\?\hid#vid_054c&pid_09cc&mi_03#8&22a46cbf&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
        assert!(instance(usb).unwrap().eq_ignore_ascii_case(r"HID\VID_054C&PID_09CC&MI_03\8&22a46cbf&0&0000"));
        assert_eq!(instance("мусор"), None);
    }
}
