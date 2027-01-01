//! Writes pages as XAML, the text format for the controls of Windows. What has a name in it is filled in, shown and
//! hidden later, by `window.rs`.

use crate::{filter, logos, wave, wheel};
use oddsnap_languages::Texts;
use oddsnap_pages::{picture_of, words, Choice, Control, Group, Icon, Kind, List, More, Page, Row, NO_LANGUAGES, PLAY_SOUND};
use std::fmt::Write;

const NAMESPACES: &str = "xmlns=\"http://schemas.microsoft.com/winfx/2006/xaml/presentation\" \
                          xmlns:x=\"http://schemas.microsoft.com/winfx/2006/xaml\"";
/// At the end of a row that is one button. The other one is for languages that are read from the right.
const GOES_ON: [char; 2] = ['\u{e76c}', '\u{e76b}'];
const PLAY: char = '\u{e768}';

/// Where a control is: its group, its row and its own number.
pub type At = (usize, usize, usize);

pub fn name((group, row, control): At) -> String {
    format!("c{group}_{row}_{control}")
}

/// For between quotes. A { at the start would be a command. Codes and texts from pictures can have signs that XML forbids.
pub fn quoted(text: &str) -> String {
    let start = if text.starts_with('{') { "{}" } else { "" };
    let is_forbidden = |c: char| (c < ' ' && c != '\n' && c != '\t') || matches!(c, '\u{fffe}' | '\u{ffff}');
    let text = text.replace("\r\n", "\n").replace(is_forbidden, " ").replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\n', "&#10;");
    format!("{start}{text}")
}

/// Adds the names of the formats to the first element.
pub fn whole(xaml: &str) -> String {
    let at = xaml.find([' ', '>', '/']).unwrap_or(xaml.len());
    format!("{} {NAMESPACES}{}", &xaml[..at], &xaml[at..])
}

/// A list that `lists.rs` fills.
pub fn list_of(row: &Row) -> Option<List> {
    row.controls.iter().find_map(|c| if let Kind::List(list) = c.kind { Some(list) } else { None })
}

/// The whole row is one button.
pub fn is_button(row: &Row) -> bool {
    match &row.controls[..] {
        [Control { kind: Kind::Link(_), .. }] => true,
        [Control { kind: Kind::Button { label, .. }, .. }] => label.is_empty(),
        _ => false,
    }
}

/// Text needs all the room it can get, unless the row has an icon and could hold it.
fn is_below(row: &Row, control: &Control) -> bool {
    match control.kind {
        Kind::Text { lines, tags, .. } => lines || !tags.is_empty() || row.icon.is_none(),
        Kind::Secret => row.icon.is_none(),
        _ => false,
    }
}

pub struct Writer<'a> {
    pub texts: &'a Texts,
    pub more: &'a dyn Fn(More) -> Vec<Choice>,
}

impl Writer<'_> {
    fn text(&self, text: &str) -> String {
        quoted(&self.texts.translate(text))
    }

    /// Groups without `is_there` are only a place, which `part` fills later.
    pub fn page(&self, page: &Page, is_there: &dyn Fn(usize) -> bool) -> String {
        let mut groups = String::new();
        let mut fold = None;
        for (g, group) in page.groups.iter().enumerate() {
            if fold != group.fold {
                if fold.is_some() {
                    groups += "</StackPanel>";
                }
                if let Some(title) = group.fold {
                    let title = self.text(title);
                    // With a heading it is a part of its own. Without, it goes on with what is above.
                    if !group.title.is_empty() {
                        let heading = self.text(group.title);
                        write!(
                            groups,
                            "<TextBlock x:Name=\"f{g}title\" Style=\"{{StaticResource Section}}\" Margin=\"0,20,0,8\" \
                             AutomationProperties.HeadingLevel=\"Level2\" Text=\"{heading}\"/>"
                        )
                        .unwrap();
                    }
                    write!(
                        groups,
                        "<ToggleButton x:Name=\"f{g}\" Style=\"{{StaticResource CardButton}}\" MinHeight=\"40\" Margin=\"0,0,0,4\" \
                         AutomationProperties.Name=\"{title}\"><Grid><Grid.ColumnDefinitions><ColumnDefinition/>\
                         <ColumnDefinition Width=\"Auto\"/></Grid.ColumnDefinitions>\
                         <TextBlock Style=\"{{StaticResource Text}}\" Text=\"{title}\" VerticalAlignment=\"Center\"/>\
                         <TextBlock x:Name=\"f{g}arrow\" Grid.Column=\"1\" Style=\"{{StaticResource Icon}}\" FontSize=\"12\" \
                         Text=\"&#xE70D;\"/></Grid></ToggleButton><StackPanel x:Name=\"p{g}\" Visibility=\"Collapsed\">"
                    )
                    .unwrap();
                }
                fold = group.fold;
            }
            if is_there(g) {
                groups += &self.part(page, g);
            } else {
                write!(groups, "<StackPanel x:Name=\"g{g}\" Visibility=\"Collapsed\"/>").unwrap();
            }
        }
        if fold.is_some() {
            groups += "</StackPanel>";
        }
        format!(
            "<ScrollViewer IsTabStop=\"False\" HorizontalScrollMode=\"Disabled\" VerticalScrollBarVisibility=\"Auto\">\
             <Grid x:Name=\"{}\" Background=\"Transparent\" Padding=\"24,0,24,24\"><Grid.ColumnDefinitions><ColumnDefinition MaxWidth=\"1000\"/></Grid.ColumnDefinitions>\
             <StackPanel>{groups}</StackPanel></Grid></ScrollViewer>",
            wheel::AREAS[0]
        )
    }

    /// One group of the page.
    pub fn part(&self, page: &Page, g: usize) -> String {
        let group = &page.groups[g];
        let starts_fold = group.fold.is_some() && (g == 0 || page.groups[g - 1].fold != group.fold);
        self.group(g, group, starts_fold)
    }

    fn group(&self, g: usize, group: &Group, starts_fold: bool) -> String {
        let mut text = format!("<StackPanel x:Name=\"g{g}\" Margin=\"0,{},0,0\">", if starts_fold { 0 } else if g == 0 { 4 } else { 20 });
        // That of a fold is above it.
        if !group.title.is_empty() && !starts_fold {
            write!(
                text,
                "<StackPanel Orientation=\"Horizontal\" Spacing=\"8\" Margin=\"0,0,0,8\">{}<TextBlock \
                 Style=\"{{StaticResource Section}}\" AutomationProperties.HeadingLevel=\"Level2\" Text=\"{}\"/>",
                if group.logo().is_some() { logos::place(&format!("g{g}logo"), 20) } else { String::new() },
                self.text(group.title)
            )
            .unwrap();
            for badge in group.badges {
                write!(
                    text,
                    "<Border Background=\"{{ThemeResource TagFill}}\" CornerRadius=\"4\" Padding=\"6,1,6,2\">\
                     <TextBlock Style=\"{{StaticResource Small}}\" Text=\"{}\"/></Border>",
                    self.text(badge)
                )
                .unwrap();
            }
            text += "</StackPanel>";
        }
        if !group.description.is_empty() {
            let description = self.text(group.description);
            write!(text, "<TextBlock Style=\"{{StaticResource Small}}\" Margin=\"0,-6,0,8\" Text=\"{description}\"/>").unwrap();
        }
        for (r, row) in group.rows.iter().enumerate() {
            text += &self.row(g, r, row);
        }
        text + "</StackPanel>"
    }

    fn row(&self, g: usize, r: usize, row: &Row) -> String {
        let is_tools = matches!(list_of(row), Some(List::ToolbarTools | List::MoreTools | List::OtherShortcuts));
        if is_tools {
            return format!(
                "<Border x:Name=\"r{g}_{r}\" Style=\"{{StaticResource Card}}\" Padding=\"0\"><StackPanel x:Name=\"l{g}_{r}\"/></Border>"
            );
        }
        let mut inside = format!(
            "<Grid x:Name=\"i{g}_{r}\" VerticalAlignment=\"Center\"><Grid.ColumnDefinitions><ColumnDefinition Width=\"Auto\"/>\
             <ColumnDefinition MinWidth=\"140\"/><ColumnDefinition Width=\"Auto\"/></Grid.ColumnDefinitions>\
             <Grid.RowDefinitions><RowDefinition/><RowDefinition Height=\"Auto\"/></Grid.RowDefinitions>",
        );
        if let Some(icon) = row.icon {
            inside += &picture(icon);
        } else if row.live == Some(oddsnap_pages::VERSION) {
            write!(
                inside,
                "<Viewbox Width=\"28\" Height=\"24\" Margin=\"0,0,16,0\"><Path Width=\"40\" Height=\"36\" Fill=\"{{ThemeResource LogoFill}}\" \
                 Data=\"{}\"/></Viewbox>",
                oddsnap_pages::LOGO
            )
            .unwrap();
        }
        inside += "<StackPanel Grid.Column=\"1\" VerticalAlignment=\"Center\" Margin=\"0,0,16,0\">";
        if !row.title.is_empty() {
            write!(inside, "<TextBlock Style=\"{{StaticResource Text}}\" Text=\"{}\"/>", self.text(row.title)).unwrap();
        }
        if web_of(row).is_some() {
            // The version is a link. See `around_link`.
            let part = |end: &str, more: &str| format!("<TextBlock x:Name=\"d{g}_{r}{end}\" Style=\"{{StaticResource Small}}\"{more}/>");
            write!(
                inside,
                "<StackPanel x:Name=\"v{g}_{r}\" Orientation=\"Horizontal\" Margin=\"0,2,0,0\">{}\
                 <HyperlinkButton x:Name=\"w{g}_{r}\">{}</HyperlinkButton>{}</StackPanel>",
                // A space at the end of a text takes no room.
                part("before", " Margin=\"0,0,3,0\""),
                part("version", " TextDecorations=\"Underline\""),
                part("after", ""),
            )
            .unwrap();
        }
        write!(inside, "<TextBlock x:Name=\"d{g}_{r}\" Style=\"{{StaticResource Small}}\" Margin=\"0,2,0,0\"/></StackPanel>").unwrap();

        if is_button(row) {
            let (control, glyph) = (&row.controls[0], GOES_ON[usize::from(self.texts.language.right_to_left)]);
            return format!(
                "<Button x:Name=\"{}\" Style=\"{{StaticResource CardButton}}\" {}>{inside}<TextBlock Grid.Column=\"2\" \
                 Style=\"{{StaticResource Icon}}\" FontSize=\"12\" Text=\"{glyph}\"/></Grid></Button>",
                name((g, r, 0)),
                self.spoken(row, control)
            );
        }
        let (mut right, mut below) = (String::new(), String::new());
        // A panel also leaves room beside one that is hidden, so there each has its own.
        let have_own = row.controls.len() > 1 && row.controls.iter().all(|control| matches!(control.kind, Kind::Button { .. } | Kind::Choice { filter: false, .. }));
        for (c, control) in row.controls.iter().enumerate() {
            let side = if is_below(row, control) { &mut below } else { &mut right };
            let mut text = self.control((g, r, c), row, control);
            if have_own && c > 0 {
                let name = format!("x:Name=\"{}\"", name((g, r, c)));
                text = text.replacen(&name, &format!("{name} Margin=\"8,0,0,0\""), 1);
            }
            *side += &text;
        }
        if let Some(list) = list_of(row) {
            let side = if list == List::PreviewButtons || list == List::UnusedButtons { &mut below } else { &mut right };
            write!(side, "<StackPanel x:Name=\"l{g}_{r}\" Margin=\"0,8,0,4\"/>").unwrap();
        }
        write!(
            inside,
            "<StackPanel Grid.Column=\"2\" Orientation=\"Horizontal\" Spacing=\"{}\" VerticalAlignment=\"Center\">{right}</StackPanel>\
             <StackPanel Grid.Row=\"1\" Grid.ColumnSpan=\"3\">{below}</StackPanel></Grid>",
            if have_own { 0 } else { 8 }
        )
        .unwrap();
        // A row that only says something needs less room.
        let height = if row.controls.is_empty() { " MinHeight=\"0\"" } else { "" };
        format!("<Border x:Name=\"r{g}_{r}\" Style=\"{{StaticResource Card}}\"{height}>{inside}</Border>")
    }

    /// What a screen reader says, and what appears when the pointer is on it.
    fn spoken(&self, row: &Row, control: &Control) -> String {
        let title = if control.name.is_empty() { row.title } else { control.name };
        let help = if control.hint.is_empty() { row.description } else { control.hint };
        let mut text = format!("AutomationProperties.Name=\"{}\"", self.text(title));
        if !help.is_empty() {
            write!(text, " AutomationProperties.HelpText=\"{}\"", self.text(help)).unwrap();
        }
        if !control.hint.is_empty() {
            write!(text, " ToolTipService.ToolTip=\"{}\"", self.text(control.hint)).unwrap();
        }
        text
    }

    fn control(&self, at: At, row: &Row, control: &Control) -> String {
        let name = name(at);
        let common = format!("x:Name=\"{name}\" {}", self.spoken(row, control));
        match &control.kind {
            // The word is before the switch, where the one of Windows would have it after.
            Kind::Switch => format!(
                "<TextBlock x:Name=\"{name}word\" Style=\"{{StaticResource Text}}\" VerticalAlignment=\"Center\" \
                 AutomationProperties.AccessibilityView=\"Raw\" Text=\"{}\"/>\
                 <ToggleSwitch {common} OnContent=\"\" OffContent=\"\" IsDoubleTapEnabled=\"False\" Margin=\"0,0,-10,0\"/>",
                self.text(words::OFF)
            ),
            Kind::Choice { filter: true, .. } => filter::write(&name, &common, &self.texts.translate(NO_LANGUAGES)),
            Kind::Choice { choices, more, .. } => {
                let more = more.map(|more| (self.more)(more)).unwrap_or_default();
                let mut items = String::new();
                for (n, choice) in choices.iter().chain(&more).enumerate() {
                    let label = quoted(&label_of(choice, self.texts));
                    match picture_of(control.setting, &choice.value) {
                        Some(picture) => items += &logos::choice(&format!("{name}logo{n}"), picture, &label),
                        None => write!(items, "<ComboBoxItem Content=\"{label}\"/>").unwrap(),
                    }
                }
                format!("<ComboBox {common} MaxWidth=\"280\" MaxDropDownHeight=\"400\">{items}</ComboBox>")
            }
            Kind::Number { .. } => format!("<TextBox {common} Width=\"120\" InputScope=\"Number\"/>"),
            Kind::Slider { min, max, step, .. } => format!(
                "<TextBlock x:Name=\"{name}text\" Style=\"{{StaticResource Text}}\" VerticalAlignment=\"Center\"/>\
                 <Slider {common} Width=\"160\" Minimum=\"{min}\" Maximum=\"{max}\" StepFrequency=\"{step}\" \
                 SmallChange=\"{step}\" LargeChange=\"{step}\" IsThumbToolTipEnabled=\"False\"/>"
            ),
            Kind::Text { placeholder, lines, code, tags } => {
                let size = match (is_below(row, control), lines) {
                    (true, true) => "Margin=\"0,8,0,4\" MinHeight=\"76\" MaxHeight=\"200\" AcceptsReturn=\"True\" TextWrapping=\"Wrap\"",
                    (true, false) => "Margin=\"0,8,0,4\"",
                    _ => "Width=\"240\"",
                };
                // Free text goes the way of its first letter. In one line there are paths, names and codes.
                let direction = match (*code, *lines) {
                    (true, _) => " FlowDirection=\"LeftToRight\"",
                    (_, true) => " TextReadingOrder=\"DetectFromContent\" TextAlignment=\"DetectFromContent\"",
                    _ => " FlowDirection=\"LeftToRight\"",
                };
                let mut text =
                    format!("<TextBox {common} {size}{direction} PlaceholderText=\"{}\" IsSpellCheckEnabled=\"False\"/>", self.text(placeholder));
                if !tags.is_empty() {
                    text += "<VariableSizedWrapGrid Orientation=\"Horizontal\" ItemWidth=\"128\" ItemHeight=\"36\" Margin=\"0,4,0,0\">";
                    for (n, (tag, label)) in tags.iter().enumerate() {
                        write!(
                            text,
                            "<Button x:Name=\"{name}tag{n}\" HorizontalAlignment=\"Stretch\" Margin=\"0,0,4,4\" Padding=\"4,2,4,4\" \
                             MinHeight=\"0\" FontSize=\"12\" ToolTipService.ToolTip=\"{}\" Content=\"{}\"/>",
                            quoted(tag),
                            self.text(label)
                        )
                        .unwrap();
                    }
                    write!(
                        text,
                        "</VariableSizedWrapGrid><TextBlock x:Name=\"{name}example\" Style=\"{{StaticResource Small}}\" Margin=\"0,4,0,4\"/>"
                    )
                    .unwrap();
                }
                text
            }
            Kind::Secret => {
                let size = if is_below(row, control) { "Margin=\"0,8,0,4\"" } else { "Width=\"240\"" };
                format!("<PasswordBox {common} {size} FlowDirection=\"LeftToRight\" PasswordRevealMode=\"Hidden\"/>")
            }
            Kind::Shortcut => format!(
                "<Button {common} MinWidth=\"140\" FlowDirection=\"LeftToRight\"/><Button x:Name=\"{name}clear\" \
                 Style=\"{{StaticResource Quiet}}\" FontSize=\"12\" Content=\"&#xE711;\" ToolTipService.ToolTip=\"{0}\" AutomationProperties.Name=\"{0}\"/>",
                self.text(words::CLEAR_SHORTCUT)
            ),
            Kind::Folder(label) => format!("<Button {common} Content=\"{}\"/>", self.text(label)),
            Kind::Button { action: PLAY_SOUND, .. } => format!(
                "<Button {common} Background=\"Transparent\" BorderBrush=\"Transparent\" Padding=\"8,0\"><StackPanel Orientation=\"Horizontal\">\
                 <TextBlock Style=\"{{StaticResource Icon}}\" FontSize=\"16\" Text=\"{PLAY}\"/>{}</StackPanel></Button>",
                wave::write()
            ),
            Kind::Button { label, danger, later, .. } => {
                // One that also installs is not red.
                let look = match (label.is_empty(), *danger && later.is_empty()) {
                    (true, _) => format!(" FontFamily=\"{{StaticResource Icons}}\" Content=\"{PLAY}\""),
                    (_, true) => " Foreground=\"{ThemeResource DangerText}\"".to_owned(),
                    _ => String::new(),
                };
                format!("<Button {common}{look}/>")
            }
            // No page has a colour yet, and the others are not in a row.
            Kind::Link(_) | Kind::List(_) | Kind::Colour => String::new(),
        }
    }
}

/// "Version 1.2 · Up to date" in three parts, with the version, which is the link, in the middle. What is not there yet has
/// a link to its website. Spaces at an end would not be shown.
pub fn around_link(says: &str, texts: &Texts) -> Option<[String; 3]> {
    let hold = |parts: [&str; 3]| Some(parts.map(|part| part.replace(' ', "\u{a0}")));
    if says == texts.translate("Not installed") {
        return hold([&format!("{says} · "), &texts.translate("Website"), ""]);
    }
    // That one has no page to download it from.
    if says.ends_with("Microsoft Store") {
        return None;
    }
    let is_version = |word: &&str| word.starts_with(|c: char| c.is_ascii_digit()) && word.contains('.');
    let version = says.split_whitespace().find(is_version)?;
    let (before, after) = says.split_once(version)?;
    hold([before, version, after])
}

/// Only on Windows, OddSnap's own version links to where it comes from too.
pub fn web_of(row: &Row) -> Option<&'static str> {
    const LATEST: &str = "https://github.com/jasperdevs/odd-snap/releases/latest";
    row.web.or((row.live == Some("update")).then_some(LATEST))
}

/// As the user sees it.
pub fn label_of(choice: &Choice, texts: &Texts) -> String {
    if choice.is_name { choice.label.clone() } else { texts.translate(&choice.label).into_owned() }
}

/// On a square of 20.
fn picture(icon: Icon) -> String {
    match icon {
        Icon::Glyph(glyph) => {
            format!("<TextBlock Style=\"{{StaticResource Icon}}\" Margin=\"0,0,20,0\" Text=\"{glyph}\"/>")
        }
        Icon::Drawing(parts) => {
            let mut paths = String::new();
            for (colour, path) in parts {
                let colour = colour.map_or("{ThemeResource TextFirst}".to_owned(), |c| format!("#{c:08X}"));
                write!(paths, "<Path Fill=\"{colour}\" Data=\"{path}\"/>").unwrap();
            }
            format!("<Viewbox Width=\"20\" Height=\"20\" Margin=\"0,0,20,0\"><Canvas Width=\"16\" Height=\"16\">{paths}</Canvas></Viewbox>")
        }
    }
}

/// One of the Fluent icons that OddSnap brings, which are not in the font of Windows.
pub fn own_picture(id: &str, size: u32) -> String {
    let path = oddsnap_core::icons::outline(id, false).unwrap_or_default();
    format!(
        "<Viewbox Width=\"{size}\" Height=\"{size}\"><Canvas Width=\"20\" Height=\"20\"><Path Fill=\"{{ThemeResource TextFirst}}\" \
         Data=\"{path}\"/></Canvas></Viewbox>"
    )
}

/// The item of the menu for a page. A line above it is its own item, which nothing can choose.
pub fn menu(pages: &[Page], texts: &Texts) -> String {
    let mut items = String::new();
    for (p, page) in pages.iter().enumerate() {
        let Icon::Glyph(glyph) = page.icon else { continue };
        let title = quoted(&texts.translate(page.title));
        let line = "BorderThickness=\"0,1,0,0\" BorderBrush=\"{ThemeResource LineFill}\" Margin=\"0,6,0,0\" Padding=\"0,6,0,0\"";
        write!(
            items,
            "<ListViewItem x:Name=\"m{p}\" Style=\"{{StaticResource MenuItem}}\" AutomationProperties.Name=\"{title}\" {}>\
             <Grid><Grid.ColumnDefinitions><ColumnDefinition Width=\"32\"/><ColumnDefinition/></Grid.ColumnDefinitions>\
             <TextBlock Style=\"{{StaticResource Icon}}\" FontSize=\"16\" Text=\"{glyph}\"/>\
             <TextBlock Grid.Column=\"1\" Style=\"{{StaticResource Text}}\" TextWrapping=\"NoWrap\" \
             TextTrimming=\"CharacterEllipsis\" VerticalAlignment=\"Center\" Text=\"{title}\"/></Grid></ListViewItem>",
            if page.line_before { line } else { "" },
        )
        .unwrap();
    }
    items
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use oddsnap_pages::pages;

    #[test]
    fn the_version_is_the_link() {
        let texts = Texts::new("de", "en");
        assert_eq!(around_link("Version 0.11.4 · Up to date", &texts).unwrap(), ["Version\u{a0}", "0.11.4", "\u{a0}·\u{a0}Up\u{a0}to\u{a0}date"]);
        assert_eq!(around_link("Checking...", &texts), None);
        assert_eq!(around_link("Version 0.11.4 · Microsoft Store", &texts), None);
        let missing = around_link(&texts.translate("Not installed"), &texts).unwrap();
        assert_eq!((missing[1].as_str(), missing[2].as_str()), ("Website", ""));
    }

    /// Good enough for what is written here: every element ends, and no attribute is there twice.
    pub fn check(xaml: &str) {
        let mut open: Vec<&str> = Vec::new();
        for part in xaml.split('<').skip(1) {
            let (tag, _) = part.split_once('>').expect(part);
            if let Some(name) = tag.strip_prefix('/') {
                assert_eq!(open.pop(), Some(name), "{part}");
                continue;
            }
            let name = tag.split([' ', '/']).next().unwrap();
            let quotes: Vec<&str> = tag.split('"').collect();
            assert!(quotes.len() % 2 == 1, "{tag}");
            let mut names: Vec<&str> = quotes.iter().step_by(2).map(|a| a.trim_matches([' ', '=', '/'])).collect();
            names[0] = names[0].split_whitespace().last().unwrap();
            names.retain(|name| !name.is_empty());
            names.sort_unstable();
            assert!(names.windows(2).all(|pair| pair[0] != pair[1]), "twice: {tag}");
            if !tag.ends_with('/') {
                open.push(name);
            }
        }
        assert!(open.is_empty(), "{open:?}");
    }

    #[test]
    fn every_page_is_good_xaml_in_every_language() {
        for language in &oddsnap_languages::LANGUAGES {
            let texts = Texts::new(language.code, "en");
            let more = |_: More| vec![Choice { label: "A \"mic\" <1> & {2}".to_owned(), value: "x".into(), is_name: true }];
            let writer = Writer { texts: &texts, more: &more };
            for page in pages() {
                check(&whole(&writer.page(page, &|_| true)));
                check(&whole(&writer.page(page, &|_| false)));
            }
            check(&whole(&format!("<Grid>{}</Grid>", menu(pages(), &texts))));
        }
    }

    #[test]
    fn text_never_becomes_a_command() {
        assert_eq!(quoted("{year}"), "{}{year}");
        assert_eq!(quoted("a\r\n\u{1d}\0b"), "a&#10;  b");
        assert_eq!(quoted("a \"b\" <c> & d\ne"), "a &quot;b&quot; &lt;c&gt; &amp; d&#10;e");
    }
}
