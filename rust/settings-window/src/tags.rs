//! The box for the pattern of file names, with its tags and the example under it.

use crate::bindings::*;
use crate::page::{name, At};
use crate::window::{with, Window};
use crate::xaml::{find, focus, on_click, reported, set_text};
use oddsnap_pages::{name_example, put_tag, without_tag, Control as Setting};
use windows_core::{Interface, Ref, Result, HSTRING};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_BACK, VK_DELETE};

fn write(field: &TextBox, (text, cursor): (String, usize)) -> Result<()> {
    field.SetText(&HSTRING::from(text))?;
    field.SetSelectionStart(cursor as i32)
}

impl Window {
    pub fn listen_to_tags(&self, page: &FrameworkElement, p: usize, at: At, control: &'static Setting, tags: &[(&'static str, &str)]) -> Result<()> {
        let name = name(at);
        let field = move |window: &Window| -> Result<TextBox> {
            let page = window.built.borrow().get(&p).cloned().ok_or_else(windows_core::Error::empty)?;
            find(&page, &crate::page::name(at))
        };
        for (n, (tag, _)) in tags.iter().enumerate() {
            let tag = *tag;
            on_click(&find(page, &format!("{name}tag{n}"))?, move |_| {
                with(|window| {
                    let field = field(window)?;
                    let start = field.SelectionStart()? as usize;
                    let selected = start..start + field.SelectionLength()? as usize;
                    write(&field, put_tag(&field.Text()?.to_string(), selected, tag))?;
                    window.changed(p, at, control)?;
                    focus(&field.cast()?)
                })
            })?;
        }
        find::<UIElement>(page, &name)?.PreviewKeyDown(&KeyEventHandler::new(move |_, key: Ref<KeyRoutedEventArgs>| {
            let key = key.ok()?;
            let pressed = key.Key()?.0 as u16;
            if pressed != VK_BACK && pressed != VK_DELETE {
                return Ok(());
            }
            let mut mine = false;
            reported(with(|window| {
                let field = field(window)?;
                if field.SelectionLength()? == 0 {
                    let new = without_tag(&field.Text()?.to_string(), field.SelectionStart()? as usize, pressed == VK_BACK);
                    if let Some(new) = new {
                        mine = true;
                        write(&field, new)?;
                    }
                }
                Ok(())
            }));
            key.SetHandled(mine)
        }))?;
        Ok(())
    }

    /// As it would be with what is in the box now, also while someone writes.
    pub fn show_example(&self, page: &FrameworkElement, name: &str) -> Result<()> {
        if let Ok(example) = find::<TextBlock>(page, &format!("{name}example")) {
            set_text(&example, &name_example(&find::<TextBox>(page, name)?.Text()?.to_string(), &self.texts()))?;
        }
        Ok(())
    }
}
