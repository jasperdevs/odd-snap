//! Pressing a new shortcut.

use crate::bindings::*;
use crate::window::{show_keys, with, Hearing, Window};
use crate::xaml::{on_click, reported, routed};
use oddsnap_pages::{words, Concern, Setting};
use serde_json::json;
use windows_core::{Interface, Ref, Result};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VK_CONTROL, VK_ESCAPE, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT, VK_SNAPSHOT, VK_TAB,
};

pub const ALT: u32 = 1;
pub const SHIFT: u32 = 4;

/// Shift, Ctrl, Alt and the Windows keys, also when it is known which side.
pub fn is_modifier(key: u16) -> bool {
    matches!(key, 0x10..=0x12 | 0x5B | 0x5C | 0xA0..=0xA5)
}

pub fn modifiers() -> u32 {
    // SAFETY: only reads which keys are down.
    let down = |key: u16| unsafe { GetKeyState(i32::from(key)) } < 0;
    let all = [(ALT, down(VK_MENU)), (2, down(VK_CONTROL)), (SHIFT, down(VK_SHIFT)), (8, down(VK_LWIN) || down(VK_RWIN))];
    all.into_iter().filter(|(_, down)| *down).map(|(bit, _)| bit).sum()
}

static LISTENS: std::sync::OnceLock<fn(bool)> = std::sync::OnceLock::new();

/// `call` gets true when someone starts to choose a shortcut, so the app can hear those that Windows keeps for itself,
/// and false when that is over.
pub fn when_listening(call: fn(bool)) {
    let _ = LISTENS.set(call);
}

pub fn listens(starts: bool) {
    if let Some(call) = LISTENS.get() {
        call(starts);
    }
}

/// For a shortcut that the app has taken from Windows, so the window does not hear its keys. False when nobody waits for
/// one, and then it does what it always does.
pub fn takes_shortcut(modifiers: u32, key: u32) -> bool {
    let mut mine = false;
    reported(with(|window| {
        let Some(tool) = window.hearing.borrow().as_ref().map(|hearing| hearing.tool) else { return Ok(()) };
        mine = true;
        window.stop_hearing()?;
        window.set_shortcut(tool, modifiers, key)
    }));
    mine
}

impl Window {
    /// After a click on this button, the next keys are the shortcut of the tool.
    pub fn listen_for_shortcut(&self, button: &ButtonBase, tool: &'static str) -> Result<()> {
        on_click(button, move |button| with(|window| window.hear(tool, button.cast()?)))?;
        button.PreviewKeyDown(&KeyEventHandler::new(|_, key: Ref<KeyRoutedEventArgs>| {
            let key = key.ok()?;
            let mut mine = false;
            reported(with(|window| {
                mine = window.heard(key.Key()?.0 as u16)?;
                Ok(())
            }));
            key.SetHandled(mine)
        }))?;
        // Windows only tells that this key goes up.
        button.PreviewKeyUp(&KeyEventHandler::new(|_, key: Ref<KeyRoutedEventArgs>| {
            if key.ok()?.Key()?.0 as u16 == VK_SNAPSHOT {
                reported(with(|window| window.heard(VK_SNAPSHOT).map(drop)));
            }
            Ok(())
        }))?;
        button.LostFocus(&routed(|_| with(Window::stop_hearing)))?;
        Ok(())
    }

    pub fn hear(&self, tool: &'static str, button: ContentControl) -> Result<()> {
        show_keys(&button, &self.texts().translate(words::PRESS_KEYS))?;
        self.hearing.replace(Some(Hearing { tool, button }));
        listens(true);
        Ok(())
    }

    fn stop_hearing(&self) -> Result<()> {
        match self.hearing.take() {
            Some(Hearing { tool, button }) => {
                listens(false);
                self.show_shortcut(&button, tool, &self.texts())
            }
            None => Ok(()),
        }
    }

    /// False when nobody waits for a key.
    fn heard(&self, key: u16) -> Result<bool> {
        let Some(tool) = self.hearing.borrow().as_ref().map(|hearing| hearing.tool) else { return Ok(false) };
        let modifiers = modifiers();
        if is_modifier(key) {
            return Ok(true);
        }
        self.stop_hearing()?;
        if key == VK_TAB && modifiers & !SHIFT == 0 {
            return Ok(false);
        }
        if key != VK_ESCAPE {
            self.set_shortcut(tool, modifiers, u32::from(key))?;
        }
        Ok(true)
    }

    pub fn clear_shortcut(&self, tool: &str) -> Result<()> {
        self.change(|values| {
            values.set_shortcut(tool, 0, 0);
            true
        })
    }

    fn set_shortcut(&self, tool: &'static str, modifiers: u32, key: u32) -> Result<()> {
        let concerns = self.values().concerns(tool, modifiers, key);
        let questions: std::result::Result<Vec<_>, _> =
            concerns.iter().map(|concern| concern.question(modifiers, key, &self.texts())).collect();
        match questions {
            Err((title, text)) => {
                self.start.app.tell(title, text);
                Ok(())
            }
            Ok(questions) => self.ask(questions, false, move |window| {
                window.change(|values| {
                    for concern in &concerns {
                        if let Concern::UsedBy(other, _) = concern {
                            values.set_shortcut(other, 0, 0);
                        }
                    }
                    values.write(Setting::Shortcut(tool), json!([modifiers, key]))
                })
            }),
        }
    }
}
