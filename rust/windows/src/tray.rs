//! The icon next to the clock and its menu.

use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const MESSAGE: u32 = WM_APP + 1;
pub const CAPTURE: usize = 1;
pub const QUIT: usize = 2;

pub struct Tray(NOTIFYICONDATAW);

/// As much of the text as there is room for, and a zero at the end.
fn fill(to: &mut [u16], text: &str) {
    let room = to.len() - 1;
    to.fill(0);
    for (to, from) in to[..room].iter_mut().zip(text.encode_utf16()) {
        *to = from;
    }
}

/// The icon of OddSnap in the size that Windows wants here. Used until the program ends.
fn own_icon() -> HICON {
    static FILE: &[u8] = include_bytes!("../../../src/OddSnap/Assets/oddsnap.ico");
    // SAFETY: the file is part of the program, and the offset that comes back is checked.
    unsafe {
        let (w, h) = (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON));
        // An .ico file has 6 bytes and then 16 for each size, with where its picture is at the end of those.
        let number = |at: usize, len: usize| FILE[at..at + len].iter().rev().fold(0usize, |all, b| all << 8 | usize::from(*b));
        let sizes = (0..number(4, 2)).map(|i| 6 + i * 16);
        let size = |at: &usize| match FILE[*at] { 0 => 256, n => i32::from(n) };
        let best = sizes.clone().filter(|at| size(at) >= w).min_by_key(size).or(sizes.max_by_key(size));
        best.map_or(null_mut(), |at| {
            let picture = &FILE[number(at + 12, 4)..][..number(at + 8, 4)];
            CreateIconFromResourceEx(picture.as_ptr(), picture.len() as u32, 1, 0x0003_0000, w, h, LR_DEFAULTCOLOR)
        })
    }
}

impl Tray {
    pub fn new(window: HWND, tip: &str) -> Self {
        // SAFETY: a structure of numbers and texts that may all be zero.
        let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = window;
        data.uID = 1;
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        data.uCallbackMessage = MESSAGE;
        data.hIcon = own_icon();
        fill(&mut data.szTip, tip);
        let tray = Self(data);
        tray.add();
        tray
    }

    /// Also when Explorer started again, which forgets all icons.
    pub fn add(&self) {
        // SAFETY: the data lives as long as the call.
        unsafe { Shell_NotifyIconW(NIM_ADD, &self.0) };
    }

    /// A message from Windows next to the clock.
    pub fn tell(&self, title: &str, text: &str) {
        let mut data = self.0;
        data.uFlags = NIF_INFO;
        data.dwInfoFlags = NIIF_WARNING;
        fill(&mut data.szInfoTitle, title);
        fill(&mut data.szInfo, text);
        // SAFETY: as in add.
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
    }

    /// The chosen entry, or 0.
    pub fn menu(&self) -> usize {
        // SAFETY: the menu is destroyed again, and the texts live until then.
        unsafe {
            let menu = CreatePopupMenu();
            for (id, text) in [(CAPTURE, "Capture"), (QUIT, "Quit")] {
                AppendMenuW(menu, MF_STRING, id, crate::wide(text).as_ptr());
            }
            let mut p = POINT { x: 0, y: 0 };
            GetCursorPos(&mut p);
            SetForegroundWindow(self.0.hWnd); // or a click next to the menu does not close it
            let chosen = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY, p.x, p.y, 0, self.0.hWnd, null());
            DestroyMenu(menu);
            chosen as usize
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        // SAFETY: as in add.
        unsafe { Shell_NotifyIconW(NIM_DELETE, &self.0) };
    }
}

pub fn make_window(on_message: WNDPROC) -> HWND {
    let class = crate::wide("OddSnapRustTray");
    // SAFETY: the class name lives until the window is made.
    unsafe {
        let module = GetModuleHandleW(null());
        RegisterClassW(&WNDCLASSW { lpfnWndProc: on_message, hInstance: module, lpszClassName: class.as_ptr(), ..std::mem::zeroed() });
        CreateWindowExW(0, class.as_ptr(), class.as_ptr(), 0, 0, 0, 0, 0, null_mut(), null_mut(), module, null())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_icon_can_be_loaded() {
        assert!(!super::own_icon().is_null());
    }
}
