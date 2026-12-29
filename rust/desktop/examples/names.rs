//! Writes what a screen reader finds in the windows of a program, as Narrator asks for it. One part in a line: its place
//! on the screen, its kind and its name. It only reads.
//!
//!   names <number of the process>
//!   names <number of the process> --state          also what it says and whether it is on, chosen, open or off
//!   names <number of the process> --press <name>   as a screen reader presses it

#[cfg(windows)]
fn state(part: &windows::Win32::UI::Accessibility::IUIAutomationElement, letters: Option<String>) -> String {
    use windows::Win32::UI::Accessibility::*;
    let mut state = Vec::new();
    // SAFETY: plain calls to Windows with what it gave before.
    unsafe {
        if part.CurrentIsEnabled().is_ok_and(|is| !is.as_bool()) {
            state.push("disabled".to_owned());
        }
        if part.CurrentHasKeyboardFocus().is_ok_and(|has| has.as_bool()) {
            state.push("keyboard".to_owned());
        }
        if let Ok(now) = part.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId).and_then(|p| p.CurrentToggleState()) {
            state.push(if now == ToggleState_On { "on" } else { "off" }.to_owned());
        }
        // What OddSnap draws itself.
        if let Ok(now) = part.GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(UIA_LegacyIAccessiblePatternId).and_then(|p| p.CurrentState()) {
            const PRESSED_OR_CHECKED: u32 = 0x8 | 0x10;
            if now & PRESSED_OR_CHECKED != 0 && !state.iter().any(|one| one == "on") {
                state.push("on".to_owned());
            }
        }
        if let Ok(is) = part.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId).and_then(|p| p.CurrentIsSelected()) {
            state.push(if is.as_bool() { "chosen" } else { "not chosen" }.to_owned());
        }
        if let Ok(now) = part.GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(UIA_ExpandCollapsePatternId).and_then(|p| p.CurrentExpandCollapseState()) {
            state.push(if now == ExpandCollapseState_Expanded { "open" } else { "closed" }.to_owned());
        }
        if let Ok(now) = part.GetCurrentPatternAs::<IUIAutomationRangeValuePattern>(UIA_RangeValuePatternId).and_then(|p| p.CurrentValue()) {
            state.push(format!("number={now}"));
        }
        if let Some(letters) = letters {
            state.push(format!("text={}", letters.replace(';', ",")));
        }
        // Last, because it can have anything in it.
        if let Ok(value) = part.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId).and_then(|p| p.CurrentValue()) {
            state.push(format!("value={value}"));
        }
    }
    plain(&state.join(";"))
}

/// One line without tabs.
#[cfg(windows)]
fn plain(text: &str) -> String {
    text.replace('\\', "\\\\").replace('\t', "\\t").replace('\r', "").replace('\n', "\\n")
}

#[cfg(windows)]
fn press(part: &windows::Win32::UI::Accessibility::IUIAutomationElement) -> windows::core::Result<()> {
    use windows::Win32::UI::Accessibility::*;
    // SAFETY: plain calls to Windows with what it gave before.
    unsafe {
        if let Ok(invoke) = part.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) {
            return invoke.Invoke();
        }
        if let Ok(toggle) = part.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId) {
            return toggle.Toggle();
        }
        if let Ok(item) = part.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId) {
            return item.Select();
        }
        part.GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(UIA_ExpandCollapsePatternId)?.Expand()
    }
}

#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Accessibility::*;

    let process: i32 = std::env::args().nth(1).and_then(|number| number.parse().ok()).expect("the number of a process");
    let has_state = std::env::args().nth(2).is_some_and(|what| what == "--state");
    let wanted = std::env::args().nth(3);
    // SAFETY: plain calls to Windows with what it gave before.
    unsafe {
        // Or the places are not those of the screen when monitors have different scaling.
        let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let automation: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
        // A program that hangs must not stop this one.
        automation.SetConnectionTimeout(3000)?;
        automation.SetTransactionTimeout(3000)?;
        let mine = automation.CreatePropertyCondition(UIA_ProcessIdPropertyId, &VARIANT::from(process))?;
        let windows = automation.GetRootElement()?.FindAll(TreeScope_Children, &mine)?;
        // Step by step, as Narrator goes. Asking for all at once leaves out what is in a window of the new kind.
        let walker = automation.ControlViewWalker()?;
        // Narrator says the name of a button. What is written on it can be something else, and is only told this way.
        let whole = automation.RawViewWalker()?;
        let letters = |part: &IUIAutomationElement| {
            if part.CurrentControlType().ok()? != UIA_ButtonControlTypeId {
                return None;
            }
            let mut next = whole.GetFirstChildElement(part);
            while let Ok(child) = next {
                if child.CurrentControlType().ok()? == UIA_TextControlTypeId {
                    return Some(child.CurrentName().ok()?.to_string());
                }
                next = whole.GetNextSiblingElement(&child);
            }
            None
        };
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
                if let Some(wanted) = &wanted {
                    if part.CurrentName().unwrap_or_default() == wanted.as_str() {
                        press(&part)?;
                        println!("pressed");
                        return Ok(());
                    }
                    continue;
                }
                if has_state {
                    let name = plain(&part.CurrentName().unwrap_or_default().to_string());
                    println!("{} {} {} {}\t{kind}\t{name}\t{}", place.left, place.top, place.right, place.bottom, state(&part, letters(&part)));
                    continue;
                }
                println!("{} {} {} {}\t{kind}\t{}", place.left, place.top, place.right, place.bottom, part.CurrentName().unwrap_or_default());
            }
        }
    }
    Ok(())
}

#[cfg(not(windows))]
fn main() {}
