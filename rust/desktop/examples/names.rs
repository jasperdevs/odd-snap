//! Writes what a screen reader finds in the windows of a program, as Narrator asks for it. One part in a line: its place
//! on the screen, its kind and its name. It only reads.
//!
//!   names <number of the process>

#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Accessibility::*;

    let process: i32 = std::env::args().nth(1).and_then(|number| number.parse().ok()).expect("the number of a process");
    // SAFETY: plain calls to Windows with what it gave before.
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let automation: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
        // A program that hangs must not stop this one.
        automation.SetConnectionTimeout(3000)?;
        automation.SetTransactionTimeout(3000)?;
        let mine = automation.CreatePropertyCondition(UIA_ProcessIdPropertyId, &VARIANT::from(process))?;
        let windows = automation.GetRootElement()?.FindAll(TreeScope_Children, &mine)?;
        // Step by step, as Narrator goes. Asking for all at once leaves out what is in a window of the new kind.
        let walker = automation.ControlViewWalker()?;
        let end = std::time::Instant::now() + std::time::Duration::from_secs(15);
        if let Ok(focused) = automation.GetFocusedElement() {
            println!("keyboard: {} {}", focused.CurrentLocalizedControlType().unwrap_or_default(), focused.CurrentName().unwrap_or_default());
        }
        for w in 0..windows.Length()? {
            let window = windows.GetElement(w)?;
            println!("window\t{}", window.CurrentName().unwrap_or_default());
            let mut ahead = vec![window];
            while let Some(part) = ahead.pop() {
                if std::time::Instant::now() > end {
                    println!("it takes too long");
                    return Ok(());
                }
                let mut below = Vec::new();
                let mut next = walker.GetFirstChildElement(&part);
                while let Ok(child) = next {
                    next = walker.GetNextSiblingElement(&child);
                    below.push(child);
                }
                ahead.extend(below.into_iter().rev());
                let place = part.CurrentBoundingRectangle().unwrap_or_default();
                let kind = part.CurrentLocalizedControlType().unwrap_or_default();
                println!("{} {} {} {}\t{kind}\t{}", place.left, place.top, place.right, place.bottom, part.CurrentName().unwrap_or_default());
            }
        }
    }
    Ok(())
}

#[cfg(not(windows))]
fn main() {}
