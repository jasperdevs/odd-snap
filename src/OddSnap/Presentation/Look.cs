using System.Windows;
using System.Windows.Media;
using Brushes = System.Windows.Media.Brushes;
using Color = System.Windows.Media.Color;

namespace OddSnap.Presentation;

/// <summary>
/// The one look of every surface: flat fills, no outlines, and no shadows but the one Windows gives its windows. Capture bars, toasts, menus, windows and
/// dialogs all take it from here. Contrast themes keep their outlines, because there they are what shows the shape.
/// </summary>
public static class Look
{
    /// <summary>Corners of what floats or is a window of its own, as in Windows.</summary>
    public const int SurfaceRadius = 8;

    /// <summary>Corners of what is on it: buttons, boxes, list items, pictures and small labels.</summary>
    public const int ControlRadius = 4;

    /// <summary>The thickness of an outline around a surface: none, except in contrast themes.</summary>
    public const string OutlineKey = "SurfaceOutlineThickness";
    public static Thickness Outline => new(Theme.Contrast is null ? 0 : 1);

    public static Color Surface(bool dark) => dark ? Color.FromRgb(44, 44, 44) : Color.FromRgb(243, 243, 243);

    /// <summary>Tooltips, menus and lists that open over a window.</summary>
    public static Color Popup(bool dark) => dark ? Color.FromRgb(56, 56, 56) : Color.FromRgb(228, 228, 228);

    /// <summary>Brushes that Windows' own controls read by name.</summary>
    public static ResourceDictionary CreateControlBrushes(bool dark, System.Windows.Media.Brush accent)
    {
        var brushes = new ResourceDictionary();
        foreach (var key in (string[])
                 [
                     "SurfaceStrokeColorDefaultBrush", "SurfaceStrokeColorFlyoutBrush", "CardStrokeColorDefaultBrush",
                     "CardStrokeColorDefaultSolidBrush", "ControlStrokeColorDefaultBrush", "ControlStrokeColorSecondaryBrush",
                     "ControlElevationBorderBrush", "AccentControlElevationBorderBrush", "TextControlElevationBorderBrush", "CircleElevationBorderBrush", "ControlStrokeColorOnAccentDefaultBrush",
                     "ButtonBorderBrushDisabled", "ButtonBorderBrushPressed", "ToggleButtonBorderBrushDisabled", "ToggleButtonBorderBrushPressed",
                     "ComboBoxBorderBrushDisabled", "TextControlBorderBrushDisabled", "ToolTipBorderBrush", "SnackBarBorderBrush", "ProgressBarBorderBrush",
                     "CardBorderBrush", "CardBorderBrushDisabled", "CardBorderBrushPressed", "InfoBarBorderBrush",
                     "ExpanderHeaderBorderBrush", "ExpanderHeaderBorderPointerOverBrush", "ExpanderHeaderDisabledBorderBrush",
                     "ComboBoxDropDownBorderBrush", "ContextMenuBorderBrush", "FlyoutBorderBrush",
                 ])
            brushes[key] = Brushes.Transparent;

        // Switches, sliders and the line under a text box have a shade of their own, next to buttons in the usual one.
        foreach (var key in (string[])
                 [
                     "ToggleSwitchFillOn", "ToggleSwitchStrokeOn", "SliderThumbBackground", "TextControlFocusedBorderBrush",
                     "RadioButtonOuterEllipseCheckedStroke", "CheckBoxCheckBackgroundFillChecked", "ToggleButtonBackgroundChecked",
                     "ComboBoxItemPillFillBrush", "ListViewItemPillFillBrush", "ProgressBarForeground", "ProgressRingForegroundThemeBrush",
                     "BadgeBackground", "InfoBarInformationalSeverityIconBackground",
                 ])
            brushes[key] = accent;

        // Without a shadow or an outline, what opens over a window needs a shade of its own to be seen.
        foreach (var key in (string[])["ToolTipBackground", "ContextMenuBackground", "FlyoutBackground", "ComboBoxDropDownBackground"])
            brushes[key] = Theme.Brush(Popup(dark));

        brushes["SolidBackgroundFillColorQuarternaryBrush"] = Theme.Brush(Surface(dark));
        if (!dark)
        {
            // White boxes on white cards were only told apart by their outline.
            var disabled = Theme.Brush(Color.FromArgb(6, 0, 0, 0));
            foreach (var (key, alpha) in (ReadOnlySpan<(string, byte)>)[("ControlFillColorDefaultBrush", 13), ("ControlFillColorSecondaryBrush", 22), ("ControlFillColorTertiaryBrush", 8)])
                brushes[key] = Theme.Brush(Color.FromArgb(alpha, 0, 0, 0));
            foreach (var control in (string[])["Button", "ToggleButton", "ComboBox", "TextControl"])
            {
                brushes[control + "Background"] = brushes["ControlFillColorDefaultBrush"];
                brushes[control + "BackgroundPointerOver"] = brushes["ControlFillColorSecondaryBrush"];
                brushes[control + "BackgroundDisabled"] = disabled;
            }
            brushes["ButtonBackgroundPressed"] = brushes["ToggleButtonBackgroundPressed"] = brushes["ControlFillColorTertiaryBrush"];
        }

        // A text box keeps its fill while typing. The line under it shows where the text goes.
        brushes["TextControlBackgroundFocused"] = dark ? Theme.Brush(Color.FromArgb(15, 255, 255, 255)) : brushes["ControlFillColorDefaultBrush"];
        return brushes;
    }
}
