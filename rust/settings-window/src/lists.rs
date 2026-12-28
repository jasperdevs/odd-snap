//! The tools with their shortcuts, and where the buttons of a preview are.

use crate::bindings::*;
use crate::page::{own_picture, quoted};
use crate::window::{with, Window};
use crate::xaml::{find, focus, load, on_click, reported, routed, to_middle};
use oddsnap_core::preview_buttons::{Button, Slot};
use oddsnap_core::tools::icon_of;
use oddsnap_languages::Texts;
use oddsnap_pages::{words, List, ToolRow, BUTTONS, DRAG_HERE, DROP_HERE, SPOTS};
use std::fmt::Write;
use windows_core::{Interface, Ref, Result, HSTRING};

/// The preview in the picture, in the same proportions as a real one.
const PREVIEW: (i32, i32) = (320, 180);

fn spoken(texts: &Texts, what: &str, of: &str) -> String {
    quoted(&format!("{}: {of}", texts.translate(what)))
}

/// The rows of the tools, without what is on and their shortcuts: those can change while the rows stay.
fn tools(rows: &[ToolRow], list: List, texts: &Texts) -> String {
    let mut text = String::from("<StackPanel>");
    for (n, row) in rows.iter().enumerate() {
        let (id, label) = (row.tool.id, texts.translate(row.tool.label));
        let title = quoted(&label);
        write!(
            text,
            "<Border x:Name=\"{id}\" MinHeight=\"44\" Padding=\"16,4,8,4\" BorderThickness=\"0,{},0,0\" \
             BorderBrush=\"{{ThemeResource LineFill}}\"><Grid><Grid.ColumnDefinitions><ColumnDefinition Width=\"Auto\"/>\
             <ColumnDefinition/><ColumnDefinition Width=\"Auto\"/><ColumnDefinition Width=\"60\"/><ColumnDefinition \
             Width=\"Auto\"/></Grid.ColumnDefinitions><Border Margin=\"0,0,16,0\">{}</Border>\
             <TextBlock Grid.Column=\"1\" Style=\"{{StaticResource Text}}\" VerticalAlignment=\"Center\" Text=\"{title}\"/>\
             <Button x:Name=\"{id}keys\" Grid.Column=\"2\" MinWidth=\"120\" Margin=\"8,0\" FlowDirection=\"LeftToRight\" \
             AutomationProperties.Name=\"{}\"/>",
            i32::from(n > 0),
            own_picture(icon_of(id)),
            spoken(texts, words::SHORTCUTS, &label),
        )
        .unwrap();
        if row.on.is_some() {
            write!(
                text,
                "<ToggleSwitch x:Name=\"{id}on\" Grid.Column=\"3\" HorizontalAlignment=\"Right\" OnContent=\"\" OffContent=\"\" \
                 Margin=\"0,0,-6,0\" AutomationProperties.Name=\"{}\"/>",
                spoken(texts, words::ENABLE_TOOL, &label)
            )
            .unwrap();
        }
        let item = |name: &str, label: &str| {
            format!("<MenuFlyoutItem x:Name=\"{id}{name}\" Text=\"{}\"/>", quoted(&texts.translate(label)))
        };
        let mut items = String::new();
        if list != List::OtherShortcuts {
            items += &item("up", words::MOVE_UP);
            items += &item("down", words::MOVE_DOWN);
            items += &item("pin", if list == List::ToolbarTools { words::MOVE_TO_MORE } else { words::PIN });
            items += "<MenuFlyoutSeparator/>";
        }
        items += &item("change", words::CHANGE_SHORTCUT);
        items += &item("clear", words::CLEAR_SHORTCUT);
        write!(
            text,
            "<Button x:Name=\"{id}more\" Grid.Column=\"4\" Style=\"{{StaticResource Quiet}}\" Content=\"&#xE712;\" \
             ToolTipService.ToolTip=\"{}\" AutomationProperties.Name=\"{}\"><Button.Flyout><MenuFlyout>{items}</MenuFlyout>\
             </Button.Flyout></Button></Grid></Border>",
            quoted(&texts.translate(words::MORE_OPTIONS)),
            spoken(texts, words::MORE_OPTIONS, &label)
        )
        .unwrap();
    }
    text + "</StackPanel>"
}

fn label_of(button: Button) -> &'static str {
    BUTTONS.iter().find(|b| b.button == button).map_or("", |b| b.label)
}

fn number_of(button: Button) -> usize {
    BUTTONS.iter().position(|b| b.button == button).unwrap_or(0)
}

/// A small preview with its buttons. While one is picked, the free places are there too.
fn preview(at: &dyn Fn(Slot) -> Option<Button>, picked: Option<Button>, texts: &Texts) -> String {
    let mut text = format!(
        "<Border HorizontalAlignment=\"Center\" CornerRadius=\"8\" Background=\"{{ThemeResource TagFill}}\" \
         BorderBrush=\"{{ThemeResource PaneStroke}}\" BorderThickness=\"1\"><Canvas x:Name=\"preview\" Width=\"{}\" Height=\"{}\" \
         Background=\"Transparent\" AllowDrop=\"True\" FlowDirection=\"LeftToRight\">",
        PREVIEW.0, PREVIEW.1
    );
    for (n, (slot, place)) in SPOTS.iter().enumerate() {
        let (x, y) = slot.place(PREVIEW.0, PREVIEW.1);
        let common = format!("Canvas.Left=\"{x}\" Canvas.Top=\"{y}\" Width=\"32\" Height=\"32\" Padding=\"0\"");
        match at(*slot) {
            Some(button) => {
                let label = quoted(&texts.format(words::BUTTON, &[(&*texts.translate(label_of(button))).into()]));
                let edge = if picked == Some(button) { "Accent" } else { "ControlStroke" };
                write!(
                    text,
                    "<Button x:Name=\"b{}\" {common} CanDrag=\"True\" Background=\"{{ThemeResource PaneFill}}\" \
                     BorderBrush=\"{{ThemeResource {edge}}}\" ToolTipService.ToolTip=\"{label}\" \
                     AutomationProperties.Name=\"{label}\" AutomationProperties.HelpText=\"{}\">{}</Button>",
                    number_of(button),
                    quoted(&texts.translate(words::CHOOSE_SPOT)),
                    own_picture(button.icon())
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
        "<Grid x:Name=\"unused\" Background=\"Transparent\" AllowDrop=\"True\" MinHeight=\"40\"><StackPanel Spacing=\"4\">",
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
        let edge = if picked == Some(*button) { "Accent" } else { "ControlStroke" };
        write!(
            text,
            "<Button x:Name=\"b{}\" CanDrag=\"True\" HorizontalAlignment=\"Stretch\" HorizontalContentAlignment=\"Left\" \
             Margin=\"0,0,4,4\" Padding=\"8,2\" BorderBrush=\"{{ThemeResource {edge}}}\" AutomationProperties.Name=\"{}\" \
             AutomationProperties.HelpText=\"{}\"><StackPanel Orientation=\"Horizontal\" Spacing=\"8\">{}\
             <TextBlock Style=\"{{StaticResource Small}}\" VerticalAlignment=\"Center\" TextWrapping=\"NoWrap\" \
             Text=\"{}\"/></StackPanel></Button>",
            number_of(*button),
            quoted(&texts.format(words::NOT_SHOWN, &[(&*label).into()])),
            quoted(&texts.translate(words::CHOOSE_SPOT)),
            own_picture(button.icon()),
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
            place.Children()?.Clear()?;
            place.Children()?.Append(&made)?;
            self.lists.borrow_mut().insert(key, new);
        }
        let made: FrameworkElement = place.Children()?.GetAt(0)?.cast()?;
        let last = rows.len().wrapping_sub(1);
        for (n, row) in rows.iter().enumerate() {
            self.fill_tool(&made, row, list, (n, last), &texts)?;
        }
        Ok(())
    }

    fn fill_tool(&self, made: &FrameworkElement, row: &ToolRow, list: List, (n, last): (usize, usize), texts: &Texts) -> Result<()> {
        let id = row.tool.id;
        if let Some(on) = row.on {
            let switch: ToggleSwitch = find(made, &format!("{id}on"))?;
            if switch.IsOn()? != on {
                switch.SetIsOn(on)?;
            }
        }
        self.show_shortcut(&find(made, &format!("{id}keys"))?, id, texts)?;
        let has_keys = row.shortcut.1 != 0;
        let change = if has_keys { words::CHANGE_SHORTCUT } else { words::ADD_SHORTCUT };
        find::<MenuFlyoutItem>(made, &format!("{id}change"))?.SetText(&HSTRING::from(&*texts.translate(change)))?;
        let mut states = vec![("clear", has_keys)];
        if list != List::OtherShortcuts {
            // Select is always the first on the toolbar.
            let first = usize::from(list == List::ToolbarTools);
            let is_free = id != "select";
            states.extend([("up", is_free && n > first), ("down", is_free && n < last), ("pin", is_free)]);
        }
        for (name, enabled) in states {
            find::<Control>(made, &format!("{id}{name}"))?.SetIsEnabled(enabled)?;
        }
        Ok(())
    }

    fn listen_to_tool(&self, made: &FrameworkElement, id: &'static str, list: List) -> Result<()> {
        if let Ok(switch) = find::<ToggleSwitch>(made, &format!("{id}on")) {
            switch.Toggled(&routed(move |switch| {
                let on = switch.cast::<ToggleSwitch>()?.IsOn()?;
                with(|window| window.turn_tool(id, on))
            }))?;
        }
        let keys: ButtonBase = find(made, &format!("{id}keys"))?;
        self.listen_for_shortcut(&keys, id)?;
        let item = |name: &str, run: fn(&Window, &'static str, List) -> Result<()>| {
            let item: MenuFlyoutItem = find(made, &format!("{id}{name}"))?;
            item.Click(&routed(move |_| with(|window| run(window, id, list))))?;
            Ok(())
        };
        if list != List::OtherShortcuts {
            item("up", |window, id, _| window.move_tool(id, |values| values.move_tool(id, -1)))?;
            item("down", |window, id, _| window.move_tool(id, |values| values.move_tool(id, 1)))?;
            item("pin", |window, id, list| {
                window.move_tool(id, |values| {
                    values.pin_tool(id, list == List::MoreTools);
                    true
                })
            })?;
        }
        item("change", |window, id, _| {
            let keys: ContentControl = window.in_list(&format!("{id}keys"))?;
            focus(&keys.cast()?)?;
            window.hear(id, keys)
        })?;
        item("clear", |window, id, _| {
            window.change(|values| {
                values.set_shortcut(id, 0, 0);
                true
            })
        })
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
    fn move_tool(&self, id: &str, edit: impl FnOnce(&mut oddsnap_pages::Values) -> bool) -> Result<()> {
        self.change(edit)?;
        self.root.borrow().UpdateLayout()?;
        focus(&self.in_list(&format!("{id}more"))?)
    }

    /// Something in one of the lists of the page that is open.
    fn in_list<T: Interface>(&self, name: &str) -> Result<T> {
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
    fn pick(&self, button: Button) -> Result<()> {
        match self.picked.take() {
            Some(picked) if picked == button => self.refresh()?,
            Some(picked) => {
                let slot = self.values().button_place(button);
                match slot {
                    Some(slot) => self.put(picked, Some(slot))?,
                    None => self.picked.set(Some(button)),
                }
                self.refresh()?;
            }
            None => {
                self.picked.set(Some(button));
                self.refresh()?;
            }
        }
        self.root.borrow().UpdateLayout()?;
        focus(&self.in_list(&format!("b{}", number_of(button)))?)
    }

    /// `None` takes it off the preview.
    fn put(&self, button: Button, slot: Option<Slot>) -> Result<()> {
        self.picked.set(None);
        self.change(|values| {
            match slot {
                Some(slot) => values.place_button(button, slot),
                None => values.show_button(button, false),
            }
            true
        })?;
        self.root.borrow().UpdateLayout()?;
        focus(&self.in_list(&format!("b{}", number_of(button)))?)
    }

    fn put_picked(&self, slot: Option<Slot>) -> Result<()> {
        self.picked.get().map_or(Ok(()), |button| self.put(button, slot))
    }
}

/// The place that is closest to where a button was let go.
fn nearest(x: f32, y: f32) -> Slot {
    let far = |slot: Slot| {
        let (left, top) = slot.place(PREVIEW.0, PREVIEW.1);
        (x - left as f32 - 16.0).powi(2) + (y - top as f32 - 16.0).powi(2)
    };
    SPOTS.iter().map(|(slot, _)| *slot).min_by(|a, b| far(*a).total_cmp(&far(*b))).unwrap_or(Slot::TopLeft)
}

fn listen_to_buttons(made: &FrameworkElement) -> Result<()> {
    for (n, button) in BUTTONS.iter().map(|b| b.button).enumerate() {
        let Ok(element) = find::<ButtonBase>(made, &format!("b{n}")) else { continue };
        on_click(&element, move |_| with(|window| window.pick(button)))?;
        // The rows stay as they are while it is dragged: without the button there would be nothing to drag.
        element.DragStarting(&TypedEventHandler::new(move |_, _| {
            reported(with(|window| {
                window.picked.set(Some(button));
                Ok(())
            }));
            Ok(())
        }))?;
    }
    for (n, (slot, _)) in SPOTS.iter().enumerate() {
        if let Ok(spot) = find::<ButtonBase>(made, &format!("s{n}")) {
            on_click(&spot, |_| with(|window| window.put_picked(Some(*slot))))?;
        }
    }
    if let Ok(off) = find::<ButtonBase>(made, "off") {
        on_click(&off, |_| with(|window| window.put_picked(None)))?;
    }
    for name in ["preview", "unused"] {
        let Ok(place) = find::<UIElement>(made, name) else { continue };
        place.DragOver(&DragEventHandler::new(|_, drag: Ref<DragEventArgs>| {
            drag.ok()?.SetAcceptedOperation(DataPackageOperation::Move)
        }))?;
        place.Drop(&DragEventHandler::new(move |place, drag: Ref<DragEventArgs>| {
            let at = drag.ok()?.GetPosition(&place.ok()?.cast::<UIElement>()?)?;
            let slot = (name == "preview").then(|| nearest(at.X, at.Y));
            reported(with(|window| window.put_picked(slot)));
            Ok(())
        }))?;
    }
    Ok(())
}
