//! Questions, and the dialog of Windows for a folder.

use crate::bindings::*;
use crate::page::quoted;
use crate::window::{with, Window};
use crate::motion::Held;
use crate::xaml::{load, part, reported};
use std::cell::RefCell;
use windows_core::{Interface, Result, HSTRING};
use windows_future::AsyncOperationCompletedHandler;

type Then = Box<dyn FnOnce() -> Result<()>>;

/// What comes after the question that is on the screen.
struct Asked {
    root: FrameworkElement,
    rest: Vec<[String; 4]>,
    danger: bool,
    then: Then,
}

thread_local! {
    static ASKED: RefCell<Option<Asked>> = const { RefCell::new(None) };
}

impl Window {
    pub fn ask(&self, questions: Vec<[String; 4]>, danger: bool, then: impl FnOnce(&Window) -> Result<()> + 'static) -> Result<()> {
        ask(&self.root.borrow(), questions, danger, move || with(then))
    }
}

/// Asks one after another and then runs `then`, unless one gets a no. Each is a title, a text, yes and no.
pub fn ask(root: &FrameworkElement, questions: Vec<[String; 4]>, danger: bool, then: impl FnOnce() -> Result<()> + 'static) -> Result<()> {
    ask_next(Asked { root: root.clone(), rest: questions, danger, then: Box::new(then) })
}

/// How many buttons of a question have round corners, for tests.
#[doc(hidden)]
pub fn try_question() -> Result<usize> {
    crate::window::start_controls()?;
    round(&load("<ContentDialog PrimaryButtonText=\"Yes\" CloseButtonText=\"No\" DefaultButton=\"Primary\"/>")?)
}

/// Its buttons, like all others. The style that Windows gives them has corners.
fn round(dialog: &ContentDialog) -> Result<usize> {
    dialog.ApplyTemplate()?;
    let mut found = 0;
    for name in ["PrimaryButton", "CloseButton"] {
        if let Some(button) = part(&dialog.cast()?, name)? {
            button.cast::<Control>()?.SetCornerRadius(CornerRadius { TopLeft: 4.0, TopRight: 4.0, BottomRight: 4.0, BottomLeft: 4.0 })?;
            button.cast::<FrameworkElement>()?.SetMinHeight(32.0)?;
            found += 1;
        }
    }
    Ok(found)
}

fn ask_next(mut asked: Asked) -> Result<()> {
    if asked.rest.is_empty() {
        return (asked.then)();
    }
    let [title, text, yes, no] = asked.rest.remove(0).map(|text| quoted(&text));
    // Enter does not remove anything by accident.
    let usual = if asked.danger { "Close" } else { "Primary" };
    let dialog: ContentDialog = load(&format!(
        "<ContentDialog Title=\"{title}\" PrimaryButtonText=\"{yes}\" CloseButtonText=\"{no}\" DefaultButton=\"{usual}\">\
         <ContentDialog.Resources><x:Double x:Key=\"ContentDialogMinWidth\">448</x:Double><x:Double x:Key=\"ContentDialogMaxWidth\">448</x:Double></ContentDialog.Resources>\
         <TextBlock Style=\"{{StaticResource Text}}\" Text=\"{text}\"/></ContentDialog>"
    ))?;
    dialog.SetXamlRoot(&asked.root.XamlRoot()?)?;
    dialog.SetRequestedTheme(asked.root.RequestedTheme()?)?;
    dialog.SetFlowDirection(asked.root.FlowDirection()?)?;
    Held::default().hold(&dialog)?;
    round(&dialog)?;
    let answer = dialog.ShowAsync()?;
    ASKED.set(Some(asked));
    answer.SetCompleted(&AsyncOperationCompletedHandler::new(|answer, _| {
        let yes = answer.ok()?.GetResults()? == ContentDialogResult::Primary;
        reported(match ASKED.take() {
            Some(asked) if yes => ask_next(asked),
            _ => Ok(()),
        });
        Ok(())
    }))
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
