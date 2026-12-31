//! Writes the History page and its cards as XAML. What has a name in it is used by `history.rs`.

use crate::{logos, wheel};
use crate::page::quoted;
use oddsnap_gallery::{ago, code_name, code_shape, color_of, color_text, link_in, long_text, Code, Info, Menu, MenuItem, Tab, Uploads, Words};
use oddsnap_gallery::{Action, Dates};
use oddsnap_history::{Entry, Kind, Note};
use oddsnap_languages::Texts;
use std::fmt::Write;

/// The start of every name on the page, because the settings of History are on it too.
pub const CARDS: &str = "h_cards";

struct Spoken<'a>(&'a Texts);

impl Spoken<'_> {
    fn text(&self, text: &str) -> String {
        quoted(&self.0.translate(text))
    }

    /// The tip, the name and the help of a control. An empty one is left out.
    fn all(&self, tip: &str, name: &str, help: &str) -> String {
        said(&self.0.translate(tip), &self.0.translate(name), &self.0.translate(help))
    }
}

/// These are in the language of the user already.
pub fn said(tip: &str, name: &str, help: &str) -> String {
    let mut text = String::new();
    for (what, says) in [("ToolTipService.ToolTip", tip), ("AutomationProperties.Name", name), ("AutomationProperties.HelpText", help)] {
        if !says.is_empty() {
            write!(text, " {what}=\"{}\"", quoted(says)).unwrap();
        }
    }
    text
}

/// The page: the captures, and `settings`, which is what other pages have only.
pub fn frame(settings: &str, texts: &Texts) -> String {
    let t = Spoken(texts);
    let choices = |all: &[Words]| {
        all.iter().fold(String::new(), |list, w| {
            list + &format!("<ComboBoxItem Content=\"{}\"{}/>", t.text(w.label), t.all(w.tip, w.name, w.help))
        })
    };
    let check = |name: &str, label: &str, tip: &str, says: &str, help: &str| {
        format!("<ToggleMenuFlyoutItem x:Name=\"{name}\" Text=\"{}\"{}/>", t.text(label), t.all(tip, says, help))
    };
    let filters = [
        check("h_by_name", "File name", "Search screenshot file names", "Search file names", "Include screenshot file names in History search results."),
        check("h_by_text", "OCR text", "Search recognized screenshot text", "Search OCR text", "Include recognized text from indexed screenshots in History search results."),
        "<MenuFlyoutSeparator/>".into(),
        check("h_exact", "Exact match", "Require exact phrase/token matches", "Exact match search", "Only show History search results that match the exact phrase or token."),
    ]
    .concat();
    format!(
        "<Grid><Grid.RowDefinitions><RowDefinition Height=\"Auto\"/><RowDefinition/></Grid.RowDefinitions>\
         <Grid Margin=\"24,0,24,8\"><StackPanel Orientation=\"Horizontal\" Spacing=\"2\">\
         <RadioButton x:Name=\"h_to_captures\" Style=\"{{StaticResource SubTab}}\" GroupName=\"HistorySub\" IsChecked=\"True\" Content=\"{captures}\"/>\
         <RadioButton x:Name=\"h_to_settings\" Style=\"{{StaticResource SubTab}}\" GroupName=\"HistorySub\" Content=\"{own}\"/></StackPanel>\
         <StackPanel x:Name=\"h_buttons\" Orientation=\"Horizontal\" HorizontalAlignment=\"Right\" Spacing=\"8\">\
         <Button x:Name=\"h_select\"/><Button x:Name=\"h_delete\" Foreground=\"{{ThemeResource DangerText}}\"/></StackPanel></Grid>\
         <Grid x:Name=\"h_captures\" Grid.Row=\"1\"><Grid.RowDefinitions><RowDefinition Height=\"Auto\"/><RowDefinition Height=\"Auto\"/>\
         <RowDefinition Height=\"Auto\"/><RowDefinition/><RowDefinition Height=\"Auto\"/></Grid.RowDefinitions>\
         <Grid Margin=\"24,0,24,8\" ColumnSpacing=\"8\"><Grid.ColumnDefinitions><ColumnDefinition Width=\"41*\" MaxWidth=\"220\"/>\
         <ColumnDefinition Width=\"52*\" MaxWidth=\"220\"/><ColumnDefinition Width=\"47*\" MaxWidth=\"220\"/></Grid.ColumnDefinitions>\
         <ComboBox x:Name=\"h_tab\" MinWidth=\"0\" HorizontalAlignment=\"Stretch\" SelectedIndex=\"0\"{of_tab}>{tabs}</ComboBox>\
         <ComboBox x:Name=\"h_uploads\" Grid.Column=\"1\" MinWidth=\"0\" HorizontalAlignment=\"Stretch\" SelectedIndex=\"0\">{uploads}</ComboBox>\
         <ComboBox x:Name=\"h_provider\" Grid.Column=\"2\" MinWidth=\"0\" HorizontalAlignment=\"Stretch\"/></Grid>\
         <Grid x:Name=\"h_searching\" Grid.Row=\"1\" Margin=\"24,0,24,8\" ColumnSpacing=\"8\"><Grid.ColumnDefinitions><ColumnDefinition/>\
         <ColumnDefinition Width=\"Auto\"/></Grid.ColumnDefinitions><TextBox x:Name=\"h_search\" IsSpellCheckEnabled=\"False\"/>\
         <Button x:Name=\"h_filters\" Grid.Column=\"1\" Content=\"{filter}\"{of_filter}><Button.Flyout>\
         <MenuFlyout Placement=\"Bottom\">{filters}</MenuFlyout></Button.Flyout></Button></Grid>\
         <StackPanel Grid.Row=\"2\" Margin=\"24,0,24,0\"><Button x:Name=\"h_index\" Margin=\"0,0,0,8\" Visibility=\"Collapsed\"/>\
         <ProgressBar x:Name=\"h_busy\" Width=\"112\" HorizontalAlignment=\"Left\" Margin=\"0,0,0,8\" Visibility=\"Collapsed\"/></StackPanel>\
         <ScrollViewer x:Name=\"h_scroll\" Grid.Row=\"3\" IsTabStop=\"False\" HorizontalScrollMode=\"Disabled\" \
         VerticalScrollBarVisibility=\"Auto\" TabFocusNavigation=\"Local\"><Grid x:Name=\"{area}\" Background=\"Transparent\"><Canvas x:Name=\"{CARDS}\" Margin=\"24,0,24,16\" \
         HorizontalAlignment=\"Left\" VerticalAlignment=\"Top\"/></Grid></ScrollViewer>\
         <StackPanel x:Name=\"h_empty\" Grid.Row=\"3\" MaxWidth=\"300\" HorizontalAlignment=\"Center\" VerticalAlignment=\"Center\" \
         Margin=\"0,0,0,40\" Visibility=\"Collapsed\"><TextBlock x:Name=\"h_empty_title\" Style=\"{{StaticResource Section}}\" \
         TextAlignment=\"Center\" AutomationProperties.LiveSetting=\"Polite\"/><TextBlock x:Name=\"h_empty_detail\" \
         Style=\"{{StaticResource Text}}\" Foreground=\"{{ThemeResource TextSecond}}\" TextAlignment=\"Center\" Margin=\"0,8,0,0\"/>\
         <Button x:Name=\"h_retry\" Content=\"{retry}\" HorizontalAlignment=\"Center\" Margin=\"0,12,0,0\"/></StackPanel>\
         <StackPanel Grid.Row=\"4\" Orientation=\"Horizontal\" Spacing=\"12\" Margin=\"24,4,24,8\">\
         <TextBlock x:Name=\"h_count\" Style=\"{{StaticResource Small}}\"/><TextBlock x:Name=\"h_status\" Style=\"{{StaticResource Small}}\" \
         AutomationProperties.LiveSetting=\"Polite\"/></StackPanel></Grid>\
         <Grid x:Name=\"h_settings\" Grid.Row=\"1\" Visibility=\"Collapsed\">{settings}</Grid></Grid>",
        area = wheel::AREAS[1],
        captures = t.text("Captures"),
        own = t.text("Settings"),
        of_tab = t.all("Choose the history category", "History category", ""),
        tabs = choices(&Tab::ALL.map(Tab::words)),
        uploads = choices(&Uploads::ALL.map(Uploads::words)),
        filter = t.text("Filters"),
        of_filter = t.all("Choose image search sources and exact matching", "Image search filters", "Open search source and exact-match options for History."),
        retry = t.text("Retry"),
    )
}

pub fn day(title: &str) -> String {
    format!(
        "<Grid><TextBlock Style=\"{{StaticResource Section}}\" AutomationProperties.HeadingLevel=\"Level3\" VerticalAlignment=\"Center\" \
         Text=\"{}\"/></Grid>",
        quoted(title)
    )
}

/// Over a card: the frame of a selected one, and its sign in the corner at the start of the line.
fn over(texts: &Texts) -> String {
    let t = Spoken(texts);
    format!(
        "<Border x:Name=\"ring\" IsHitTestVisible=\"False\" BorderThickness=\"2\" CornerRadius=\"4\" \
         BorderBrush=\"{{ThemeResource Accent}}\" Visibility=\"Collapsed\"/>\
         <Grid x:Name=\"mark\" IsHitTestVisible=\"False\" Width=\"20\" Height=\"20\" Margin=\"8\" HorizontalAlignment=\"Left\" \
         VerticalAlignment=\"Top\" Visibility=\"Collapsed\"><Ellipse Fill=\"#991C1C1C\" Stroke=\"#E6FFFFFF\"/>\
         <Grid x:Name=\"chosen\"{}><Ellipse Fill=\"{{ThemeResource Accent}}\"/><TextBlock Style=\"{{StaticResource Icon}}\" FontSize=\"12\" \
         HorizontalAlignment=\"Center\" Foreground=\"{{ThemeResource AccentText}}\" Text=\"&#xE73E;\"/></Grid></Grid>",
        t.all("", "Selected history item", "This history item is selected.")
    )
}

const SIGN: &str = "<Border Background=\"#B3000000\" CornerRadius=\"4\" Padding=\"6,1,6,2\" Margin=\"8\"";

/// `details` is what the search index knows, for those who want to see it.
pub fn file(entry: &Entry, info: &Info, details: &str, picture: f64, texts: &Texts) -> String {
    let (fills, glyph) = match entry.kind {
        Kind::Sticker => ("Stretch=\"Uniform\"", '\u{e8b9}'),
        Kind::Video | Kind::Gif => ("Stretch=\"UniformToFill\"", '\u{e714}'),
        _ => ("Stretch=\"UniformToFill\"", '\u{e8b9}'),
    };
    let space = if entry.kind == Kind::Sticker { " Margin=\"8\"" } else { "" };
    let mut signs = String::new();
    if let Some(name) = &info.plays {
        write!(
            signs,
            "<Grid Width=\"36\" Height=\"36\" HorizontalAlignment=\"Center\" VerticalAlignment=\"Center\"{}><Ellipse Fill=\"#99000000\"/>\
             <TextBlock Style=\"{{StaticResource Icon}}\" FontSize=\"16\" HorizontalAlignment=\"Center\" Foreground=\"White\" \
             Text=\"&#xE768;\"/></Grid>",
            said("", name, "")
        )
        .unwrap();
    }
    let mut sign = |text: &str, side: &str, says: &str| {
        write!(
            signs,
            "{SIGN} HorizontalAlignment=\"{side}\" VerticalAlignment=\"Bottom\"><TextBlock Style=\"{{StaticResource Small}}\" \
             Foreground=\"White\" Text=\"{}\"{}/></Border>",
            quoted(text),
            said("", says, "")
        )
        .unwrap();
    };
    if let Some((text, says)) = &info.mark {
        sign(text, "Left", says);
    }
    if let Some((text, says)) = &info.provider {
        match info.logo {
            // `history.rs` puts the picture in it.
            Some(_) => write!(
                signs,
                "{SIGN} HorizontalAlignment=\"Right\" VerticalAlignment=\"Bottom\"{}>{}</Border>",
                said("", says, ""),
                logos::place("logo", 16)
            )
            .unwrap(),
            None => sign(text, "Right", says),
        }
    }
    let mut lines = String::new();
    for line in &info.lines {
        let ink = if line.is_error { " Foreground=\"{ThemeResource DangerText}\"" } else { "" };
        write!(
            lines,
            "<TextBlock Style=\"{{StaticResource Small}}\" Height=\"16\" TextWrapping=\"NoWrap\" TextTrimming=\"CharacterEllipsis\"{ink} Text=\"{}\"{}/>",
            quoted(&line.text),
            said("", &format!("{}: {}", line.name, line.text), "")
        )
        .unwrap();
    }
    let tip = if details.is_empty() { info.tip.clone() } else { format!("{}\n\n{details}", info.tip) };
    // A screen reader has to tell one card from the other.
    let name = format!("{}, {}", info.name, info.title);
    format!(
        "<Grid><Button x:Name=\"card\" Style=\"{{StaticResource CaptureCard}}\"{}><Grid><Grid.RowDefinitions><RowDefinition Height=\"{picture}\"/>\
         <RowDefinition/></Grid.RowDefinitions><Border CornerRadius=\"3,3,0,0\" Background=\"{{ThemeResource TagFill}}\"/>\
         <TextBlock x:Name=\"waits\" Style=\"{{StaticResource Icon}}\" HorizontalAlignment=\"Center\" \
         Foreground=\"{{ThemeResource TextSecond}}\" Text=\"{glyph}\"/><Border CornerRadius=\"3,3,0,0\" FlowDirection=\"LeftToRight\"{space}><Border.Background>\
         <ImageBrush x:Name=\"picture\" {fills}/></Border.Background></Border>{signs}\
         <StackPanel Grid.Row=\"1\" Margin=\"12,8,36,0\"><TextBlock Style=\"{{StaticResource Text}}\" Height=\"20\" TextWrapping=\"NoWrap\" \
         TextTrimming=\"CharacterEllipsis\" Text=\"{}\"/>{lines}</StackPanel></Grid></Button>\
         <Button x:Name=\"more\" Opacity=\"0\" Style=\"{{StaticResource Quiet}}\" Width=\"28\" Height=\"28\" MinHeight=\"0\" HorizontalAlignment=\"Right\" \
         VerticalAlignment=\"Top\" Margin=\"0,{},4,0\" Content=\"&#xE712;\"{}/>{}</Grid>",
        said(&tip, &name, &info.help),
        quoted(&info.title),
        picture + 5.0,
        said(&info.more_name, &info.more_name, &texts.translate("Press Enter or Space to open this history item's actions.")),
        over(texts)
    )
}

fn small_button(t: &Spoken, name: &str, label: &str, tip: &str, says: &str, help: &str) -> String {
    format!("<Button x:Name=\"{name}\" MinWidth=\"64\" Content=\"{}\"{}/>", t.text(label), t.all(tip, says, help))
}

/// The buttons are next to the card and not in it, or a screen reader would not find them.
fn note(card: &str, inside: &str, buttons: &str, below: bool, texts: &Texts) -> String {
    let at = if below { "Bottom" } else { "Center" };
    format!(
        "<Grid><Button x:Name=\"card\" Style=\"{{StaticResource CaptureCard}}\" Padding=\"12,8,8,8\"{card}>{inside}</Button>\
         <StackPanel x:Name=\"beside\" Orientation=\"Horizontal\" Spacing=\"8\" Margin=\"9\" HorizontalAlignment=\"Right\" \
         VerticalAlignment=\"{at}\">{buttons}</StackPanel>{}</Grid>",
        over(texts)
    )
}

pub fn text(one: &Note, is_opened: bool, dates: &dyn Dates, texts: &Texts) -> String {
    let t = Spoken(texts);
    let long = long_text(&one.text, texts);
    let is_opened = is_opened && long.is_long;
    let (shown, most) = match (is_opened, long.is_long) {
        (true, _) => (&one.text, ""),
        (_, true) => (&long.start, " MaxLines=\"4\""),
        _ => (&long.start, " MaxLines=\"8\""),
    };
    let when = ago(one.captured_at, dates, texts);
    let captured = texts.format("Captured {0}", &[(&*when).into()]);
    let direction = if oddsnap_core::read_text::direction(shown) == Some(true) { "RightToLeft" } else { "LeftToRight" };
    let inside = format!(
        "<Grid><TextBlock Style=\"{{StaticResource Text}}\" FontSize=\"12\" LineHeight=\"18\" LineStackingStrategy=\"BlockLineHeight\" \
         VerticalAlignment=\"Top\" TextTrimming=\"CharacterEllipsis\" FlowDirection=\"{direction}\" Margin=\"0,0,0,40\"{most} Text=\"{}\"{}/>\
         <TextBlock Style=\"{{StaticResource Small}}\" VerticalAlignment=\"Bottom\" Margin=\"0,0,0,8\" Text=\"{}\"{}/></Grid>",
        quoted(shown),
        said("", &texts.translate("Recognized text"), &long.help),
        quoted(&when),
        said("", &captured, "")
    );
    let mut buttons = String::new();
    if long.is_long {
        let (label, says) = if is_opened { ("Show less", "Show less text") } else { ("Show more", "Show more text") };
        buttons += &small_button(&t, "open", label, says, says, "");
    }
    buttons += &small_button(&t, "copy", "Copy all", "Copy all text", "Copy text history item", "Copy all text from this history item.");
    let help = "Press Enter or Space to copy this text item. In select mode, press Enter or Space to select it.";
    note(&said(&long.tip, &texts.translate("Text history item"), &texts.translate(help)), &inside, &buttons, true, texts)
}

pub fn color(one: &Note, dates: &dyn Dates, texts: &Texts) -> String {
    let t = Spoken(texts);
    let (hex, parts) = color_text(&one.text, texts);
    let (fill, about) = match color_of(&one.text) {
        Some([r, g, b]) => (format!("#{r:02X}{g:02X}{b:02X}"), texts.format("Preview of saved color {0}.", &[(&*hex).into()])),
        None => ("Transparent".into(), texts.format("Saved color value {0} could not be parsed.", &[(&*one.text).into()])),
    };
    let inside = format!(
        "<Grid><Grid.ColumnDefinitions><ColumnDefinition Width=\"Auto\"/><ColumnDefinition/></Grid.ColumnDefinitions>\
         <Ellipse Width=\"36\" Height=\"36\" VerticalAlignment=\"Center\" Margin=\"0,0,12,0\" Fill=\"{fill}\" \
         Stroke=\"{{ThemeResource ControlStroke}}\"{}/><StackPanel Grid.Column=\"1\" VerticalAlignment=\"Center\" Margin=\"0,0,80,0\">\
         <TextBlock Style=\"{{StaticResource Section}}\" FontFamily=\"Cascadia Code, Consolas\" FlowDirection=\"LeftToRight\" \
         HorizontalAlignment=\"Left\" TextWrapping=\"NoWrap\" Text=\"{}\"/><TextBlock Style=\"{{StaticResource Small}}\" \
         TextWrapping=\"NoWrap\" TextTrimming=\"CharacterEllipsis\" Text=\"{}\"/></StackPanel></Grid>",
        said("", &about, ""),
        quoted(&hex),
        quoted(&format!("{parts} \u{b7} {}", ago(one.captured_at, dates, texts)))
    );
    let help = "Press Enter or Space to copy this color. In select mode, press Enter or Space to select it.";
    // In the C# app this name is only there in English.
    let card = said(&texts.translate("Copy this color value"), &format!("Color history item {hex}"), &texts.translate(help));
    let copy = small_button(&t, "copy", "Copy", "Copy this color value", "Copy color value", "Copy this color value to the clipboard.");
    note(&card, &inside, &copy, false, texts)
}

pub fn code(one: &Note, dates: &dyn Dates, texts: &Texts) -> String {
    let t = Spoken(texts);
    let kind = code_name(&one.format);
    let of_kind = |text: &str| texts.format(text, &[kind.into()]);
    let wide = if code_shape(one) == Some(Code::Wide) { 88 } else { 56 };
    let (has_link, long) = (link_in(&one.text).is_some(), long_text(&one.text, texts));
    let inside = format!(
        "<Grid><Grid.ColumnDefinitions><ColumnDefinition Width=\"Auto\"/><ColumnDefinition/></Grid.ColumnDefinitions>\
         <Border Width=\"{wide}\" Height=\"56\" VerticalAlignment=\"Center\" Margin=\"0,0,12,0\" FlowDirection=\"LeftToRight\"{}><Border.Background>\
         <ImageBrush x:Name=\"picture\" Stretch=\"Uniform\"/></Border.Background></Border>\
         <StackPanel Grid.Column=\"1\" VerticalAlignment=\"Center\" Margin=\"0,0,{},0\"><TextBlock Style=\"{{StaticResource Text}}\" \
         FontSize=\"12\" LineHeight=\"16\" LineStackingStrategy=\"BlockLineHeight\" MaxLines=\"2\" TextTrimming=\"CharacterEllipsis\" \
         Text=\"{}\"/><TextBlock Style=\"{{StaticResource Small}}\" TextWrapping=\"NoWrap\" TextTrimming=\"CharacterEllipsis\" \
         Margin=\"0,4,0,0\" Text=\"{}\"/></StackPanel></Grid>",
        said("", &of_kind("{0} preview"), &of_kind("Preview image for this {0} history item.")),
        if has_link { 180 } else { 90 },
        quoted(&long.start),
        quoted(&format!("{kind} \u{b7} {}", ago(one.captured_at, dates, texts)))
    );
    let mut buttons = String::new();
    if has_link {
        buttons += &small_button(&t, "open", "Open", "Open this code URL", "Open code URL", "Open this QR/barcode URL in your default browser.");
    }
    buttons += &small_button(&t, "copy", "Copy", "Copy this QR/barcode text", "Copy code text", "Copy this QR/barcode text to the clipboard.");
    let help = "Press Enter or Space to copy this QR/barcode text. In select mode, press Enter or Space to select it.";
    let card = said(&texts.translate("Copy this QR/barcode text"), &of_kind("{0} history item"), &texts.translate(help));
    note(&card, &inside, &buttons, false, texts)
}

fn glyph(action: Action) -> Option<char> {
    Some(match action {
        Action::Copy | Action::CopyCapture => '\u{e8c8}',
        Action::OpenLink => '\u{e71b}',
        Action::Upload => '\u{e898}',
        Action::Edit => '\u{e70f}',
        Action::Pin => '\u{e718}',
        Action::Print => '\u{e749}',
        Action::ShowInFolder => '\u{e838}',
        Action::OpenFile => '\u{e8a7}',
        Action::Delete => '\u{e74d}',
        Action::CopyPath | Action::OpenIn(_) | Action::MakeSmaller => return None,
    })
}

/// A `MenuFlyout`. Its items are in the same order as in `menu`.
pub fn menu(menu: &[Menu]) -> String {
    let item = |one: &MenuItem| {
        let ink = if one.action == Action::Delete { " Foreground=\"{ThemeResource DangerText}\"" } else { "" };
        let icon = glyph(one.action).map_or(String::new(), |glyph| {
            format!("<MenuFlyoutItem.Icon><FontIcon FontFamily=\"{{StaticResource Icons}}\" Glyph=\"{glyph}\"/></MenuFlyoutItem.Icon>")
        });
        let enabled = if one.enabled { "" } else { " IsEnabled=\"False\"" };
        format!("<MenuFlyoutItem Text=\"{}\"{ink}{enabled}{}>{icon}</MenuFlyoutItem>", quoted(&one.label), said("", "", &one.help))
    };
    let mut items = String::new();
    for one in menu {
        items += &match one {
            Menu::Item(one) => item(one),
            Menu::Under(label, all) => {
                format!("<MenuFlyoutSubItem Text=\"{}\">{}</MenuFlyoutSubItem>", quoted(label), all.iter().map(item).collect::<String>())
            }
            Menu::Line => "<MenuFlyoutSeparator/>".into(),
        };
    }
    format!("<MenuFlyout>{items}</MenuFlyout>")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::page::tests::check;
    use crate::page::whole;
    use oddsnap_gallery::info;
    use oddsnap_history::Moment;
    use std::time::SystemTime;

    const NASTY: &str = "{a} \"b\" <c> & d\u{202e}\nnext";

    fn entry(kind: Kind) -> Entry {
        Entry {
            file_name: NASTY.into(), path: "C:\\made up\\<a>.png".into(), captured_at: Moment::local(SystemTime::now()), width: 1, height: 1, size: 5,
            kind, upload_url: Some("https://example.com/?a=1&b=\"2\"".into()), upload_provider: Some("<Im&gur>".into()), upload_error: None,
        }
    }

    #[test]
    fn everything_is_good_xaml_in_every_language() {
        let dates = &crate::WindowsDates;
        for language in &oddsnap_languages::LANGUAGES {
            let texts = Texts::new(language.code, "en");
            check(&whole(&frame("<Grid/>", &texts)));
            for kind in [Kind::Image, Kind::Gif, Kind::Video, Kind::Sticker] {
                for error in [None, Some(NASTY.to_owned())] {
                    let entry = Entry { upload_error: error, ..entry(kind) };
                    let info = info(&entry, "OCR ready", NASTY, dates, &texts);
                    check(&whole(&file(&entry, &info, NASTY, 100.0, &texts)));
                    check(&whole(&menu(&oddsnap_gallery::menu(&entry, true, true, &texts))));
                }
            }
            for one in [NASTY, "", "#FF8800", "https://example.com/?a=1&b=2", &"long & ".repeat(100)] {
                let one = Note::new(one, "QR_CODE", Moment::local(SystemTime::now()));
                for xaml in [text(&one, false, dates, &texts), text(&one, true, dates, &texts), color(&one, dates, &texts), code(&one, dates, &texts)] {
                    check(&whole(&xaml));
                }
            }
            check(&whole(&day(NASTY)));
        }
    }

    #[test]
    fn the_menu_has_as_many_items_as_the_list() {
        let list = oddsnap_gallery::menu(&entry(Kind::Image), true, false, &Texts::new("en", "en"));
        let xaml = menu(&list);
        let outer = xaml.split("<MenuFlyoutSubItem").next().unwrap().matches("<MenuFlyoutItem ").count()
            + xaml.split("</MenuFlyoutSubItem>").nth(1).unwrap().matches("<MenuFlyoutItem ").count();
        assert_eq!(outer + 1 + xaml.matches("<MenuFlyoutSeparator").count(), list.len());
    }

    #[test]
    fn names_on_the_page_are_there_once() {
        let page = frame("", &Texts::new("en", "en"));
        let mut names: Vec<_> = page.split("x:Name=\"").skip(1).map(|rest| rest.split('"').next().unwrap()).collect();
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        assert!(names.len() == count && names.iter().all(|name| name.starts_with("h_")));
    }
}
