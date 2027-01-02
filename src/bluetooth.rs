//! Отключение геймпада от Bluetooth: после этого он выключается сам.

use std::ptr::null_mut;
use windows_sys::core::s;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows_sys::Win32::System::IO::DeviceIoControl;

const IOCTL_BTH_DISCONNECT_DEVICE: u32 = 0x0041_000C;

type FindFirst = unsafe extern "system" fn(*const u32, *mut HANDLE) -> HANDLE;
type FindNext = unsafe extern "system" fn(HANDLE, *mut HANDLE) -> i32;
type FindClose = unsafe extern "system" fn(HANDLE) -> i32;

/// Адрес Bluetooth из серийного номера геймпада: двенадцать шестнадцатеричных цифр.
pub fn address(serial: &str) -> Option<u64> {
    (serial.len() == 12).then(|| u64::from_str_radix(serial, 16).ok()).flatten().filter(|a| *a != 0)
}

/// Просит каждый адаптер компьютера отключить устройство. `true` — один из них согласился.
pub fn disconnect(address: u64) -> bool {
    unsafe {
        // Библиотеку загружаем по требованию: в Windows без Bluetooth её может не быть.
        let name: Vec<u16> = "bluetoothapis.dll\0".encode_utf16().collect();
        let lib = LoadLibraryExW(name.as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if lib.is_null() {
            return false;
        }
        let (Some(first), Some(next), Some(close)) = (
            GetProcAddress(lib, s!("BluetoothFindFirstRadio")),
            GetProcAddress(lib, s!("BluetoothFindNextRadio")),
            GetProcAddress(lib, s!("BluetoothFindRadioClose")),
        ) else {
            return false;
        };
        let first: FindFirst = std::mem::transmute(first);
        let next: FindNext = std::mem::transmute(next);
        let close: FindClose = std::mem::transmute(close);
        let size = size_of::<u32>() as u32; // вся структура запроса — её собственный размер
        let mut radio: HANDLE = null_mut();
        let find = first(&size, &mut radio);
        if find.is_null() {
            return false;
        }
        let mut done = false;
        loop {
            let (input, mut got) = ((&address as *const u64).cast(), 0);
            done |=
                DeviceIoControl(radio, IOCTL_BTH_DISCONNECT_DEVICE, input, 8, null_mut(), 0, &mut got, null_mut()) != 0;
            CloseHandle(radio);
            if done || next(find, &mut radio) == 0 {
                break;
            }
        }
        close(find);
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn address_comes_from_serial() {
        assert_eq!(address("8a012b050607"), Some(0x8A01_2B05_0607));
        for bad in ["", "000000000000", "8a012b0506", "не адрес, нет"] {
            assert_eq!(address(bad), None, "{bad}");
        }
    }

    #[test]
    fn unknown_device_is_not_disconnected() {
        assert!(!disconnect(1));
    }
}
