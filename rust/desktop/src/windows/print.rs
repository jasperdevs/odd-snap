//! Prints a capture through the print dialog of Windows.

use super::drag::Ole;
use super::surface::of;
use crate::handle::Handle;
use oddsnap_core::image::Image;
use oddsnap_core::sheets::{arrange, inside_margins, Sheet};
use oddsnap_pictures::scale::stretched;
use std::ptr::{null, null_mut};
use windows::core::{Error, HRESULT};
use windows_sys::Win32::Foundation::{GetLastError, GlobalFree, ERROR_CANCELLED, HGLOBAL, HWND};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Graphics::Printing::{ClosePrinter, DocumentPropertiesW, OpenPrinterW};
use windows_sys::Win32::Storage::Xps::{AbortDoc, EndDoc, EndPage, StartDocW, StartPage, DOCINFOW};
use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows_sys::Win32::UI::Controls::Dialogs::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WS_POPUP};

/// Finer than this only makes the print job larger.
const FINEST: i32 = 600;
/// How many rows are made at once. A whole sheet of a fine printer would need hundreds of megabytes.
const ROWS: i32 = 256;

/// What was chosen in the dialog.
struct Printer {
    name: Vec<u16>,
    /// A DEVMODEW and what the driver keeps after it, or nothing.
    mode: Vec<u32>,
    to_file: bool,
}

/// Asks for a printer, and prints on another thread. The dialog stays in front of `owner`, which can be null, and other
/// messages are still handled meanwhile, so nothing may be borrowed. False when the user cancelled. `failed` gets what
/// went wrong later, on that other thread; the title for it is "Printing failed".
pub fn print(owner: Handle, picture: Image, failed: Box<dyn FnOnce(String) + Send>) -> Result<bool, String> {
    let Some(printer) = ask(of(owner), picture.width > picture.height)? else { return Ok(false) };
    // Windows prints in the background, but large pictures take a moment to get there.
    std::thread::spawn(move || {
        if let Err(why) = print_on(&printer, &picture) {
            failed(why);
        }
    });
    Ok(true)
}

/// A window for the dialog when there is none. It is never shown.
struct Unseen(HWND);

impl Drop for Unseen {
    fn drop(&mut self) {
        // SAFETY: made on this thread.
        unsafe { DestroyWindow(self.0) };
    }
}

fn ask(owner: HWND, is_wide: bool) -> Result<Option<Printer>, String> {
    let _ole = Ole::open();
    // SAFETY: the structure has its size, and what Windows gives back is freed in `taken`.
    unsafe {
        let mut unseen = None;
        let mut owner = if owner.is_null() { GetActiveWindow() } else { owner };
        if owner.is_null() {
            owner = CreateWindowExW(0, super::wide("STATIC").as_ptr(), null(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), null_mut(), null());
            unseen = Some(Unseen(owner));
        }
        let mut ask: PRINTDLGEXW = std::mem::zeroed();
        ask.lStructSize = size_of::<PRINTDLGEXW>() as u32;
        ask.hwndOwner = owner;
        ask.nStartPage = START_PAGE_GENERAL;
        // Without showing anything this gives the usual printer. When there is none, the dialog says so.
        // It refuses without a list for page numbers, unless there are none.
        ask.Flags = PD_RETURNDEFAULT | PD_NOPAGENUMS;
        if PrintDlgExW(&mut ask) >= 0 {
            lay(ask.hDevMode, is_wide);
            understood(ask.hDevMode, ask.hDevNames);
        }
        ask.Flags = PD_NOPAGENUMS | PD_NOSELECTION | PD_NOCURRENTPAGE | PD_USEDEVMODECOPIESANDCOLLATE;
        let result = PrintDlgExW(&mut ask);
        drop(unseen);
        let (mode, names) = (taken(ask.hDevMode), taken(ask.hDevNames));
        if result < 0 {
            return Err(Error::from_hresult(HRESULT(result)).message());
        }
        if ask.dwResultAction != PD_RESULT_PRINT {
            return Ok(None);
        }
        let name = printer_name(&names).ok_or("Windows did not say which printer was chosen.")?;
        Ok(Some(Printer { name, mode, to_file: ask.Flags & PD_PRINTTOFILE != 0 }))
    }
}

/// Lays the paper on its side for a wide picture. The user can still turn it in the dialog.
unsafe fn lay(mode: HGLOBAL, is_wide: bool) {
    let settings = GlobalLock(mode).cast::<DEVMODEW>();
    if !settings.is_null() {
        (*settings).Anonymous1.Anonymous1.dmOrientation = if is_wide { DMORIENT_LANDSCAPE } else { DMORIENT_PORTRAIT } as i16;
        (*settings).dmFields |= DM_ORIENTATION;
        GlobalUnlock(mode);
    }
}

/// Drivers keep the paper in their own part of the settings too, and only this makes both the same.
unsafe fn understood(mode: HGLOBAL, names: HGLOBAL) {
    let from = GlobalLock(names).cast::<u16>();
    if from.is_null() {
        return;
    }
    let names_copy = std::slice::from_raw_parts(from, GlobalSize(names) / 2).to_vec();
    GlobalUnlock(names);
    let Some(name) = name_in(&names_copy) else { return };
    let mut printer = std::mem::zeroed();
    if OpenPrinterW(name.as_ptr(), &mut printer, null()) == 0 {
        return;
    }
    let settings = GlobalLock(mode).cast::<DEVMODEW>();
    if !settings.is_null() {
        let size = DocumentPropertiesW(null_mut(), printer, name.as_ptr(), null_mut(), null(), 0);
        if usize::try_from(size).is_ok_and(|size| size > 0 && size <= GlobalSize(mode)) {
            // Into a copy, so that a driver that refuses leaves the old ones as they were.
            let mut new = vec![0u32; GlobalSize(mode).div_ceil(4)];
            if DocumentPropertiesW(null_mut(), printer, name.as_ptr(), new.as_mut_ptr().cast(), settings, DM_IN_BUFFER | DM_OUT_BUFFER) >= 0 {
                std::ptr::copy_nonoverlapping(new.as_ptr().cast::<u8>(), settings.cast::<u8>(), size as usize);
            }
        }
        GlobalUnlock(mode);
    }
    ClosePrinter(printer);
}

/// Copies what Windows made, and frees that.
unsafe fn taken(memory: HGLOBAL) -> Vec<u32> {
    let mut copy = Vec::new();
    let from = GlobalLock(memory);
    if !from.is_null() {
        let size = GlobalSize(memory);
        copy.resize(size.div_ceil(4), 0);
        std::ptr::copy_nonoverlapping(from.cast::<u8>(), copy.as_mut_ptr().cast(), size);
        GlobalUnlock(memory);
    }
    if !memory.is_null() {
        GlobalFree(memory);
    }
    copy
}

/// From a DEVNAMES: places of the driver, the printer and its port, counted in letters, then those names.
fn printer_name(names: &[u32]) -> Option<Vec<u16>> {
    name_in(&names.iter().flat_map(|n| [*n as u16, (n >> 16) as u16]).collect::<Vec<_>>())
}

fn name_in(letters: &[u16]) -> Option<Vec<u16>> {
    let name = letters.get(usize::from(*letters.get(1)?)..)?;
    let length = name.iter().position(|c| *c == 0).filter(|length| *length > 0)?;
    Some(name[..=length].to_vec())
}

fn last_error() -> String {
    Error::from_thread().message()
}

struct PrinterDc(HDC);

impl Drop for PrinterDc {
    fn drop(&mut self) {
        // SAFETY: made with CreateDCW.
        unsafe { DeleteDC(self.0) };
    }
}

fn print_on(printer: &Printer, picture: &Image) -> Result<(), String> {
    // SAFETY: all texts live as long as the calls, and the document is always ended.
    unsafe {
        let mode = if printer.mode.is_empty() { null() } else { printer.mode.as_ptr().cast::<DEVMODEW>() };
        let dc = PrinterDc(CreateDCW(null(), printer.name.as_ptr(), null(), mode));
        if dc.0.is_null() {
            return Err(last_error());
        }
        let (name, file) = (super::wide("OddSnap"), super::wide("FILE:"));
        let about = DOCINFOW {
            cbSize: size_of::<DOCINFOW>() as i32,
            lpszDocName: name.as_ptr(),
            // Windows asks where to.
            lpszOutput: if printer.to_file { file.as_ptr() } else { null() },
            ..std::mem::zeroed()
        };
        if StartDocW(dc.0, &about) <= 0 {
            // Printers that make a file ask for its name here.
            return if GetLastError() == ERROR_CANCELLED { Ok(()) } else { Err(last_error()) };
        }
        let done = print_sheets(dc.0, picture);
        if done.is_err() {
            AbortDoc(dc.0);
        } else if EndDoc(dc.0) <= 0 {
            return Err(last_error());
        }
        done
    }
}

unsafe fn print_sheets(dc: HDC, picture: &Image) -> Result<(), String> {
    let about = |what: u32| GetDeviceCaps(dc, what as i32);
    let dots = (about(LOGPIXELSX), about(LOGPIXELSY));
    let paper = (about(PHYSICALWIDTH) as f32 * 100.0 / dots.0 as f32, about(PHYSICALHEIGHT) as f32 * 100.0 / dots.1 as f32);
    // A printer counts from where it can start to print, not from the edge of the paper.
    let start = (about(PHYSICALOFFSETX), about(PHYSICALOFFSETY));
    for sheet in arrange(picture.width, picture.height, inside_margins(paper.0, paper.1)) {
        if StartPage(dc) <= 0 {
            return Err(last_error());
        }
        draw(dc, picture, &sheet, dots, start)?;
        if EndPage(dc) <= 0 {
            return Err(last_error());
        }
    }
    Ok(())
}

/// `dots` are those in an inch, across and down, and `start` is where the DC begins on the paper.
fn draw(dc: HDC, picture: &Image, sheet: &Sheet, dots: (i32, i32), start: (i32, i32)) -> Result<(), String> {
    let place = sheet.place;
    let across = |x: f32| (x * dots.0 as f32 / 100.0).round() as i32 - start.0;
    let down = |y: f32| (y * dots.1 as f32 / 100.0).round() as i32 - start.1;
    let (left, top) = (across(place.x), down(place.y));
    let (width, height) = ((across(place.x + place.w) - left).max(1), (down(place.y + place.h) - top).max(1));
    let rough = |size: i32, dots: i32| {
        let step = ((dots + FINEST - 1) / FINEST).max(1);
        (size + step - 1) / step
    };
    let (made_width, made_height) = (rough(width, dots.0), rough(height, dots.1));
    // The whole picture has a place, of which this sheet shows a part. So nothing is seen where two parts meet.
    let scale = made_height as f32 / sheet.rows;
    let on_paper = |row: i32| (i64::from(row) * i64::from(height) / i64::from(made_height)) as i32;
    for from in (0..made_height).step_by(ROWS as usize) {
        let rows = ROWS.min(made_height - from);
        let area = (0.0, -sheet.from * scale - from as f32, made_width as f32, picture.height as f32 * scale);
        let part = stretched(picture, area, made_width, rows);
        // From the bottom up, which every driver takes.
        let pixels: Vec<u32> = part.pixels.chunks_exact(made_width as usize).rev().flatten().map(|p| on_white(*p)).collect();
        // SAFETY: the pixels are as many as the header says.
        let done = unsafe {
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: made_width,
                    biHeight: rows,
                    biPlanes: 1,
                    biBitCount: 32,
                    ..std::mem::zeroed()
                },
                ..std::mem::zeroed()
            };
            SetStretchBltMode(dc, COLORONCOLOR);
            let (y, end) = (on_paper(from), on_paper(from + rows));
            StretchDIBits(dc, left, top + y, width, end - y, 0, 0, made_width, rows, pixels.as_ptr().cast(), &info, DIB_RGB_COLORS, SRCCOPY)
        };
        if done <= 0 {
            return Err(last_error());
        }
    }
    Ok(())
}

/// Paper is white where the picture is empty.
fn on_white(pixel: u32) -> u32 {
    let alpha = pixel >> 24;
    let channel = |shift: u32| (((pixel >> shift & 255) * alpha + 255 * (255 - alpha) + 127) / 255) << shift;
    channel(16) | channel(8) | channel(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::picture::Picture;
    use oddsnap_core::sheets::Place;

    fn paper(width: i32, height: i32) -> Picture {
        let mut paper = Picture::new(width, height).unwrap();
        paper.pixels_mut().fill(0x00FF_FFFF);
        paper
    }

    fn printed(picture: &Image, sheet: &Sheet, size: (i32, i32), dots: (i32, i32), start: (i32, i32)) -> Vec<u32> {
        let mut paper = paper(size.0, size.1);
        draw(paper.dc, picture, sheet, dots, start).unwrap();
        paper.pixels_mut().iter().map(|p| p & 0xFF_FFFF).collect()
    }

    #[test]
    fn a_picture_is_where_it_should_be_on_the_paper() {
        let red = Image { pixels: vec![0xFFFF_0000; 96 * 48], width: 96, height: 48 };
        // Paper of 4 by 3 inches with 100 dots, and a printer that starts 10 dots from the edge.
        let sheets = arrange(96, 48, inside_margins(400.0, 300.0));
        assert_eq!(sheets.len(), 1);
        let pixels = printed(&red, &sheets[0], (380, 280), (100, 100), (10, 10));
        for (i, pixel) in pixels.iter().enumerate() {
            let (x, y) = (i % 380 + 10, i / 380 + 10);
            let inside = (150..250).contains(&x) && (40..90).contains(&y);
            assert_eq!(*pixel, if inside { 0xFF_0000 } else { 0xFF_FFFF }, "{x} {y}");
        }
    }

    #[test]
    fn a_long_picture_goes_on_without_a_seam() {
        // Gets brighter from top to bottom, so a row that is missing or there twice would show.
        let (width, height) = (100, 3000);
        let gray = |y: i32| 0xFF00_0000 | ((y * 255 / height) as u32 * 0x01_0101);
        let long = Image { pixels: (0..width * height).map(|i| gray(i / width)).collect(), width, height };
        let sheets = arrange(width, height, Place { x: 0.0, y: 0.0, w: 100.0, h: 700.0 });
        assert!(sheets.len() > 3);
        let mut column = Vec::new();
        for sheet in &sheets {
            let pixels = printed(&long, sheet, (200, 1400), (200, 200), (0, 0));
            let rows = (sheet.place.h * 2.0).round() as usize;
            column.extend(pixels.iter().skip(100).step_by(200).take(rows).map(|p| (p & 255) as i32));
        }
        assert_eq!((column[0], *column.last().unwrap()), (0, 254));
        for (i, pair) in column.windows(2).enumerate() {
            assert!((0..=1).contains(&(pair[1] - pair[0])), "row {i}: {pair:?}");
        }
    }

    #[test]
    fn a_very_fine_printer_gets_the_same_picture() {
        let pixels = (0..40 * 30).map(|i| if i % 40 < 20 { 0xFF00_00FF } else { 0 }).collect();
        let half = Image { pixels, width: 40, height: 30 };
        let sheet = arrange(40, 30, Place { x: 0.0, y: 0.0, w: 100.0, h: 100.0 })[0];
        // 1200 dots in an inch: 40 pixels are 500 dots, after 29.17 hundredths of an inch.
        let pixels = printed(&half, &sheet, (1200, 400), (1200, 1200), (0, 0));
        let row = &pixels[200 * 1200..][..1200];
        assert_eq!((row[340], row[360], row[590], row[620], row[1000]), (0xFF_FFFF, 0xFF, 0xFF, 0xFF_FFFF, 0xFF_FFFF));
        assert_eq!((pixels[374 * 1200 + 400], pixels[376 * 1200 + 400]), (0xFF, 0xFF_FFFF));
    }

    #[test]
    fn the_printer_is_found_in_what_the_dialog_says() {
        let mut letters: Vec<u16> = vec![4, 13, 19, 1];
        letters.extend("winspool\0Caf\u{e9} 1\0Ne01:\0\0".encode_utf16());
        let names: Vec<u32> = letters.chunks(2).map(|c| u32::from(c[0]) | u32::from(*c.get(1).unwrap_or(&0)) << 16).collect();
        assert_eq!(printer_name(&names).unwrap(), crate::system::wide("Caf\u{e9} 1"));
        assert_eq!(printer_name(&[]), None);
        assert_eq!(printer_name(&[0x0400_0000]), None);
    }
}
