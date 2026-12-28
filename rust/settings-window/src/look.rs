//! The controls of Windows look like Windows 10 unless they are told their colours and corners. These are those of
//! Windows 11. A high contrast theme keeps the colours of Windows.

/// Dark, light, and the controls that have it. An accent colour has how much of it there is.
const COLOURS: &[(&str, &str, &str)] = &[
    ("#202020", "#F3F3F3", "WindowFill"),
    ("#0DFFFFFF", "#B3FFFFFF", "CardFill"),
    ("#15FFFFFF", "#80F9F9F9", "CardFillPointerOver"),
    ("#08FFFFFF", "#4DF9F9F9", "CardFillPressed"),
    ("#19000000", "#0F000000", "CardStroke"),
    ("#15FFFFFF", "#0F000000", "LineFill SystemControlForegroundBaseLowBrush"),
    ("#FF99A4", "#C42B1C", "DangerText"),
    ("#FFFFFF", "#0B2FB8", "LogoFill"),
    ("#12FFFFFF", "#0D000000", "TagFill"),
    (
        "#2C2C2C",
        "#F9F9F9",
        "PaneFill ComboBoxDropDownBackground MenuFlyoutPresenterBackground ContentDialogBackground ToolTipBackground \
         AutoSuggestBoxSuggestionsListBackground",
    ),
    (
        "#66757575",
        "#26000000",
        "PaneStroke ComboBoxDropDownBorderBrush MenuFlyoutPresenterBorderBrush ContentDialogBorderBrush \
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
        "ButtonForegroundDisabled ComboBoxForegroundDisabled ComboBoxDropDownGlyphForegroundDisabled \
         TextControlForegroundDisabled TextControlPlaceholderForegroundDisabled MenuFlyoutItemForegroundDisabled \
         ToggleSwitchKnobFillOffDisabled ToggleButtonForegroundDisabled",
    ),
    (
        "#0FFFFFFF",
        "#B3FFFFFF",
        "ButtonBackground ToggleButtonBackground ToggleButtonBackgroundChecked ComboBoxBackground TextControlBackground",
    ),
    (
        "#15FFFFFF",
        "#80F9F9F9",
        "ButtonBackgroundPointerOver ToggleButtonBackgroundPointerOver ToggleButtonBackgroundCheckedPointerOver \
         ComboBoxBackgroundPointerOver TextControlBackgroundPointerOver",
    ),
    (
        "#08FFFFFF",
        "#4DF9F9F9",
        "ButtonBackgroundPressed ToggleButtonBackgroundPressed ToggleButtonBackgroundCheckedPressed \
         ComboBoxBackgroundPressed ButtonBackgroundDisabled ComboBoxBackgroundDisabled TextControlBackgroundDisabled",
    ),
    ("#B31E1E1E", "#FFFFFF", "TextControlBackgroundFocused"),
    (
        "#18FFFFFF",
        "#1F000000",
        "ControlStroke ButtonBorderBrush ButtonBorderBrushPointerOver ButtonBorderBrushPressed ButtonBorderBrushDisabled \
         ToggleButtonBorderBrush ToggleButtonBorderBrushPointerOver ToggleButtonBorderBrushPressed \
         ToggleButtonBorderBrushChecked ToggleButtonBorderBrushCheckedPointerOver ToggleButtonBorderBrushCheckedPressed \
         ComboBoxBorderBrush ComboBoxBorderBrushPointerOver ComboBoxBorderBrushPressed ComboBoxBorderBrushDisabled \
         TextControlBorderBrushDisabled",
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
    ("#000000", "#FFFFFF", "ToggleSwitchKnobFillOn ToggleSwitchKnobFillOnPointerOver ToggleSwitchKnobFillOnPressed AccentText"),
    ("#87FFFFFF", "#FFFFFF", "ToggleSwitchKnobFillOnDisabled"),
    (
        "accent 1",
        "accent 1",
        "Accent ToggleSwitchFillOn ToggleSwitchStrokeOn SliderTrackValueFill SliderThumbBackground HyperlinkButtonForeground",
    ),
    (
        "accent 0.9",
        "accent 0.9",
        "ToggleSwitchFillOnPointerOver ToggleSwitchStrokeOnPointerOver SliderTrackValueFillPointerOver \
         SliderThumbBackgroundPointerOver HyperlinkButtonForegroundPointerOver",
    ),
    (
        "accent 0.8",
        "accent 0.8",
        "ToggleSwitchFillOnPressed ToggleSwitchStrokeOnPressed SliderTrackValueFillPressed SliderThumbBackgroundPressed \
         HyperlinkButtonForegroundPressed",
    ),
];

/// Only what no control of Windows has.
const HIGH_CONTRAST: &[(&str, &str)] = &[
    ("Window", "WindowFill CardFill PaneFill TagFill Subtle AccentText"),
    ("WindowText", "CardStroke PaneStroke ControlStroke LineFill TextFirst TextSecond DangerText LogoFill"),
    ("Highlight", "Accent CardFillPointerOver CardFillPressed SubtlePointerOver SubtlePressed"),
];

const EDGE: &str = r##"<LinearGradientBrush x:Key="NAME" MappingMode="Absolute" StartPoint="0,0" EndPoint="0,2">
<LinearGradientBrush.RelativeTransform><ScaleTransform ScaleY="-1" CenterY="0.5"/></LinearGradientBrush.RelativeTransform>
<GradientStop Offset="0.5" Color="LINE"/><GradientStop Offset="1.0" Color="EDGE"/></LinearGradientBrush>"##;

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
    let (edge, line) = if dark { ("#12FFFFFF", "#8BFFFFFF") } else { ("#0F000000", "#72000000") };
    for (name, line) in [("", line), ("PointerOver", line), ("Focused", accent)] {
        let name = format!("TextControlBorderBrush{name}");
        text += &EDGE.replace("NAME", &name).replace("LINE", line).replace("EDGE", edge);
    }
    text + "</ResourceDictionary>"
}

/// For `Application.Resources`.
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

/// The window around the controls, as Windows wants its colours: blue, green, red.
pub fn window_colour(dark: bool) -> u32 {
    if dark { 0x0020_2020 } else { 0x00F3_F3F3 }
}
