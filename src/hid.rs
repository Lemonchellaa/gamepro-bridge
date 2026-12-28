//! Доступ к геймпаду через Win32 HID.

use crate::ds4::Link;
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

const SONY: u16 = 0x054C;
const PIDS: [u16; 3] = [0x05C4, 0x09CC, 0x0BA0];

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
    pub input_len: usize,
    pub output_len: usize,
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
                if path.contains("054c") {
                    out.push(path);
                }
            }
        }
        SetupDiDestroyDeviceInfoList(set);
    }
    out
}

/// `Ok(None)` — геймпада нет; `PermissionDenied` — его закрыл HidHide.
pub fn find() -> io::Result<Option<Pad>> {
    let mut denied = None;
    for path in candidate_paths() {
        match open(&path) {
            Ok(Some(pad)) => return Ok(Some(pad)),
            Ok(None) => {}
            Err(e) => denied = Some(e),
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
        Ok(Some(Pad {
            file,
            reading: event()?,
            writing: event()?,
            link,
            path: path.into(),
            input_len: caps.InputReportByteLength as usize,
            output_len: caps.OutputReportByteLength as usize,
        }))
    }
}

impl Pad {
    /// Запрос калибровки переводит DS4 по Bluetooth в полный режим отчётов 0x11.
    pub fn enable_full_reports(&self) -> bool {
        [0x02u8, 0x05].into_iter().any(|id| {
            let mut b = [0u8; 64];
            b[0] = id;
            let len = if id == 0x02 { 37 } else { 41 };
            unsafe { HidD_GetFeature(self.file.0, b.as_mut_ptr() as _, len) != 0 }
        })
    }

    /// `Ok(0)` — за отведённое время данных не было.
    pub fn read(&self, buf: &mut [u8], timeout: Duration) -> io::Result<usize> {
        self.transfer(&self.reading, timeout, |h, ov| unsafe {
            ReadFile(h, buf.as_mut_ptr(), buf.len() as u32, null_mut(), ov)
        })
    }

    pub fn write(&self, data: &[u8]) -> io::Result<()> {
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

    /// Читает отчёт настройки, ничего не меняя.
    pub fn feature(&self, id: u8, len: usize) -> Option<Vec<u8>> {
        let mut b = vec![0u8; len];
        b[0] = id;
        (unsafe { HidD_GetFeature(self.file.0, b.as_mut_ptr() as _, len as u32) } != 0).then_some(b)
    }
}
