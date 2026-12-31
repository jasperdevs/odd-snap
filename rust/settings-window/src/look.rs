//! The controls of Windows look like Windows 10 unless they are told their colours and corners. These are those of
//! Windows 11. A high contrast theme keeps the colours of Windows.

use crate::bindings::*;
use crate::xaml::boxed;
use oddsnap_core::look::{readable_accent, Color as Rgb};
use std::cell::{Cell, RefCell};
use std::ptr::null_mut;
use windows_core::{h, w, Interface, Result, Weak, HSTRING};
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;
use windows_sys::Win32::Graphics::Gdi::{GetSysColor, COLOR_WINDOW};
use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_BINARY};
use windows_sys::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETHIGHCONTRAST};

/// Dark, light, and the controls that have it. An accent colour has how much of it there is.
const COLOURS: &[(&str, &str, &str)] = &[
    ("#1F1F1F", "#F3F3F3", "WindowFill"),
    ("#0DFFFFFF", "#B3FFFFFF", "CardFill"),
    ("#15FFFFFF", "#80F9F9F9", "CardFillPointerOver"),
    ("#08FFFFFF", "#4DF9F9F9", "CardFillPressed"),
    ("#00FFFFFF", "#00FFFFFF", "CardStroke PaneStroke"),
    ("#15FFFFFF", "#0F000000", "LineFill SystemControlForegroundBaseLowBrush"),
    ("#FF99A4", "#C42B1C", "DangerText"),
    ("#FFFFFF", "#0B2FB8", "LogoFill"),
    ("#12FFFFFF", "#0D000000", "TagFill"),
    ("#8BFFFFFF", "#72000000", "ScrollFill"),
    ("#2C2C2C", "#F3F3F3", "PaneFill"),
    ("#2C2C2C", "#F9F9F9", "ContentDialogBackground"),
    // Without a shadow or a line, what opens over a window needs a shade of its own to be seen.
    (
        "#383838",
        "#E4E4E4",
        "ComboBoxDropDownBackground MenuFlyoutPresenterBackground ToolTipBackground AutoSuggestBoxSuggestionsListBackground",
    ),
    (
        "#00FFFFFF",
        "#00FFFFFF",
        "ComboBoxDropDownBorderBrush MenuFlyoutPresenterBorderBrush ContentDialogBorderBrush \
         ToolTipBorderBrush AutoSuggestBoxSuggestionsListBorderBrush",
    ),
    ("#99000000", "#4D000000", "ContentDialogLightDismissOverlayBackground SystemControlPageBackgroundMediumAltMediumBrush"),
    (
        "#FFFFFF",
        "#E4000000",
        "TextFirst ToolTipForeground ButtonForeground ButtonForegroundPointerOver ToggleButtonForeground \
         ToggleButtonForegroundPointerOver ComboBoxForeground ComboBoxForegroundFocused ComboBoxItemForeground \
         ComboBoxItemForegroundPointerOver ComboBoxItemForegroundPressed ComboBoxItemForegroundSelected \
         ComboBoxItemForegroundSelectedUnfocused ComboBoxItemForegroundSelectedPointerOver \
         ComboBoxItemForegroundSelectedPressed TextControlForeground TextControlForegroundPointerOver \
         TextControlForegroundFocused MenuFlyoutItemForeground MenuFlyoutItemForegroundPointerOver \
         MenuFlyoutItemForegroundPressed ToggleButtonForegroundChecked ToggleButtonForegroundCheckedPointerOver",
    ),
    (
        "#C5FFFFFF",
        "#9E000000",
        "TextSecond ButtonForegroundPressed ToggleButtonForegroundPressed ToggleButtonForegroundCheckedPressed \
         ComboBoxForegroundFocusedPressed ComboBoxDropDownGlyphForeground ComboBoxDropDownGlyphForegroundFocused \
         ComboBoxDropDownGlyphForegroundFocusedPressed TextControlPlaceholderForeground \
         TextControlPlaceholderForegroundPointerOver TextControlPlaceholderForegroundFocused TextControlButtonForeground \
         TextControlButtonForegroundPointerOver TextControlButtonForegroundPressed ToggleSwitchKnobFillOff \
         ToggleSwitchKnobFillOffPointerOver ToggleSwitchKnobFillOffPressed",
    ),
    (
        "#5DFFFFFF",
        "#5C000000",
        "ButtonForegroundDisabled AccentButtonForegroundDisabled ComboBoxForegroundDisabled ComboBoxDropDownGlyphForegroundDisabled \
         TextControlForegroundDisabled TextControlPlaceholderForegroundDisabled MenuFlyoutItemForegroundDisabled \
         ToggleSwitchKnobFillOffDisabled ToggleButtonForegroundDisabled",
    ),
    (
        "#0FFFFFFF",
        "#0D000000",
        "ButtonBackground ToggleButtonBackground ToggleButtonBackgroundChecked ComboBoxBackground TextControlBackground \
         TextControlBackgroundFocused",
    ),
    (
        "#15FFFFFF",
        "#16000000",
        "ButtonBackgroundPointerOver ToggleButtonBackgroundPointerOver ToggleButtonBackgroundCheckedPointerOver \
         ComboBoxBackgroundPointerOver TextControlBackgroundPointerOver",
    ),
    (
        "#08FFFFFF",
        "#08000000",
        "ButtonBackgroundPressed ToggleButtonBackgroundPressed ToggleButtonBackgroundCheckedPressed \
         ComboBoxBackgroundPressed",
    ),
    (
        "#0BFFFFFF",
        "#06000000",
        "ButtonBackgroundDisabled AccentButtonBackgroundDisabled ComboBoxBackgroundDisabled TextControlBackgroundDisabled",
    ),
    ("#18FFFFFF", "#1F000000", "ControlStroke"),
    // Everything is flat, without lines around it.
    (
        "#00FFFFFF",
        "#00FFFFFF",
        "ButtonBorderBrush ButtonBorderBrushPointerOver ButtonBorderBrushPressed ButtonBorderBrushDisabled \
         ToggleButtonBorderBrush ToggleButtonBorderBrushPointerOver ToggleButtonBorderBrushPressed \
         ToggleButtonBorderBrushChecked ToggleButtonBorderBrushCheckedPointerOver ToggleButtonBorderBrushCheckedPressed \
         ComboBoxBorderBrush ComboBoxBorderBrushPointerOver ComboBoxBorderBrushPressed ComboBoxBorderBrushDisabled \
         TextControlBorderBrush TextControlBorderBrushPointerOver TextControlBorderBrushDisabled \
         AccentButtonBorderBrush AccentButtonBorderBrushPointerOver AccentButtonBorderBrushPressed AccentButtonBorderBrushDisabled",
    ),
    (
        "#0FFFFFFF",
        "#0A000000",
        "SubtlePointerOver ComboBoxItemBackgroundPointerOver ComboBoxItemRevealBackgroundPointerOver \
         ComboBoxItemBackgroundSelected ComboBoxItemRevealBackgroundSelected ComboBoxItemBackgroundSelectedUnfocused \
         ComboBoxItemRevealBackgroundSelectedUnfocused MenuFlyoutItemBackgroundPointerOver \
         MenuFlyoutItemRevealBackgroundPointerOver TextControlButtonBackgroundPointerOver \
         SystemControlHighlightListLowBrush SystemControlHighlightListAccentLowBrush",
    ),
    (
        "#0AFFFFFF",
        "#06000000",
        "SubtlePressed ComboBoxItemBackgroundPressed ComboBoxItemRevealBackgroundPressed \
         ComboBoxItemBackgroundSelectedPointerOver ComboBoxItemRevealBackgroundSelectedPointerOver \
         ComboBoxItemBackgroundSelectedPressed ComboBoxItemRevealBackgroundSelectedPressed \
         MenuFlyoutItemBackgroundPressed MenuFlyoutItemRevealBackgroundPressed TextControlButtonBackgroundPressed \
         SystemControlHighlightListMediumBrush SystemControlHighlightListAccentMediumBrush",
    ),
    (
        "#00FFFFFF",
        "#00FFFFFF",
        "Subtle ComboBoxBackgroundUnfocused ComboBoxBackgroundBorderBrushUnfocused ComboBoxBackgroundBorderBrushFocused \
         ToggleSwitchContainerBackground ComboBoxItemRevealBorderBrushPointerOver ComboBoxItemRevealBorderBrushPressed \
         ComboBoxItemRevealBorderBrushSelected ComboBoxItemRevealBorderBrushSelectedUnfocused \
         ComboBoxItemRevealBorderBrushSelectedPointerOver ComboBoxItemRevealBorderBrushSelectedPressed \
         ComboBoxItemRevealBackground MenuFlyoutItemRevealBorderBrushPointerOver MenuFlyoutItemRevealBorderBrushPressed \
         TextControlButtonBackground",
    ),
    ("#19000000", "#06000000", "ToggleSwitchFillOff"),
    ("#0BFFFFFF", "#0F000000", "ToggleSwitchFillOffPointerOver"),
    ("#12FFFFFF", "#18000000", "ToggleSwitchFillOffPressed"),
    ("#00FFFFFF", "#00FFFFFF", "ToggleSwitchFillOffDisabled"),
    (
        "#8BFFFFFF",
        "#72000000",
        "ToggleSwitchStrokeOff ToggleSwitchStrokeOffPointerOver ToggleSwitchStrokeOffPressed SliderTrackFill \
         SliderTrackFillPointerOver SliderTrackFillPressed",
    ),
    ("#28FFFFFF", "#37000000", "ToggleSwitchStrokeOffDisabled ToggleSwitchFillOnDisabled ToggleSwitchStrokeOnDisabled"),
    ("#000000", "#FFFFFF", "ToggleSwitchKnobFillOn ToggleSwitchKnobFillOnPointerOver ToggleSwitchKnobFillOnPressed AccentText \
     AccentButtonForeground AccentButtonForegroundPointerOver AccentButtonForegroundPressed"),
    ("#87FFFFFF", "#FFFFFF", "ToggleSwitchKnobFillOnDisabled"),
    (
        "accent 1",
        "accent 1",
        "Accent ToggleSwitchFillOn ToggleSwitchStrokeOn SliderTrackValueFill SliderThumbBackground HyperlinkButtonForeground \
         AccentButtonBackground",
    ),
    (
        "accent 0.9",
        "accent 0.9",
        "ToggleSwitchFillOnPointerOver ToggleSwitchStrokeOnPointerOver SliderTrackValueFillPointerOver \
         SliderThumbBackgroundPointerOver HyperlinkButtonForegroundPointerOver AccentButtonBackgroundPointerOver",
    ),
    (
        "accent 0.8",
        "accent 0.8",
        "ToggleSwitchFillOnPressed ToggleSwitchStrokeOnPressed SliderTrackValueFillPressed SliderThumbBackgroundPressed \
         HyperlinkButtonForegroundPressed AccentButtonBackgroundPressed",
    ),
];

/// Only what no control of Windows has.
const HIGH_CONTRAST: &[(&str, &str)] = &[
    ("Window", "WindowFill CardFill PaneFill TagFill Subtle AccentText"),
    ("WindowText", "CardStroke PaneStroke ControlStroke LineFill TextFirst TextSecond DangerText LogoFill ScrollFill"),
    ("Highlight", "Accent CardFillPointerOver CardFillPressed SubtlePointerOver SubtlePressed"),
];

const EDGE: &str = r##"<LinearGradientBrush x:Key="TextControlBorderBrushFocused" MappingMode="Absolute" StartPoint="0,0" EndPoint="0,2">
<LinearGradientBrush.RelativeTransform><ScaleTransform ScaleY="-1" CenterY="0.5"/></LinearGradientBrush.RelativeTransform>
<GradientStop Offset="0.5" Color="LINE"/><GradientStop Offset="1.0" Color="#00FFFFFF"/></LinearGradientBrush>"##;

fn theme(name: &str, dark: bool) -> String {
    let accent = if dark { "{ThemeResource SystemAccentColorLight2}" } else { "{ThemeResource SystemAccentColorDark1}" };
    let mut text = format!("<ResourceDictionary x:Key=\"{name}\">");
    for (in_dark, in_light, keys) in COLOURS {
        let colour = if dark { in_dark } else { in_light };
        let (colour, opacity) = match colour.split_once(' ') {
            Some((_, opacity)) => (accent, opacity),
            None => (*colour, "1"),
        };
        for key in keys.split_whitespace() {
            text += &format!("<SolidColorBrush x:Key=\"{key}\" Color=\"{colour}\" Opacity=\"{opacity}\"/>");
        }
    }
    // Only the line below a text box that has the keyboard.
    text + &EDGE.replace("LINE", accent) + "</ResourceDictionary>"
}

/// The colours, for `Application.Resources`. The styles are in it as another dictionary.
pub fn resources() -> String {
    let mut high_contrast = String::new();
    for (colour, keys) in HIGH_CONTRAST {
        for key in keys.split_whitespace() {
            high_contrast +=
                &format!("<SolidColorBrush x:Key=\"{key}\" Color=\"{{ThemeResource SystemColor{colour}Color}}\"/>");
        }
    }
    include_str!("look.xaml").replace(
        "THEMES",
        &format!(
            "{}{}<ResourceDictionary x:Key=\"HighContrast\">{high_contrast}</ResourceDictionary>",
            theme("Default", true),
            theme("Light", false)
        ),
    )
}

/// The accent on dark and on light. Windows has eight, from light to dark, and nothing when nobody chose one.
fn accents() -> Option<[Rgb; 2]> {
    let (mut all, mut size) = ([0u8; 32], 32u32);
    let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Accent");
    // SAFETY: both texts end with a zero, and nothing longer than `all` is written.
    let failed = unsafe {
        let name = w!("AccentPalette");
        RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_BINARY, null_mut(), all.as_mut_ptr().cast(), &mut size)
    };
    (failed == 0 && size == 32).then(|| [4, 16].map(|from| Rgb::rgb(all[from], all[from + 1], all[from + 2])))
}

/// Text on a very dark or very pale accent could not be read. Everything that has the accent changes at once, as they all
/// have the same few brushes. An ordinary accent needs nothing: Windows changes those itself.
pub fn fix_accent() -> Result<()> {
    let Some(accents) = accents() else { return Ok(()) };
    let themes = Application::Current()?.Resources()?.ThemeDictionaries()?;
    for (name, dark, accent) in [(h!("Default"), true, accents[0]), (h!("Light"), false, accents[1])] {
        let wanted = readable_accent(accent, dark);
        let theme: ResourceDictionary = themes.Lookup(&boxed(&name.to_string())?)?.cast()?;
        for key in COLOURS.iter().filter(|(colour, ..)| colour.starts_with("accent")).flat_map(|(.., keys)| keys.split_whitespace()) {
            let brush: SolidColorBrush = theme.Lookup(&boxed(key)?)?.cast()?;
            let now = brush.Color()?;
            if (now.R, now.G, now.B) != (wanted.r, wanted.g, wanted.b) {
                brush.SetColor(Color { A: 255, R: wanted.r, G: wanted.g, B: wanted.b })?;
            }
        }
    }
    Ok(())
}

/// The fonts after the first one, for the shapes that a language wants. Their names are those of the C# app.
fn fonts(language: &str) -> &'static str {
    match language.get(..2).unwrap_or_default().to_ascii_lowercase().as_str() {
        // YaHei is easier to read than JhengHei when it is small.
        "zh" => "Segoe UI, Microsoft YaHei UI, Microsoft JhengHei UI",
        "ja" => "Segoe UI, Yu Gothic UI, Meiryo UI, Microsoft YaHei UI",
        "ko" => "Segoe UI, Malgun Gothic, Microsoft YaHei UI",
        // Windows finds letters of the others by itself.
        _ => "Segoe UI, Microsoft YaHei UI, Microsoft JhengHei UI, Malgun Gothic, Yu Gothic UI",
    }
}

/// The language of Windows, as far as it changes the fonts.
fn language_here() -> &'static str {
    // SAFETY: only asks. The lower ten bits are the language without the country.
    match unsafe { GetUserDefaultUILanguage() } & 0x3FF {
        0x04 => "zh",
        0x11 => "ja",
        0x12 => "ko",
        _ => "",
    }
}

thread_local! {
    static FONTS: Cell<&'static str> = Cell::new(fonts(language_here()));
}

/// The bar of Windows 11: a thin line that becomes a round one with small arrows when the pointer is there. That of these
/// controls is a grey block, and only its colours could be changed. The names of its parts and states are those that
/// Windows looks for.
fn scroll_bar() -> String {
    let way = |way: &str, [along, across]: [&str; 2], at: &str, scale: &str, middle: &str, arrows: [&str; 2]| {
        let root = |name: &str| format!("<Grid x:Name=\"{way}{name}\" {across}=\"12\" {at} Opacity=\"0\"");
        let line = |n: usize| if way == "Vertical" { format!("Grid.Row=\"{n}\"") } else { format!("Grid.Column=\"{n}\"") };
        let (all, one) = if way == "Vertical" { ("RowDefinitions", "RowDefinition") } else { ("ColumnDefinitions", "ColumnDefinition") };
        let sizes = ["Auto", "Auto", "Auto", "*", "Auto"].map(|size| format!("<{one} {along}=\"{size}\"/>")).concat();
        let arrow = |name: &str, n: usize, glyph: &str| {
            format!(
                "<RepeatButton x:Name=\"{way}Small{name}\" {} Content=\"&#x{glyph};\" Template=\"{{StaticResource Arrow}}\" \
                 Width=\"12\" Height=\"12\" Margin=\"{middle}\" Opacity=\"0\" IsTabStop=\"False\" Interval=\"50\"/>",
                line(n)
            )
        };
        let rest = |name: &str, n: usize, more: &str| {
            format!(
                "<RepeatButton x:Name=\"{way}Large{name}\" {}{more} Template=\"{{StaticResource Nothing}}\" \
                 HorizontalAlignment=\"Stretch\" VerticalAlignment=\"Stretch\" IsTabStop=\"False\" Interval=\"50\"/>",
                line(n)
            )
        };
        // Windows moves it from there.
        let start = if way == "Vertical" { "VerticalAlignment=\"Top\"" } else { "HorizontalAlignment=\"Left\"" };
        let origin = if way == "Vertical" { "0.75,0.5" } else { "0.5,0.75" };
        [
            format!("{} IsHitTestVisible=\"False\"><Grid.{all}>{sizes}</Grid.{all}>", root("Root")),
            format!(
                "<Rectangle x:Name=\"{way}TrackRect\" Grid.{one}Span=\"5\" RadiusX=\"6\" RadiusY=\"6\" \
                 Fill=\"{{ThemeResource PaneFill}}\" Opacity=\"0\"/>"
            )
            .replace("DefinitionSpan", "Span"),
            arrow("Decrease", 0, arrows[0]),
            rest("Decrease", 1, &format!(" {along}=\"0\"")),
            format!(
                "<Thumb x:Name=\"{way}Thumb\" {} Min{along}=\"30\" {across}=\"12\" Template=\"{{StaticResource {way}Bar}}\" \
                 RenderTransformOrigin=\"{origin}\" AutomationProperties.AccessibilityView=\"Raw\"><Thumb.RenderTransform>\
                 <ScaleTransform x:Name=\"{way}Scale\" {scale}=\"0.334\"/></Thumb.RenderTransform></Thumb>",
                line(2)
            ),
            rest("Increase", 3, ""),
            arrow("Increase", 4, arrows[1]),
            "</Grid>".to_owned(),
            // For a finger, which cannot take it.
            format!("{} IsHitTestVisible=\"False\">", root("PanningRoot")),
            format!(
                "<Border x:Name=\"{way}PanningThumb\" {across}=\"2\" Min{along}=\"32\" {at} {start} Margin=\"3\" CornerRadius=\"1\" \
                 Background=\"{{ThemeResource ScrollFill}}\"/></Grid>"
            ),
        ]
        .concat()
    };
    let both = |each: &dyn Fn(&str, &str) -> String| each("Vertical", "ScaleX") + &each("Horizontal", "ScaleY");
    // How wide it is, and whether the rest of it is there.
    let changes = |scale: f64, rest: u8, begin: &str, length: &str| {
        both(&|way, axis| {
            let one = |name: &str, what: &str, to: String| {
                format!(
                    "<DoubleAnimation Storyboard.TargetName=\"{way}{name}\" Storyboard.TargetProperty=\"{what}\" To=\"{to}\" \
                     BeginTime=\"{begin}\" Duration=\"{length}\"/>"
                )
            };
            let parts = ["TrackRect", "SmallDecrease", "SmallIncrease"].map(|name| one(name, "Opacity", rest.to_string()));
            one("Scale", axis, scale.to_string()) + &parts.concat()
        })
    };
    let shown = |name: &str, opacity: u8, length: &str| {
        both(&|way, _| {
            format!(
                "<DoubleAnimation Storyboard.TargetName=\"{way}{name}\" Storyboard.TargetProperty=\"Opacity\" To=\"{opacity}\" \
                 Duration=\"{length}\"/>"
            )
        })
    };
    let state = |name: &str, setters: String, moves: String| {
        format!(
            "<VisualState x:Name=\"{name}\"><VisualState.Setters>{setters}</VisualState.Setters><Storyboard>{moves}</Storyboard></VisualState>"
        )
    };
    let can_take = both(&|way, _| format!("<Setter Target=\"{way}Root.IsHitTestVisible\" Value=\"True\"/>"));
    let bar = |way: &str, size: &str| {
        format!(
            "<ControlTemplate x:Key=\"{way}Bar\" TargetType=\"Thumb\"><Grid Background=\"Transparent\"><Rectangle {size} RadiusX=\"3\" \
             RadiusY=\"3\" Fill=\"{{ThemeResource ScrollFill}}\"/></Grid></ControlTemplate>"
        )
    };
    [
        "<Style TargetType=\"ScrollBar\"><Setter Property=\"MinWidth\" Value=\"12\"/><Setter Property=\"MinHeight\" Value=\"12\"/>\
         <Setter Property=\"IsTabStop\" Value=\"False\"/><Setter Property=\"Template\"><Setter.Value><ControlTemplate TargetType=\"ScrollBar\">\
         <Grid x:Name=\"Root\"><Grid.Resources>"
            .to_owned(),
        bar("Vertical", "Width=\"6\""),
        bar("Horizontal", "Height=\"6\""),
        "<ControlTemplate x:Key=\"Nothing\" TargetType=\"RepeatButton\"><Grid Background=\"Transparent\"/></ControlTemplate>\
         <ControlTemplate x:Key=\"Arrow\" TargetType=\"RepeatButton\"><Grid Background=\"Transparent\"><TextBlock Text=\"{TemplateBinding Content}\" \
         FontFamily=\"{StaticResource Icons}\" FontSize=\"8\" IsTextScaleFactorEnabled=\"False\" Foreground=\"{ThemeResource ScrollFill}\" \
         HorizontalAlignment=\"Center\" VerticalAlignment=\"Center\" AutomationProperties.AccessibilityView=\"Raw\"/></Grid></ControlTemplate>\
         </Grid.Resources><VisualStateManager.VisualStateGroups><VisualStateGroup x:Name=\"ScrollingIndicatorStates\">"
            .to_owned(),
        state("TouchIndicator", String::new(), shown("PanningRoot", 1, "0") + &shown("Root", 0, "0")),
        state("MouseIndicator", can_take, shown("Root", 1, "0")),
        state("NoIndicator", String::new(), shown("Root", 0, "0:0:0.15") + &shown("PanningRoot", 0, "0:0:0.15")),
        "</VisualStateGroup><VisualStateGroup x:Name=\"ConsciousStates\">".to_owned(),
        state("Collapsed", String::new(), changes(0.334, 0, "0:0:0.5", "0:0:0.167")),
        state("Expanded", String::new(), changes(1.0, 1, "0:0:0.2", "0:0:0.167")),
        state("ExpandedWithoutAnimation", String::new(), changes(1.0, 1, "0:0:0.2", "0")),
        state("CollapsedWithoutAnimation", String::new(), changes(0.334, 0, "0:0:0.5", "0")),
        "</VisualStateGroup></VisualStateManager.VisualStateGroups>".to_owned(),
        way("Vertical", ["Height", "Width"], "HorizontalAlignment=\"Right\"", "ScaleX", "0,2", ["EDDB", "EDDC"]),
        way("Horizontal", ["Width", "Height"], "VerticalAlignment=\"Bottom\"", "ScaleY", "2,0", ["EDD9", "EDDA"]),
        "</Grid></ControlTemplate></Setter.Value></Setter></Style>".to_owned(),
    ]
    .concat()
}

fn styles() -> String {
    include_str!("styles.xaml").replace("SCROLLBAR", &scroll_bar()).replace("FONTS", FONTS.get())
}

/// Puts the styles with the fonts of now where new controls look for them. The colours stay as they are, because controls
/// that are there already still ask for them.
pub fn use_styles() -> Result<()> {
    let styles: ResourceDictionary = XamlReader::Load(&HSTRING::from(styles()))?.cast()?;
    let all = Application::Current()?.Resources()?.MergedDictionaries()?;
    all.Clear()?;
    all.Append(&styles)
}

/// True when the fonts are others now. Only controls that are made after this have them.
pub fn use_language(language: &str) -> Result<bool> {
    let new = fonts(language);
    if FONTS.replace(new) == new {
        return Ok(false);
    }
    if crate::window::has_controls() {
        use_styles()?;
    }
    Ok(true)
}

/// What a window looks like. A contrast theme has its own colours, and this is the one behind everything.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub is_dark: bool,
    contrast: Option<u32>,
}

impl Look {
    /// `None` follows Windows.
    pub fn now(dark: Option<bool>) -> Self {
        Self::of(contrast(), || dark.unwrap_or_else(crate::window::is_dark))
    }

    fn of(contrast: Option<u32>, is_dark: impl Fn() -> bool) -> Self {
        Self { is_dark: contrast.map_or_else(is_dark, is_dark_colour), contrast }
    }

    /// The window behind the controls, as Windows wants its colours: blue, green, red.
    pub fn back(self) -> u32 {
        self.contrast.unwrap_or(if self.is_dark { 0x001F_1F1F } else { 0x00F3_F3F3 })
    }

    /// The bar at the top. In a contrast theme Windows knows best, also for the text in it.
    pub fn bar(self) -> u32 {
        const AS_WINDOWS: u32 = 0xFFFF_FFFF;
        if self.contrast.is_some() { AS_WINDOWS } else { self.back() }
    }
}

fn contrast() -> Option<u32> {
    // SAFETY: the structure has its size, and lives until the call is done.
    unsafe {
        let mut theme = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..std::mem::zeroed() };
        let asked = SystemParametersInfoW(SPI_GETHIGHCONTRAST, theme.cbSize, (&raw mut theme).cast(), 0);
        (asked != 0 && theme.dwFlags & HCF_HIGHCONTRASTON != 0).then(|| GetSysColor(COLOR_WINDOW))
    }
}

/// White is easier to read on it than black.
fn is_dark_colour(colour: u32) -> bool {
    let part = |n: usize| {
        let part = f64::from(colour.to_le_bytes()[n]) / 255.0;
        if part <= 0.04045 { part / 12.92 } else { ((part + 0.055) / 1.055).powf(2.4) }
    };
    let light = 0.2126 * part(0) + 0.7152 * part(1) + 0.0722 * part(2);
    1.05 / (light + 0.05) > (light + 0.05) / 0.05
}

/// The fonts that new controls have in a language, for tests.
#[doc(hidden)]
pub fn try_fonts(language: &str) -> Result<Vec<(&'static str, String)>> {
    crate::window::start_controls()?;
    use_language(language)?;
    let controls = [
        "<Button/>", "<Button Style=\"{StaticResource MainButton}\"/>", "<ToggleButton/>", "<HyperlinkButton/>", "<ComboBox/>",
        "<ComboBoxItem/>", "<TextBox/>", "<PasswordBox/>", "<ToolTip/>", "<ToggleSwitch/>", "<AutoSuggestBox/>", "<ListViewItem/>", "<ContentDialog/>",
        "<MenuFlyoutItem/>", "<ToggleMenuFlyoutItem/>", "<MenuFlyoutSubItem/>",
    ];
    let mut found = Vec::new();
    for xaml in controls {
        let control: Control = crate::xaml::load(xaml)?;
        control.ApplyTemplate()?;
        control.Measure(Size { Width: 300.0, Height: 300.0 })?;
        found.push((xaml, control.FontFamily()?.Source()?.to_string()));
    }
    for xaml in ["<TextBlock Style=\"{StaticResource Text}\"/>", "<TextBlock Style=\"{StaticResource Title}\"/>"] {
        found.push((xaml, crate::xaml::load::<TextBlock>(xaml)?.FontFamily()?.Source()?.to_string()));
    }
    Ok(found)
}

/// Takes the shadow off the list that is open in this control. Other lists and menus have a setting for it. The list is
/// dark or light like its control, and not like Windows was when the program started.
pub fn flatten(control: &impl Interface) -> Result<()> {
    if let Some(list) = crate::xaml::popup_in(&control.cast()?)? {
        let child = list.Child()?;
        child.SetShadow(None)?;
        child.cast::<FrameworkElement>()?.SetRequestedTheme(control.cast::<FrameworkElement>()?.ActualTheme()?)?;
    }
    Ok(())
}

thread_local! {
    /// The list that was opened last.
    static OPENED: RefCell<Weak<ComboBox>> = const { RefCell::new(Weak::new()) };
}

/// Each time the list opens, because Windows puts the shadow there then.
pub fn stay_flat(list: &ComboBox) -> Result<()> {
    list.DropDownOpened(&EventHandler::new(|list: windows_core::Ref<windows_core::IInspectable>, _| {
        crate::xaml::reported(flatten(list.ok()?));
        OPENED.set(list.ok()?.cast::<ComboBox>()?.downgrade()?);
        Ok(())
    }))?;
    Ok(())
}

/// Another window was clicked. Windows leaves the list open then, and a click into it breaks the program.
pub fn close_list() -> Result<()> {
    OPENED.replace(Weak::new()).upgrade().map_or(Ok(()), |list| list.SetIsDropDownOpen(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_language_has_its_fonts_before_those_of_others() {
        let second = |language: &str| fonts(language).split(", ").nth(1).unwrap();
        assert_eq!(["zh-Hans", "zh-Hant", "ja", "ko"].map(second), ["Microsoft YaHei UI", "Microsoft YaHei UI", "Yu Gothic UI", "Malgun Gothic"]);
        for language in &oddsnap_languages::LANGUAGES {
            assert!(fonts(language.code).starts_with("Segoe UI, "), "{}", language.code);
        }
        assert_eq!(fonts(""), fonts("en"));
    }

    #[test]
    fn a_contrast_theme_decides_what_is_dark() {
        let dark = Look::of(Some(0x0000_0000), || false);
        assert_eq!((dark.is_dark, dark.back(), dark.bar()), (true, 0, 0xFFFF_FFFF));
        let light = Look::of(Some(0x00FF_FFFF), || true);
        assert_eq!((light.is_dark, light.back()), (false, 0x00FF_FFFF));
        // The desert theme of Windows is light, and blue is dark although one part of it is full.
        assert!(!is_dark_colour(0x00EF_FAFF));
        assert!(is_dark_colour(0x00FF_0000));
        let usual = Look::of(None, || true);
        assert_eq!((usual.back(), usual.bar()), (0x001F_1F1F, 0x001F_1F1F));
    }
}
