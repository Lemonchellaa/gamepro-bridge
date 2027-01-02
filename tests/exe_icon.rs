//! Значок в самом файле программы: его показывают Проводник и закреплённая на панели задач кнопка.

use std::os::windows::ffi::OsStrExt;
use windows_sys::Win32::UI::Shell::ExtractIconExW;
use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, PrivateExtractIconsW};

#[test]
fn exe_has_icon_in_every_size() {
    let exe: Vec<u16> = std::ffi::OsStr::new(env!("CARGO_BIN_EXE_Stickmorph")).encode_wide().chain([0]).collect();
    let count = unsafe { ExtractIconExW(exe.as_ptr(), -1, std::ptr::null_mut(), std::ptr::null_mut(), 0) };
    assert_eq!(count, 1);
    let mut path = [0u16; 260];
    path[..exe.len()].copy_from_slice(&exe);
    for size in [16, 24, 32, 48, 256] {
        let (mut icon, mut id) = (std::ptr::null_mut(), 0);
        let n = unsafe { PrivateExtractIconsW(path.as_ptr(), 0, size, size, &mut icon, &mut id, 1, 0) };
        assert!(n == 1 && !icon.is_null(), "{size}");
        unsafe { DestroyIcon(icon) };
    }
}
