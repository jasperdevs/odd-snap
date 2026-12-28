//! Small helpers for the controls of Windows.

use crate::bindings::*;
use crate::page;
use windows_core::{IInspectable, Interface, Result, HSTRING};

pub fn load<T: Interface>(xaml: &str) -> Result<T> {
    XamlReader::Load(&HSTRING::from(page::whole(xaml)))?.cast()
}

pub fn find<T: Interface>(parent: &FrameworkElement, name: &str) -> Result<T> {
    parent.FindName(&HSTRING::from(name))?.cast()
}

pub fn show(element: &impl Interface, show: bool) -> Result<()> {
    let element: UIElement = element.cast()?;
    let to = if show { Visibility::Visible } else { Visibility::Collapsed };
    if element.Visibility()? != to {
        element.SetVisibility(to)?;
    }
    Ok(())
}

pub fn set_text(block: &TextBlock, text: &str) -> Result<()> {
    if block.Text()? != text {
        block.SetText(&HSTRING::from(text))?;
    }
    Ok(())
}

/// Text for where any content can be.
pub fn boxed(text: &str) -> Result<IInspectable> {
    PropertyValue::CreateString(&HSTRING::from(text))
}

/// With the frame that shows where the keyboard is.
pub fn focus(control: &Control) -> Result<()> {
    control.Focus(FocusState::Keyboard)?;
    Ok(())
}

/// Windows ends the program when a control is told about an error, so it stays here. The page then misses one thing.
pub fn reported(result: Result<()>) {
    if let Err(error) = result {
        debug_assert!(false, "{error}");
        eprintln!("settings window: {error}");
    }
}

/// `run` gets the button. If it kept it instead, neither would ever go away.
pub fn on_click(button: &ButtonBase, run: impl Fn(IInspectable) -> Result<()> + Send + 'static) -> Result<()> {
    button.Click(&routed(run))?;
    Ok(())
}

pub fn routed(run: impl Fn(IInspectable) -> Result<()> + Send + 'static) -> RoutedEventHandler {
    RoutedEventHandler::new(move |sender, _| {
        reported(run(sender.ok()?.clone()));
        Ok(())
    })
}

/// After the keyboard went there: that scrolls too, but only just far enough.
pub fn to_middle(element: &UIElement) -> Result<()> {
    let options = BringIntoViewOptions::new()?;
    options.SetVerticalAlignmentRatio(0.5)?;
    element.StartBringIntoViewWithOptions(&options)
}
