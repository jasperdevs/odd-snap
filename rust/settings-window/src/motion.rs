//! What moves: a new page, the bar that marks where you are, and holding still what the controls of Windows move on
//! their own.

use crate::bindings::*;
use crate::xaml::{children, load, part};
use std::cell::{Cell, RefCell};
use windows_core::{Interface, Result};
use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION};

/// How far a page and a tab come from.
const FAR: f64 = 28.0;
/// How long the bar is when it rests.
const BAR: f64 = 16.0;
/// The controls of Windows wait for the end of what they move, so it has to end. Like this nobody sees it.
const AT_ONCE: f64 = 1000.0;

thread_local! {
    static OFF: Cell<bool> = const { Cell::new(false) };
}

/// "Disable animations" of OddSnap.
pub fn turn_off(off: bool) {
    OFF.set(off);
}

/// Nothing moves: the user turned it off here, or for all of Windows.
pub fn is_off() -> bool {
    let mut moves = 1;
    // SAFETY: the answer has four bytes, and lives until the call is done.
    unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut moves).cast(), 0) };
    OFF.get() || moves == 0
}

/// Where something comes from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum From {
    Below,
    Above,
    /// The end of the line, which is right unless the language goes the other way.
    End,
    Start,
}

impl From {
    /// The direction, and how far away it starts.
    fn start(self) -> (char, f64) {
        match self {
            Self::Below => ('Y', FAR),
            Self::Above => ('Y', -FAR),
            Self::End => ('X', FAR),
            Self::Start => ('X', -FAR),
        }
    }
}

/// Goes to 0 in 200 ms.
fn slide_in(from: From) -> (String, String) {
    let (way, start) = from.start();
    let slide = format!(
        "<DoubleAnimationUsingKeyFrames Storyboard.TargetProperty=\"{way}\"><DiscreteDoubleKeyFrame KeyTime=\"0\" Value=\"{start}\"/>\
         <SplineDoubleKeyFrame KeyTime=\"0:0:0.2\" Value=\"0\" KeySpline=\"0.1,0.9,0.2,1\"/></DoubleAnimationUsingKeyFrames>"
    );
    (format!("<TranslateTransform {way}=\"{start}\"/>"), format!("<Storyboard>{slide}</Storyboard>"))
}

/// A page or a tab that is new here comes in from its side.
pub fn slide(element: &impl Interface, from: From) -> Result<()> {
    let element: UIElement = element.cast()?;
    if is_off() {
        return element.SetRenderTransform(None);
    }
    let (place, moves) = slide_in(from);
    let place: TranslateTransform = load(&place)?;
    element.SetRenderTransform(&place)?;
    // A large page would take the time of the first pictures.
    element.UpdateLayout()?;
    let moves: Storyboard = load(&moves)?;
    Storyboard::SetTarget(&moves.Children()?.GetAt(0)?, &place)?;
    moves.Begin()
}

/// How the bar goes on from `start`, which is counted from where it will rest: it gets longer until it reaches there, and
/// then the other end follows. First its place, then its length.
fn stretch(way: char, start: f64) -> String {
    let frames = |what: &str, frames: [f64; 3]| {
        let [first, longest, last] = frames;
        format!(
            "<DoubleAnimationUsingKeyFrames Storyboard.TargetProperty=\"{what}\" EnableDependentAnimation=\"True\">\
             <DiscreteDoubleKeyFrame KeyTime=\"0\" Value=\"{first}\"/><EasingDoubleKeyFrame KeyTime=\"0:0:0.07\" Value=\"{longest}\">\
             <EasingDoubleKeyFrame.EasingFunction><QuadraticEase EasingMode=\"EaseIn\"/></EasingDoubleKeyFrame.EasingFunction></EasingDoubleKeyFrame>\
             <SplineDoubleKeyFrame KeyTime=\"0:0:0.22\" Value=\"{last}\" KeySpline=\"0.1,0.9,0.2,1\"/></DoubleAnimationUsingKeyFrames>"
        )
    };
    let length = if way == 'Y' { "Height" } else { "Width" };
    format!(
        "<Storyboard FillBehavior=\"Stop\">{}{}</Storyboard>",
        frames(&way.to_string(), [start, start.min(0.0), 0.0]),
        frames(length, [BAR, start.abs() + BAR, BAR])
    )
}

/// The bar goes from one item of the menu or of the tabs to another. Each has its own, called `Mark`, and only that of
/// the chosen one is seen.
pub fn move_bar(old: &DependencyObject, new: &DependencyObject, way: char) -> Result<()> {
    let (Some(old), Some(new)) = (part(old, "Mark")?, part(new, "Mark")?) else { return Ok(()) };
    new.SetRenderTransform(None)?;
    if is_off() {
        return Ok(());
    }
    // An old one that still moves is where it is seen now.
    let from = old.TransformToVisual(&new)?.TransformPoint(Point::default())?;
    let start = f64::from(if way == 'Y' { from.Y } else { from.X });
    if start.abs() < 1.0 {
        return Ok(());
    }
    let place: TranslateTransform = load("<TranslateTransform/>")?;
    new.SetRenderTransform(&place)?;
    let moves: Storyboard = load(&stretch(way, start))?;
    let both = moves.Children()?;
    Storyboard::SetTarget(&both.GetAt(0)?, &place)?;
    Storyboard::SetTarget(&both.GetAt(1)?, &new)?;
    moves.Begin()
}

/// Bars for scrolling do not move but wait and then fade, and the others show that something is going on.
fn only_fades(control: &DependencyObject) -> Result<bool> {
    let kind = control.cast::<windows_core::IInspectable>()?.GetRuntimeClassName()?.to_string();
    Ok(["ScrollViewer", "ScrollBar", "ProgressBar", "ProgressRing"].iter().any(|name| kind.ends_with(name)))
}

/// What was asked to not move, and how it was before.
#[derive(Default)]
pub struct Held {
    moves: RefCell<Vec<(Storyboard, f64)>>,
    changes: RefCell<Vec<(VisualTransition, Duration)>>,
    lists: RefCell<Vec<(ItemsControl, TransitionCollection)>>,
    flyouts: RefCell<Vec<FlyoutBase>>,
}

impl Held {
    /// The controls in here stop to move, if nothing should move.
    pub fn hold(&self, root: &impl Interface) -> Result<()> {
        if is_off() { self.hold_all(&root.cast()?) } else { Ok(()) }
    }

    fn hold_all(&self, of: &DependencyObject) -> Result<()> {
        if let Ok(control) = of.cast::<Control>() {
            control.ApplyTemplate()?;
        }
        if let Ok(list) = of.cast::<ItemsControl>() {
            if let Ok(moves) = list.ItemContainerTransitions() {
                list.SetItemContainerTransitions(None)?;
                self.lists.borrow_mut().push((list, moves));
            }
        }
        if let Some(flyout) = of.cast::<Button>().ok().and_then(|button| button.Flyout().ok()) {
            if let Ok(inside) = flyout.cast::<Flyout>().and_then(|flyout| flyout.Content()) {
                self.hold_all(&inside.cast()?)?;
            }
            if flyout.AreOpenCloseAnimationsEnabled()? {
                flyout.SetAreOpenCloseAnimationsEnabled(false)?;
                self.flyouts.borrow_mut().push(flyout);
            }
        }
        let fades = only_fades(of)?;
        for child in children(of)? {
            if !fades {
                if let Ok(element) = child.cast::<FrameworkElement>() {
                    self.hold_states(&element)?;
                }
            }
            self.hold_all(&child)?;
        }
        if let Ok(inside) = of.cast::<Popup>().and_then(|popup| popup.Child()) {
            self.hold_all(&inside.cast()?)?;
        }
        // As long as it was never seen, what is in it is not yet a part of it.
        if let Ok(inside) = of.cast::<ContentControl>().and_then(|control| control.Content()?.cast::<DependencyObject>()) {
            self.hold_all(&inside)?;
        }
        Ok(())
    }

    fn hold_states(&self, element: &FrameworkElement) -> Result<()> {
        for group in VisualStateManager::GetVisualStateGroups(element)? {
            for state in group.States()? {
                self.hold_moves(state.Storyboard())?;
            }
            for change in group.Transitions()? {
                self.hold_moves(change.Storyboard())?;
                let duration = change.GeneratedDuration()?;
                if duration.TimeSpan.Duration > 0 {
                    change.SetGeneratedDuration(Duration { TimeSpan: TimeSpan::default(), Type: DurationType::TimeSpan })?;
                    self.changes.borrow_mut().push((change, duration));
                }
            }
        }
        Ok(())
    }

    fn hold_moves(&self, moves: Result<Storyboard>) -> Result<()> {
        // It has none.
        let Ok(moves) = moves else { return Ok(()) };
        let speed = moves.SpeedRatio()?;
        // Windows does not let go of what moves right now.
        if speed != AT_ONCE && moves.SetSpeedRatio(AT_ONCE).is_ok() {
            self.moves.borrow_mut().push((moves, speed));
        }
        Ok(())
    }

    /// All of it moves again as Windows wants.
    pub fn let_go(&self) -> Result<()> {
        for (moves, speed) in self.moves.take() {
            // One that moves right now is the only one that cannot be changed.
            let _ = moves.SetSpeedRatio(speed);
        }
        for (change, duration) in self.changes.take() {
            change.SetGeneratedDuration(duration)?;
        }
        for (list, moves) in self.lists.take() {
            list.SetItemContainerTransitions(&moves)?;
        }
        for flyout in self.flyouts.take() {
            flyout.SetAreOpenCloseAnimationsEnabled(true)?;
        }
        Ok(())
    }

    /// The controls it knows are gone.
    pub fn forget(&self) {
        self.moves.take();
        self.changes.take();
        self.lists.take();
        self.flyouts.take();
    }
}

/// How many things in here still move at their own speed.
fn moving(of: &DependencyObject) -> Result<usize> {
    let (mut count, fades) = (0, only_fades(of)?);
    for child in children(of)? {
        if let Some(element) = child.cast::<FrameworkElement>().ok().filter(|_| !fades) {
            for group in VisualStateManager::GetVisualStateGroups(&element)? {
                let states = group.States()?.into_iter().filter_map(|state| state.Storyboard().ok());
                let changes = group.Transitions()?.into_iter().filter_map(|change| change.Storyboard().ok());
                for moves in states.chain(changes) {
                    count += usize::from(moves.SpeedRatio()? != AT_ONCE);
                }
            }
        }
        count += moving(&child)?;
    }
    Ok(count)
}

/// Makes controls without a window, and counts what moves in them while they are held, after that, and when they are held again, for tests.
#[doc(hidden)]
pub fn try_to_hold() -> Result<[usize; 3]> {
    crate::window::start_controls()?;
    let all: UIElement = load(
        "<StackPanel><ToggleSwitch/><ComboBox/><Button/><SplitView/><Grid Visibility=\"Collapsed\"><Button><ToggleSwitch/></Button></Grid></StackPanel>",
    )?;
    let of: DependencyObject = all.cast()?;
    let held = Held::default();
    held.hold_all(&of)?;
    let while_held = moving(&of)?;
    held.let_go()?;
    let after = moving(&of)?;
    held.hold_all(&of)?;
    Ok([while_held, after, moving(&of)?])
}

/// Reads what the slides are written as, for tests.
#[doc(hidden)]
pub fn try_slides() -> Result<()> {
    crate::window::start_controls()?;
    for from in [From::Below, From::Above, From::End, From::Start] {
        let (place, moves) = slide_in(from);
        let (place, moves): (TranslateTransform, Storyboard) = (load(&place)?, load(&moves)?);
        Storyboard::SetTarget(&moves.Children()?.GetAt(0)?, &place)?;
    }
    for way in ['X', 'Y'] {
        assert_eq!(load::<Storyboard>(&stretch(way, -40.0))?.Children()?.Size()?, 2);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_comes_from_where_it_is_in_the_list() {
        assert_eq!([From::Below, From::Above, From::End, From::Start].map(From::start), [('Y', 28.0), ('Y', -28.0), ('X', 28.0), ('X', -28.0)]);
    }

    /// Going down the bar grows down first, going up it is at the top at once and its end follows.
    #[test]
    fn the_bar_reaches_both_places_in_between() {
        let values = |text: &str| -> Vec<f64> {
            text.split(" Value=\"").skip(1).map(|rest| rest.split('"').next().unwrap().parse().unwrap()).collect()
        };
        assert_eq!(values(&stretch('Y', -40.0)), [-40.0, -40.0, 0.0, 16.0, 56.0, 16.0]);
        assert_eq!(values(&stretch('X', 40.0)), [40.0, 0.0, 0.0, 16.0, 56.0, 16.0]);
        assert!(stretch('X', 40.0).contains("\"Width\"") && stretch('Y', 40.0).contains("\"Height\""));
    }
}
