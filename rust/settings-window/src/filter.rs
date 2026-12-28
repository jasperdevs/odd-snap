//! A long list that gets shorter while someone types a part of a name or of a code. The lists of Windows cannot do that.

use crate::bindings::*;
use crate::page::quoted;
use crate::xaml::{boxed, find, focus, reported, set_text, show};
use oddsnap_pages::matching;
use windows_collections::IVectorView;
use windows_core::{IInspectable, Interface, Ref, Result, HSTRING};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_RETURN};

/// Each is its text and its code.
pub type Choices = Vec<(String, String)>;

/// `common` is the name of the button and what a screen reader says. `none` is there when nothing is left.
pub fn write(name: &str, common: &str, none: &str) -> String {
    let none = quoted(none);
    format!(
        "<Button {common} MinWidth=\"160\" MaxWidth=\"280\" HorizontalAlignment=\"Stretch\" HorizontalContentAlignment=\"Stretch\">\
         <Button.Flyout><Flyout x:Name=\"{name}open\" Placement=\"Bottom\"><StackPanel Width=\"260\">\
         <TextBox x:Name=\"{name}find\" IsSpellCheckEnabled=\"False\" Margin=\"0,0,0,8\"/>\
         <TextBlock x:Name=\"{name}none\" Style=\"{{StaticResource Small}}\" Margin=\"4,4,4,8\" Visibility=\"Collapsed\" Text=\"{none}\" \
         AutomationProperties.LiveSetting=\"Polite\"/>\
         <ListView x:Name=\"{name}list\" SelectionMode=\"Single\" SingleSelectionFollowsFocus=\"False\" IsItemClickEnabled=\"True\" \
         MaxHeight=\"320\"/></StackPanel></Flyout></Button.Flyout>\
         <Grid ColumnSpacing=\"8\"><Grid.ColumnDefinitions><ColumnDefinition/><ColumnDefinition Width=\"Auto\"/></Grid.ColumnDefinitions>\
         <TextBlock x:Name=\"{name}text\" Style=\"{{StaticResource Text}}\" TextWrapping=\"NoWrap\" TextTrimming=\"CharacterEllipsis\"/>\
         <TextBlock Grid.Column=\"1\" Style=\"{{StaticResource Icon}}\" FontSize=\"12\" Text=\"&#xE70D;\"/></Grid></Button>"
    )
}

pub fn show_chosen(root: &FrameworkElement, name: &str, label: &str) -> Result<()> {
    set_text(&find(root, &format!("{name}text"))?, label)?;
    AutomationProperties::SetHelpText(&find::<UIElement>(root, name)?, &HSTRING::from(label))
}

fn as_pairs(all: &Choices) -> impl Iterator<Item = (&str, &str)> {
    all.iter().map(|(label, code)| (&**label, &**code))
}

/// `find_it` gives what the list is in and all its choices, and `choose` gets the place of one. Both look for the
/// window again each time, so the controls never keep it alive.
pub fn listen(
    root: &FrameworkElement,
    name: String,
    find_it: impl Fn() -> Option<(FrameworkElement, Choices)> + Clone + Send + 'static,
    choose: impl Fn(usize) -> Result<()> + Clone + Send + 'static,
) -> Result<()> {
    let picked = {
        let (find_it, name) = (find_it.clone(), name.clone());
        // What was clicked, or without that the first in the list.
        move |label: Option<String>| -> Result<()> {
            let Some((root, all)) = find_it() else { return Ok(()) };
            let place = match label {
                Some(label) => all.iter().position(|(other, _)| *other == label),
                None => {
                    let typed = find::<TextBox>(&root, &format!("{name}find"))?.Text()?.to_string();
                    matching(as_pairs(&all), &typed).first().copied()
                }
            };
            let Some(place) = place else { return Ok(()) };
            find::<FlyoutBase>(&root, &format!("{name}open"))?.Hide()?;
            choose(place)
        }
    };
    let field: TextBox = find(root, &format!("{name}find"))?;
    let list: ListViewBase = find(root, &format!("{name}list"))?;
    let flyout: FlyoutBase = find(root, &format!("{name}open"))?;
    let fill = {
        let (find_it, name) = (find_it.clone(), name.clone());
        move || find_it().map_or(Ok(()), |(root, all)| fill(&root, &name, &all))
    };
    {
        let (find_it, name, fill) = (find_it.clone(), name.clone(), fill.clone());
        flyout.Opening(&EventHandler::new(move |_, _| {
            let Some((root, _)) = find_it() else { return Ok(()) };
            reported(find::<TextBox>(&root, &format!("{name}find")).and_then(|field| field.SetText(&HSTRING::new())));
            reported(fill());
            Ok(())
        }))?;
    }
    {
        let (find_it, name) = (find_it.clone(), name.clone());
        flyout.Opened(&EventHandler::new(move |_, _| {
            let Some((root, _)) = find_it() else { return Ok(()) };
            reported(find(&root, &format!("{name}find")).and_then(|field| focus(&field)));
            Ok(())
        }))?;
    }
    field.TextChanged(&TextChangedEventHandler::new(move |_, _| {
        reported(fill());
        Ok(())
    }))?;
    {
        let picked = picked.clone();
        field.PreviewKeyDown(&KeyEventHandler::new(move |_, key: Ref<KeyRoutedEventArgs>| {
            let key = key.ok()?;
            let pressed = key.Key()?.0 as u16;
            if pressed == VK_RETURN {
                key.SetHandled(true)?;
                reported(picked(None));
            } else if pressed == VK_DOWN {
                key.SetHandled(true)?;
                if let Some((root, _)) = find_it() {
                    reported(find(&root, &format!("{name}list")).and_then(|list| focus(&list)));
                }
            }
            Ok(())
        }))?;
    }
    list.ItemClick(&ItemClickEventHandler::new(move |_, clicked: Ref<ItemClickEventArgs>| {
        let label = clicked.ok()?.ClickedItem()?.cast::<IReference<HSTRING>>()?.Value()?.to_string();
        reported(picked(Some(label)));
        Ok(())
    }))?;
    Ok(())
}

fn fill(root: &FrameworkElement, name: &str, all: &Choices) -> Result<()> {
    let typed = find::<TextBox>(root, &format!("{name}find"))?.Text()?.to_string();
    let chosen = find::<TextBlock>(root, &format!("{name}text"))?.Text()?.to_string();
    let shown = matching(as_pairs(all), &typed);
    let items = shown.iter().map(|place| boxed(&all[*place].0).map(Some)).collect::<Result<Vec<Option<IInspectable>>>>()?;
    let at = shown.iter().position(|place| all[*place].0 == chosen);
    let list: ListViewBase = find(root, &format!("{name}list"))?;
    list.SetItemsSource(&IVectorView::<IInspectable>::from(items.clone()))?;
    if let Some(at) = at {
        list.SetSelectedIndex(at as i32)?;
        list.ScrollIntoView(items[at].as_ref())?;
    }
    show(&list, !shown.is_empty())?;
    show(&find::<UIElement>(root, &format!("{name}none"))?, shown.is_empty())
}
