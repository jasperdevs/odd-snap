//! Small helpers for the controls of Windows.

use crate::bindings::*;
use crate::page;
use std::cell::RefCell;
use windows_core::{Error, IInspectable, Interface, Result, HRESULT, HSTRING};
use windows_sys::Win32::Foundation::{E_POINTER, S_OK};

pub fn load<T: Interface>(xaml: &str) -> Result<T> {
    XamlReader::Load(&HSTRING::from(page::whole(xaml)))?.cast()
}

thread_local! {
    /// Parts that were made after their page, with the page. Windows only finds names in what was read together.
    static LATER: RefCell<Vec<(FrameworkElement, FrameworkElement)>> = const { RefCell::new(Vec::new()) };
}

/// From now on `find` looks in `part` too.
pub fn came_later(page: &FrameworkElement, part: FrameworkElement) {
    LATER.with_borrow_mut(|later| later.push((page.clone(), part)));
}

pub fn forget_later() {
    drop(LATER.take());
}

pub fn find<T: Interface>(parent: &FrameworkElement, name: &str) -> Result<T> {
    let name_in = |element: &FrameworkElement| element.FindName(&HSTRING::from(name));
    let in_later = || LATER.with_borrow(|later| later.iter().filter(|(page, _)| page == parent).find_map(|(_, part)| name_in(part).ok()));
    // For Windows that is no error, so its text would be that everything went well.
    let missing = |why: Error| if why.code().0 == S_OK { Error::new(HRESULT(E_POINTER), format!("There is no {name}.")) } else { why };
    name_in(parent).or_else(|why| in_later().ok_or(why)).map_err(missing)?.cast()
}

/// Everything of a window, in the size that the user chose for OddSnap. What is smaller than its window would be put in the
/// middle, and what is larger would be cut off, so it is on a canvas, which does neither.
pub struct Room {
    pub canvas: UIElement,
    inside: FrameworkElement,
}

impl Room {
    pub fn new() -> Result<Self> {
        let canvas: FrameworkElement = load("<Canvas><Grid x:Name=\"inside\"/></Canvas>")?;
        Ok(Self { inside: find(&canvas, "inside")?, canvas: canvas.cast()? })
    }

    pub fn hold(&self, root: &FrameworkElement) -> Result<()> {
        let children = self.inside.cast::<Panel>()?.Children()?;
        children.Clear()?;
        children.Append(&root.cast::<UIElement>()?)
    }

    /// The size of the window without the chosen one.
    pub fn fit(&self, width: f64, height: f64, scale: f64) -> Result<()> {
        self.inside.SetWidth(width / scale)?;
        self.inside.SetHeight(height / scale)?;
        self.inside.SetRenderTransform(&load::<Transform>(&format!("<ScaleTransform ScaleX=\"{scale}\" ScaleY=\"{scale}\"/>"))?)
    }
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

/// Two fast clicks on a switch are two clicks. Its own parts would make one double click of them, that nothing hears.
pub fn count_every_click(switch: &ToggleSwitch) -> Result<()> {
    fn each(part: &DependencyObject) -> Result<()> {
        if let Ok(part) = part.cast::<UIElement>() {
            part.SetIsDoubleTapEnabled(false)?;
        }
        for n in 0..VisualTreeHelper::GetChildrenCount(part)? {
            each(&VisualTreeHelper::GetChild(part, n)?)?;
        }
        Ok(())
    }
    // It has no parts before that.
    switch.Loaded(&routed(|sender| each(&sender.cast()?)))?;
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

/// What a control is made of, as Windows draws it.
pub fn children(of: &DependencyObject) -> Result<Vec<DependencyObject>> {
    (0..VisualTreeHelper::GetChildrenCount(of)?).map(|n| VisualTreeHelper::GetChild(of, n)).collect()
}

/// The first that `is_it` knows, in what a control is made of.
fn first<T>(of: &DependencyObject, is_it: &impl Fn(&DependencyObject) -> Option<T>) -> Result<Option<T>> {
    for child in children(of)? {
        let found = is_it(&child);
        let found = if found.is_some() { found } else { first(&child, is_it)? };
        if found.is_some() {
            return Ok(found);
        }
    }
    Ok(None)
}

pub fn part(of: &DependencyObject, name: &str) -> Result<Option<FrameworkElement>> {
    first(of, &|child| child.cast::<FrameworkElement>().ok().filter(|element| element.Name().is_ok_and(|its| its == name)))
}

pub fn popup_in(control: &DependencyObject) -> Result<Option<Popup>> {
    first(control, &|child| child.cast().ok())
}
