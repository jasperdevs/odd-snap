//! What the user chose in the settings of Windows.

use std::ptr::null_mut;
use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_ANY};

/// None if it is not there or has another size.
pub fn setting<const N: usize>(key: &str, name: &str) -> Option<[u8; N]> {
    let (key, name) = (super::wide(key), super::wide(name));
    let (mut value, mut size) = ([0u8; N], N as u32);
    // SAFETY: Windows gets the real size of the buffer.
    let result = unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_ANY, null_mut(), value.as_mut_ptr() as _, &mut size) };
    (result == 0 && size as usize == N).then_some(value)
}

/// The taskbar can be dark while programs are light.
pub fn is_taskbar_dark() -> bool {
    setting::<4>(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "SystemUsesLightTheme") != Some([1, 0, 0, 0])
}
