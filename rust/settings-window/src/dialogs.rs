//! Questions, and the dialog of Windows for a folder.

use crate::bindings::*;
use crate::page::quoted;
use crate::window::{with, Window};
use crate::xaml::{load, reported};
use windows_core::{Result, HSTRING};
use windows_future::AsyncOperationCompletedHandler;

type Then = Box<dyn FnOnce(&Window) -> Result<()>>;

/// What comes after the question that is on the screen.
pub struct Asked {
    rest: Vec<[String; 4]>,
    danger: bool,
    then: Then,
}

impl Window {
    /// Asks one after another and then runs `then`, unless one gets a no. Each is a title, a text, yes and no.
    pub fn ask(&self, questions: Vec<[String; 4]>, danger: bool, then: impl FnOnce(&Window) -> Result<()> + 'static) -> Result<()> {
        self.ask_next(Asked { rest: questions, danger, then: Box::new(then) })
    }

    fn ask_next(&self, mut asked: Asked) -> Result<()> {
        if asked.rest.is_empty() {
            return (asked.then)(self);
        }
        let [title, text, yes, no] = asked.rest.remove(0).map(|text| quoted(&text));
        // Enter does not remove anything by accident.
        let usual = if asked.danger { "Close" } else { "Primary" };
        let dialog: ContentDialog = load(&format!(
            "<ContentDialog Title=\"{title}\" PrimaryButtonText=\"{yes}\" CloseButtonText=\"{no}\" DefaultButton=\"{usual}\">\
             <TextBlock Style=\"{{StaticResource Text}}\" Text=\"{text}\"/></ContentDialog>"
        ))?;
        let root = self.root.borrow().clone();
        dialog.SetXamlRoot(&root.XamlRoot()?)?;
        dialog.SetRequestedTheme(root.RequestedTheme()?)?;
        dialog.SetFlowDirection(root.FlowDirection()?)?;
        let answer = dialog.ShowAsync()?;
        self.asked.replace(Some(asked));
        answer.SetCompleted(&AsyncOperationCompletedHandler::new(|answer, _| {
            let yes = answer.ok()?.GetResults()? == ContentDialogResult::Primary;
            reported(with(|window| match window.asked.take() {
                Some(asked) if yes => window.ask_next(asked),
                _ => Ok(()),
            }));
            Ok(())
        }))
    }
}

/// `None` when the user changed their mind.
pub fn choose_folder(owner: isize, old: &str) -> Result<Option<String>> {
    // SAFETY: the texts live until the calls are done, and the path is freed after it was copied.
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        dialog.SetOptions(FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)?;
        if let Ok(folder) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(old), None) {
            dialog.SetFolder(&folder)?;
        }
        if dialog.Show(Some(HWND(owner as *mut _))).is_err() {
            return Ok(None);
        }
        let path = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let text = path.to_string();
        CoTaskMemFree(Some(path.0.cast()));
        Ok(text.ok())
    }
}
