//! The tools with their shortcuts, and where the buttons of a preview are.

use crate::bindings::*;
use crate::drag::{self, corner};
use crate::history::left_is_down;
use crate::keys::{modifiers, ALT};
use crate::motion;
use crate::page::{own_picture, quoted};
use crate::window::{with, Window};
use crate::xaml::{count_every_click, find, focus, load, on_click, reported, routed, show, to_middle};
use oddsnap_core::preview_buttons::{Button, Slot};
use oddsnap_core::tools::icon_of;
use oddsnap_languages::Texts;
use oddsnap_pages::{words, List, ToolRow, BUTTONS, DRAG_HERE, DROP_HERE, SPOTS};
use std::fmt::Write;
use windows_core::{IInspectable, Interface, Ref, Result};
use windows_numerics::Vector3;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_UP};

/// The preview in the picture, in the same proportions as a real one.
const PREVIEW: (i32, i32) = (320, 180);

fn spoken(texts: &Texts, what: &str, of: &str) -> String {
    quoted(&format!("{}: {of}", texts.translate(what)))
}

/// Everything but Select can have another place.
fn can_move(id: &str, list: List) -> bool {
    list != List::OtherShortcuts && id != "select"
}

/// The rows of the tools, without what is on and their shortcuts: those can change while the rows stay.
fn tools(rows: &[ToolRow], list: List, texts: &Texts) -> String {
    let mut text = String::from("<StackPanel>");
    for (n, row) in rows.iter().enumerate() {
        let (id, label) = (row.tool.id, texts.translate(row.tool.label));
        let title = quoted(&label);
        // It also makes the whole left part of the row something that can be held.
        let hint = quoted(&texts.translate(words::DRAG));
        let (tip, grip) = match can_move(id, list) {
            true => (
                format!(" ToolTipService.ToolTip=\"{hint}\""),
                format!("<TextBlock x:Name=\"{id}grip\" Style=\"{{StaticResource Icon}}\" FontSize=\"12\" Margin=\"-21,0,9,0\" Opacity=\"0\" Text=\"&#xE76F;\"/>"),
            ),
            false => Default::default(),
        };
        write!(
            text,
            "<Border x:Name=\"{id}\" MinHeight=\"44\" Padding=\"30,4,8,4\" BorderThickness=\"0,{},0,0\" \
             BorderBrush=\"{{ThemeResource LineFill}}\" Background=\"Transparent\"><Grid x:Name=\"{id}inside\"><Grid.ColumnDefinitions><ColumnDefinition Width=\"Auto\"/>\
             <ColumnDefinition/><ColumnDefinition Width=\"Auto\"/><ColumnDefinition Width=\"60\"/><ColumnDefinition \
             Width=\"Auto\"/></Grid.ColumnDefinitions>\
             <Grid x:Name=\"{id}hold\" Grid.ColumnSpan=\"2\" Background=\"Transparent\"{tip}><Grid.ColumnDefinitions><ColumnDefinition Width=\"Auto\"/>\
             <ColumnDefinition/></Grid.ColumnDefinitions>{grip}<Border Margin=\"0,0,12,0\">{}</Border>\
             <TextBlock x:Name=\"{id}title\" Grid.Column=\"1\" Style=\"{{StaticResource Text}}\" VerticalAlignment=\"Center\" Text=\"{title}\"/>\
             <TextBlock x:Name=\"{id}off\" Grid.Column=\"1\" Style=\"{{StaticResource Text}}\" VerticalAlignment=\"Center\" Text=\"{title}\" \
             Foreground=\"{{ThemeResource TextSecond}}\" Visibility=\"Collapsed\"/></Grid>\
             <Button x:Name=\"{id}keys\" Grid.Column=\"2\" MinWidth=\"28\" MinHeight=\"24\" Height=\"24\" Padding=\"8,0\" FontSize=\"12\" \
             Margin=\"8,0,0,0\" VerticalAlignment=\"Center\" FlowDirection=\"LeftToRight\" \
             AutomationProperties.Name=\"{}\"/>",
            i32::from(n > 0),
            own_picture(icon_of(id), 20),
            spoken(texts, words::SHORTCUTS, &label),
        )
        .unwrap();
        if row.on.is_some() {
            write!(
                text,
                "<ToggleSwitch x:Name=\"{id}on\" Grid.Column=\"3\" HorizontalAlignment=\"Right\" IsDoubleTapEnabled=\"False\" OnContent=\"\" OffContent=\"\" \
                 Margin=\"0,0,-6,0\" AutomationProperties.Name=\"{}\"/>",
                spoken(texts, words::ENABLE_TOOL, &label)
            )
            .unwrap();
        }
        write!(
            text,
            "<Button x:Name=\"{id}more\" Grid.Column=\"4\" Style=\"{{StaticResource Quiet}}\" Content=\"&#xE712;\" \
             ToolTipService.ToolTip=\"{}\" AutomationProperties.Name=\"{}\"/></Grid></Border>",
            quoted(&texts.translate(words::MORE_OPTIONS)),
            spoken(texts, words::MORE_OPTIONS, &label)
        )
        .unwrap();
    }
    text + "</StackPanel>"
}

/// What can be done with a tool.
fn menu(list: List, has_keys: bool, texts: &Texts) -> String {
    let item = |name: &str, label: &str| {
        let keys = match name {
            "up" => " KeyboardAcceleratorTextOverride=\"Alt+Up\"",
            "down" => " KeyboardAcceleratorTextOverride=\"Alt+Down\"",
            _ => "",
        };
        format!("<MenuFlyoutItem x:Name=\"{name}\" Text=\"{}\"{keys}/>", quoted(&texts.translate(label)))
    };
    let mut items = String::new();
    if list != List::OtherShortcuts {
        items += &item("up", words::MOVE_UP);
        items += &item("down", words::MOVE_DOWN);
        items += &item("pin", if list == List::ToolbarTools { words::MOVE_TO_MORE } else { words::PIN });
        items += "<MenuFlyoutSeparator/>";
    }
    items += &item("change", if has_keys { words::CHANGE_SHORTCUT } else { words::ADD_SHORTCUT });
    items += &item("clear", words::CLEAR_SHORTCUT);
    format!("<MenuFlyout>{items}</MenuFlyout>")
}

/// Windows reads the menus of this list.
pub fn try_menu(list: List, texts: &Texts) -> Result<()> {
    [true, false].into_iter().try_for_each(|has_keys| load::<MenuFlyout>(&menu(list, has_keys, texts)).map(drop))
}

fn label_of(button: Button) -> &'static str {
    BUTTONS.iter().find(|b| b.button == button).map_or("", |b| b.label)
}

fn number_of(button: Button) -> usize {
    BUTTONS.iter().position(|b| b.button == button).unwrap_or(0)
}

/// What a screen reader says about a button. It gets the focus again when it is picked, so that is heard at once.
fn help(button: Button, picked: Option<Button>, texts: &Texts) -> String {
    quoted(&match picked == Some(button) {
        true => texts.format(words::SELECTED, &[(&*texts.translate(label_of(button))).into()]),
        false => texts.translate(words::CHOOSE_SPOT).into_owned(),
    })
}

/// A small preview with its buttons. While one is picked, the free places are there too.
fn preview(at: &dyn Fn(Slot) -> Option<Button>, picked: Option<Button>, texts: &Texts) -> String {
    let mut text = format!(
        "<Border HorizontalAlignment=\"Center\" CornerRadius=\"8\" Background=\"{{ThemeResource TagFill}}\" \
         BorderBrush=\"{{ThemeResource PaneStroke}}\" BorderThickness=\"1\"><Canvas x:Name=\"preview\" Width=\"{}\" Height=\"{}\" \
         Background=\"Transparent\" FlowDirection=\"LeftToRight\">",
        PREVIEW.0, PREVIEW.1
    );
    for (n, (slot, place)) in SPOTS.iter().enumerate() {
        let (x, y) = slot.place(PREVIEW.0, PREVIEW.1);
        let common = format!("Canvas.Left=\"{x}\" Canvas.Top=\"{y}\" Width=\"32\" Height=\"32\" Padding=\"0\"");
        match at(*slot) {
            Some(button) => {
                let label = quoted(&texts.format(words::BUTTON, &[(&*texts.translate(label_of(button))).into()]));
                let edge = if picked == Some(button) { "Accent" } else { "CardStroke" };
                write!(
                    text,
                    "<Button x:Name=\"b{}\" {common} Background=\"{{ThemeResource PaneFill}}\" \
                     BorderBrush=\"{{ThemeResource {edge}}}\" ToolTipService.ToolTip=\"{label}\" \
                     AutomationProperties.Name=\"{label}\" AutomationProperties.HelpText=\"{}\">{}</Button>",
                    number_of(button),
                    help(button, picked, texts),
                    own_picture(button.icon(), 16)
                )
                .unwrap();
            }
            None if picked.is_some() => {
                let label = quoted(&texts.format(words::SPOT, &[(&*texts.translate(place)).into()]));
                write!(
                    text,
                    "<Button x:Name=\"s{n}\" {common} BorderBrush=\"{{ThemeResource TextSecond}}\" \
                     ToolTipService.ToolTip=\"{label}\" AutomationProperties.Name=\"{label}\"/>"
                )
                .unwrap();
            }
            None => {}
        }
    }
    text + "</Canvas></Border>"
}

fn unused(buttons: &[Button], picked: Option<Button>, texts: &Texts) -> String {
    let mut text = String::from(
        "<Grid x:Name=\"unused\" Background=\"Transparent\" MinHeight=\"40\"><StackPanel Spacing=\"4\">",
    );
    let takes_off = picked.is_some_and(|picked| !buttons.contains(&picked));
    if takes_off {
        write!(text, "<Button x:Name=\"off\" HorizontalAlignment=\"Stretch\" Content=\"{}\"/>", quoted(&texts.translate(DROP_HERE))).unwrap();
    } else if buttons.is_empty() {
        write!(text, "<TextBlock Style=\"{{StaticResource Small}}\" Text=\"{}\"/>", quoted(&texts.translate(DRAG_HERE))).unwrap();
    }
    text += "<VariableSizedWrapGrid Orientation=\"Horizontal\" ItemWidth=\"160\" ItemHeight=\"36\">";
    for button in buttons {
        let label = texts.translate(label_of(*button));
        let edge = if picked == Some(*button) { "Accent" } else { "CardStroke" };
        write!(
            text,
            "<Button x:Name=\"b{}\" HorizontalAlignment=\"Stretch\" HorizontalContentAlignment=\"Left\" \
             Margin=\"0,0,4,4\" Padding=\"8,2\" BorderBrush=\"{{ThemeResource {edge}}}\" AutomationProperties.Name=\"{}\" \
             AutomationProperties.HelpText=\"{}\"><StackPanel Orientation=\"Horizontal\" Spacing=\"8\">{}\
             <TextBlock Style=\"{{StaticResource Small}}\" VerticalAlignment=\"Center\" TextWrapping=\"NoWrap\" \
             Text=\"{}\"/></StackPanel></Button>",
            number_of(*button),
            quoted(&texts.format(words::NOT_SHOWN, &[(&*label).into()])),
            help(*button, picked, texts),
            own_picture(button.icon(), 16),
            quoted(&label)
        )
        .unwrap();
    }
    text + "</VariableSizedWrapGrid></StackPanel></Grid>"
}

impl Window {
    /// Makes the list again only when something is in another place, so the keyboard stays where it is.
    pub fn fill_list(&self, p: usize, page: &FrameworkElement, name: &str, list: List) -> Result<()> {
        let texts = self.texts();
        let rows = self.values().tool_rows(list);
        let new = {
            let (values, picked) = (self.values(), self.picked.get());
            let used = |button| values.button_place(button).is_some();
            match list {
                List::ToolbarTools | List::MoreTools | List::OtherShortcuts => tools(&rows, list, &texts),
                List::PreviewButtons => {
                    let at = |slot| BUTTONS.iter().map(|b| b.button).find(|b| values.button_place(*b) == Some(slot));
                    preview(&at, picked, &texts)
                }
                List::UnusedButtons => {
                    let free: Vec<_> = BUTTONS.iter().map(|b| b.button).filter(|b| !used(*b)).collect();
                    unused(&free, picked, &texts)
                }
            }
        };
        let place: Panel = find(page, name)?;
        let key = (p, name.to_owned());
        if self.lists.borrow().get(&key) != Some(&new) {
            let made: FrameworkElement = load(&new)?;
            match list {
                List::PreviewButtons | List::UnusedButtons => listen_to_buttons(&made)?,
                _ => {
                    for row in &rows {
                        self.listen_to_tool(&made, row.tool.id, list)?;
                    }
                }
            }
            self.held.hold(&made)?;
            place.Children()?.Clear()?;
            place.Children()?.Append(&made)?;
            self.lists.borrow_mut().insert(key, new);
        }
        let made: FrameworkElement = place.Children()?.GetAt(0)?.cast()?;
        for row in &rows {
            self.fill_tool(&made, row, &texts)?;
        }
        Ok(())
    }

    fn fill_tool(&self, made: &FrameworkElement, row: &ToolRow, texts: &Texts) -> Result<()> {
        let id = row.tool.id;
        if let Some(on) = row.on {
            let switch: ToggleSwitch = find(made, &format!("{id}on"))?;
            if switch.IsOn()? != on {
                switch.SetIsOn(on)?;
            }
            show(&find::<UIElement>(made, &format!("{id}title"))?, on)?;
            show(&find::<UIElement>(made, &format!("{id}off"))?, !on)?;
        }
        let keys: ContentControl = find(made, &format!("{id}keys"))?;
        self.show_shortcut(&keys, id, texts)?;
        self.light_shortcut(&keys, id)?;
        Ok(())
    }

    /// "Add shortcut" is only there in the row with the pointer or the keyboard.
    fn light_shortcut(&self, keys: &ContentControl, id: &'static str) -> Result<()> {
        let is_there = self.values().shortcut(id).1 != 0 || self.pointed.get() == Some(id) || keys.FocusState()? != FocusState::Unfocused;
        keys.SetOpacity(f64::from(u8::from(is_there)))
    }

    fn listen_to_tool(&self, made: &FrameworkElement, id: &'static str, list: List) -> Result<()> {
        if let Ok(switch) = find::<ToggleSwitch>(made, &format!("{id}on")) {
            count_every_click(&switch)?;
            switch.Toggled(&routed(move |switch| {
                let on = switch.cast::<ToggleSwitch>()?.IsOn()?;
                with(|window| window.turn_tool(id, on))
            }))?;
        }
        let keys: ButtonBase = find(made, &format!("{id}keys"))?;
        self.listen_for_shortcut(&keys, id)?;
        on_click(&find(made, &format!("{id}more"))?, move |_| with(|window| {
            let more: Control = window.in_list(&format!("{id}more"))?;
            window.open_tool_menu(id, list, more.FocusState()? != FocusState::Pointer)
        }))?;
        let row: UIElement = find(made, id)?;
        row.ContextRequested(&TypedEventHandler::new(move |_, asked: Ref<ContextRequestedEventArgs>| {
            reported(with(|window| window.open_tool_menu(id, list, false)));
            asked.ok()?.SetHandled(true)
        }))?;
        let point = move |is_here: bool| {
            PointerEventHandler::new(move |_, _| {
                reported(with(|window| {
                    window.pointed.set(is_here.then_some(id));
                    window.light_shortcut(&window.in_list(&format!("{id}keys"))?, id)?;
                    if can_move(id, list) {
                        window.in_list::<UIElement>(&format!("{id}grip"))?.SetOpacity(f64::from(u8::from(is_here)))?;
                    }
                    Ok(())
                }));
                Ok(())
            })
        };
        row.PointerEntered(&point(true))?;
        row.PointerExited(&point(false))?;
        let light = move || routed(move |_| with(|window| window.light_shortcut(&window.in_list(&format!("{id}keys"))?, id)));
        keys.GotFocus(&light())?;
        keys.LostFocus(&light())?;
        if can_move(id, list) {
            drag::listen(&find(made, &format!("{id}hold"))?, id, list)?;
            row.PreviewKeyDown(&KeyEventHandler::new(move |_, key: Ref<KeyRoutedEventArgs>| {
                let key = key.ok()?;
                let way = match key.Key()?.0 as u16 {
                    VK_UP => -1,
                    VK_DOWN => 1,
                    _ => return Ok(()),
                };
                if modifiers() != ALT {
                    return Ok(());
                }
                key.SetHandled(true)?;
                reported(with(|window| window.move_tool(id, |values| values.move_tool(id, way))));
                Ok(())
            }))?;
        }
        Ok(())
    }

    /// Made when it opens: one in every row would be most of what the page is made of. `is_by_keys`: also for a screen reader.
    fn open_tool_menu(&self, id: &'static str, list: List, is_by_keys: bool) -> Result<()> {
        let (rows, has_keys) = (self.values().tool_rows(list), self.values().shortcut(id).1 != 0);
        let Some(n) = rows.iter().position(|row| row.tool.id == id) else { return Ok(()) };
        let made: MenuFlyout = load(&menu(list, has_keys, &self.texts()))?;
        made.SetAreOpenCloseAnimationsEnabled(!motion::is_off())?;
        type Run = fn(&Window, &'static str, List) -> Result<()>;
        // Select is always the first on the toolbar.
        let (first, is_free) = (usize::from(list == List::ToolbarTools), can_move(id, list));
        let mut all: Vec<(bool, Run)> = Vec::new();
        if list != List::OtherShortcuts {
            all.push((is_free && n > first, |window, id, _| window.move_tool(id, |values| values.move_tool(id, -1))));
            all.push((is_free && n + 1 < rows.len(), |window, id, _| window.move_tool(id, |values| values.move_tool(id, 1))));
            all.push((is_free, |window, id, list| {
                window.move_tool(id, |values| {
                    values.pin_tool(id, list == List::MoreTools);
                    true
                })
            }));
            // The line between them.
            all.push((true, |_, _, _| Ok(())));
        }
        all.push((true, |window, id, _| {
            let keys: ContentControl = window.in_list(&format!("{id}keys"))?;
            focus(&keys.cast()?)?;
            window.hear(id, keys)
        }));
        all.push((has_keys, |window, id, _| window.clear_shortcut(id)));
        let mut first = None;
        for (item, (enabled, run)) in made.Items()?.into_iter().zip(all) {
            let Ok(item) = item.cast::<MenuFlyoutItem>() else { continue };
            item.SetIsEnabled(enabled)?;
            item.Click(&routed(move |_| with(|window| run(window, id, list))))?;
            if enabled && first.is_none() {
                first = Some(item.cast::<Control>()?);
            }
        }
        if let Some(first) = first.filter(|_| is_by_keys) {
            made.Opened(&EventHandler::new(move |_, _| {
                reported(focus(&first));
                Ok(())
            }))?;
        }
        made.ShowAt(&self.in_list::<FrameworkElement>(&format!("{id}more"))?)
    }

    /// A row that looks like the one in the list, for under the pointer.
    pub fn copy_of_tool(&self, row: &ToolRow, list: List, width: f64, height: f64) -> Result<FrameworkElement> {
        let texts = self.texts();
        let inside = tools(std::slice::from_ref(row), list, &texts);
        let copy: FrameworkElement = load(&format!(
            "<Border Width=\"{width}\" Height=\"{height}\" HorizontalAlignment=\"Left\" VerticalAlignment=\"Top\" CornerRadius=\"4\" \
             BorderThickness=\"1\" IsHitTestVisible=\"False\" Background=\"{{ThemeResource PaneFill}}\" \
             BorderBrush=\"{{ThemeResource CardStroke}}\">{inside}</Border>"
        ))?;
        self.fill_tool(&copy, row, &texts)?;
        find::<UIElement>(&copy, &format!("{}grip", row.tool.id))?.SetOpacity(1.0)?;
        Ok(copy)
    }

    fn turn_tool(&self, id: &str, on: bool) -> Result<()> {
        if self.values().tool_is_on(id) == on {
            return Ok(());
        }
        let mut done = false;
        self.change(|values| {
            done = values.turn_tool(id, on);
            done
        })?;
        if !done {
            self.start.app.tell(words::TOOL_REQUIRED, words::KEEP_ONE_TOOL);
        }
        Ok(())
    }

    /// The keyboard stays on the tool that moved.
    pub fn move_tool(&self, id: &str, edit: impl FnOnce(&mut oddsnap_pages::Values) -> bool) -> Result<()> {
        self.change(edit)?;
        self.root.borrow().UpdateLayout()?;
        focus(&self.in_list(&format!("{id}more"))?)
    }

    /// Something in one of the lists of the page that is open.
    pub fn in_list<T: Interface>(&self, name: &str) -> Result<T> {
        let p = self.page.get();
        let page = self.built.borrow().get(&p).cloned().ok_or_else(windows_core::Error::empty)?;
        let mut last = Err(windows_core::Error::empty());
        for (_, list) in self.lists.borrow().keys().filter(|(of, _)| *of == p) {
            let made: FrameworkElement = find::<Panel>(&page, list)?.Children()?.GetAt(0)?.cast()?;
            last = find(&made, name);
            if last.is_ok() {
                break;
            }
        }
        last
    }

    pub fn show_tool(&self, id: &str) -> Result<()> {
        focus(&self.in_list(&format!("{id}keys"))?)?;
        to_middle(&self.in_list(id)?)
    }

    /// A click on a button picks it, and the next click says where it goes.
    fn pick(&self, button: Button, how: FocusState) -> Result<()> {
        match self.picked.take() {
            Some(picked) if picked == button => self.refresh()?,
            Some(picked) => {
                let slot = self.values().button_place(button);
                match slot {
                    Some(slot) => self.put(picked, Some(slot), how)?,
                    None => self.picked.set(Some(button)),
                }
                self.refresh()?;
            }
            None => {
                self.picked.set(Some(button));
                self.refresh()?;
            }
        }
        self.focus_button(button, how)
    }

    /// After a click of the mouse without the frame of the keyboard. That would also show the words over it, and then the
    /// next click on it only takes those away.
    fn focus_button(&self, button: Button, how: FocusState) -> Result<()> {
        self.root.borrow().UpdateLayout()?;
        self.in_list::<Control>(&format!("b{}", number_of(button)))?.Focus(how)?;
        Ok(())
    }

    /// `None` takes it off the preview.
    fn put(&self, button: Button, slot: Option<Slot>, how: FocusState) -> Result<()> {
        self.picked.set(None);
        self.change(|values| {
            match slot {
                Some(slot) => values.place_button(button, slot),
                None => values.show_button(button, false),
            }
            true
        })?;
        self.focus_button(button, how)
    }

    /// The button itself follows the pointer.
    fn drag_button(&self, button: Button, element: &UIElement, pointer: &PointerRoutedEventArgs) -> Result<()> {
        let now = pointer.GetCurrentPoint(&self.room()?)?;
        let at = now.Position()?;
        let is_held = now.Properties()?.IsLeftButtonPressed()?;
        let Some(mut moving) = self.moving.get().filter(|moving| is_held && moving.button == button) else {
            // The mouse was pressed somewhere else, and only comes by. The button that was pressed keeps the pointer.
            if is_held && !element.PointerCaptures().and_then(|held| held.Size()).is_ok_and(|count| count > 0) {
                return Ok(());
            }
            self.moving.set(Some(Moving { button, from: at, to: at, step: if is_held { Step::Waits } else { Step::Over } }));
            return Ok(());
        };
        let (mut x, mut y) = (at.X - moving.from.X, at.Y - moving.from.Y);
        if moving.step == Step::Over {
            if !element.PointerCaptures().and_then(|held| held.Size()).is_ok_and(|count| count > 0) {
                return Ok(());
            }
            moving.step = Step::Waits;
            // The last bit of the way to the button is not a drag, or a quick click would be one. More than that is: a fast
            // hand can be outside of the button already.
            if x.abs() < 6.0 && y.abs() < 6.0 {
                (moving.from, x, y) = (at, 0.0, 0.0);
            }
            self.moving.set(Some(moving));
        }
        if moving.step == Step::Cancelled || moving.step == Step::Waits && x.abs() < 2.0 && y.abs() < 2.0 {
            return Ok(());
        }
        if moving.step == Step::Waits {
            moving.step = Step::Moves;
            self.picked.set(None);
        }
        moving.to = at;
        let begins = self.moving.replace(Some(moving)).is_some_and(|before| before.step == Step::Waits);
        if begins {
            // Else letting go would also press it.
            element.ReleasePointerCaptures()?;
            element.CapturePointer(&pointer.Pointer()?)?;
        }
        element.SetTranslation(Vector3 { X: x, Y: y, Z: 0.0 })
    }

    pub fn moves_button(&self) -> bool {
        self.moving.get().is_some_and(|moving| moving.step == Step::Moves)
    }

    /// Where it is now. Without `keep` it goes back, and nothing more happens until the mouse is let go.
    pub fn drop_button(&self, keep: bool) -> Result<()> {
        let Some(moving) = self.moving.take().filter(|moving| moving.step == Step::Moves) else { return Ok(()) };
        self.in_list::<UIElement>(&format!("b{}", number_of(moving.button)))?.SetTranslation(Vector3::default())?;
        if !keep {
            self.moving.set(Some(Moving { step: Step::Cancelled, ..moving }));
            return Ok(());
        }
        for name in ["preview", "unused"] {
            let place: FrameworkElement = self.in_list(name)?;
            let corner = corner(&place.cast()?, &self.room()?)?;
            let (x, y) = (moving.to.X - corner.X, moving.to.Y - corner.Y);
            if (0.0..place.ActualWidth()?).contains(&f64::from(x)) && (0.0..place.ActualHeight()?).contains(&f64::from(y)) {
                return self.put(moving.button, (name == "preview").then(|| nearest(x, y)), FocusState::Pointer);
            }
        }
        self.refresh()
    }

    fn put_picked(&self, slot: Option<Slot>, how: FocusState) -> Result<()> {
        self.picked.get().map_or(Ok(()), |button| self.put(button, slot, how))
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Step {
    /// Nothing is held yet.
    Over,
    Waits,
    Moves,
    Cancelled,
}

/// A button of the preview under the pointer, which can be dragged. Its places are in the room of the page.
#[derive(Clone, Copy)]
pub struct Moving {
    button: Button,
    from: Point,
    to: Point,
    step: Step,
}

/// The place that is closest to where a button was let go.
fn nearest(x: f32, y: f32) -> Slot {
    let far = |slot: Slot| {
        let (left, top) = slot.place(PREVIEW.0, PREVIEW.1);
        (x - left as f32 - 16.0).powi(2) + (y - top as f32 - 16.0).powi(2)
    };
    SPOTS.iter().map(|(slot, _)| *slot).min_by(|a, b| far(*a).total_cmp(&far(*b))).unwrap_or(Slot::TopLeft)
}

/// How a button that was just pressed got the keyboard. A screen reader presses without that.
fn pressed_with(button: &IInspectable) -> Result<FocusState> {
    let state = button.cast::<Control>()?.FocusState()?;
    Ok(if state == FocusState::Pointer { state } else { FocusState::Keyboard })
}

fn listen_to_buttons(made: &FrameworkElement) -> Result<()> {
    for (n, button) in BUTTONS.iter().map(|b| b.button).enumerate() {
        let Ok(element) = find::<ButtonBase>(made, &format!("b{n}")) else { continue };
        on_click(&element, move |pressed| with(|window| window.pick(button, pressed_with(&pressed)?)))?;
        // Not the dragging of XAML: that does nothing when OddSnap runs as administrator.
        element.PointerMoved(&PointerEventHandler::new(move |element, pointer: Ref<PointerRoutedEventArgs>| {
            let (element, pointer) = (element.ok()?.cast::<UIElement>()?, pointer.ok()?);
            reported(with(|window| window.drag_button(button, &element, pointer)));
            Ok(())
        }))?;
        element.PointerCaptureLost(&PointerEventHandler::new(|_, _| {
            // The first one is from when the drag begins, and the mouse is still held then.
            if !left_is_down() {
                reported(with(|window| window.drop_button(true)));
            }
            Ok(())
        }))?;
    }
    for (n, (slot, _)) in SPOTS.iter().enumerate() {
        if let Ok(spot) = find::<ButtonBase>(made, &format!("s{n}")) {
            on_click(&spot, |pressed| with(|window| window.put_picked(Some(*slot), pressed_with(&pressed)?)))?;
        }
    }
    if let Ok(off) = find::<ButtonBase>(made, "off") {
        on_click(&off, |pressed| with(|window| window.put_picked(None, pressed_with(&pressed)?)))?;
    }
    Ok(())
}
