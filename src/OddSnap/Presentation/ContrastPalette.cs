using System.Windows.Media;
using Color = System.Windows.Media.Color;
using ResourceDictionary = System.Windows.ResourceDictionary;

namespace OddSnap.Presentation;

/// <summary>
/// The colors of the Windows contrast theme in use (Settings, Accessibility, Contrast themes).
/// People can edit these themes, so every color has to come from Windows.
/// </summary>
internal sealed record ContrastPalette(
    Color Window, Color WindowText, Color Highlight, Color HighlightText,
    Color Link, Color DisabledText, Color Button, Color ButtonText)
{
    /// <summary>The current contrast theme, or null when none is on.</summary>
    public static ContrastPalette? ReadFromWindows()
    {
        if (!System.Windows.Forms.SystemInformation.HighContrast)
            return null;

        static Color From(System.Drawing.Color color) => Color.FromRgb(color.R, color.G, color.B);
        return new ContrastPalette(
            From(System.Drawing.SystemColors.Window),
            From(System.Drawing.SystemColors.WindowText),
            From(System.Drawing.SystemColors.Highlight),
            From(System.Drawing.SystemColors.HighlightText),
            From(System.Drawing.SystemColors.HotTrack),
            From(System.Drawing.SystemColors.GrayText),
            From(System.Drawing.SystemColors.ButtonFace),
            From(System.Drawing.SystemColors.ControlText));
    }

    public bool IsDark => Theme.ContrastRatio(Window, Colors.White) > Theme.ContrastRatio(Window, Colors.Black);

    /// <summary>
    /// WPF-UI's contrast theme has the right color role for every control state but a fixed palette.
    /// Returns its brushes with each role filled in from Windows.
    /// </summary>
    public ResourceDictionary CreateControlBrushes()
    {
        var source = new ResourceDictionary
        {
            Source = new Uri("pack://application:,,,/Wpf.Ui;component/Resources/Theme/HC1.xaml", UriKind.Absolute)
        };

        var roles = new Dictionary<Color, Color>();
        void Role(string name, Color color) => roles.TryAdd((Color)source[$"SystemColor{name}Color"], color);
        Role("Window", Window);
        Role("WindowText", WindowText);
        Role("Highlight", Highlight);
        Role("HighlightText", HighlightText);
        Role("Hotlight", Link);
        Role("GrayText", DisabledText);
        Role("ButtonFace", Button);
        Role("ButtonText", ButtonText);

        var result = new ResourceDictionary();
        foreach (var key in source.Keys)
        {
            if (source[key] is not SolidColorBrush brush)
                continue;

            if (roles.TryGetValue(brush.Color, out var color))
                result[key] = CreateBrush(color, brush.Opacity);
            else if (key is string name && name.StartsWith("SystemFillColor", StringComparison.Ordinal))
                // Status colors: contrast themes have no red or green, so the icon and text carry the meaning.
                result[key] = CreateBrush(name.Contains("Background", StringComparison.Ordinal) ? Window : WindowText);
        }

        // WPF-UI uses plain window text on the highlight color, which some contrast themes make unreadable.
        foreach (var key in new[] { "Primary", "Secondary", "SelectedText" })
            result[$"TextOnAccentFillColor{key}Brush"] = CreateBrush(HighlightText);
        foreach (var key in new[] { "Default", "Secondary", "Tertiary", "SelectedTextBackground" })
            result[$"AccentFillColor{key}Brush"] = CreateBrush(Highlight);
        foreach (var key in new[] { "Primary", "Secondary", "Tertiary" })
            result[$"AccentTextFillColor{key}Brush"] = CreateBrush(Link);
        result["SystemFillColorAttentionBrush"] = CreateBrush(Highlight);
        return result;
    }

    private static SolidColorBrush CreateBrush(Color color, double opacity = 1)
    {
        var brush = new SolidColorBrush(color) { Opacity = opacity };
        brush.Freeze();
        return brush;
    }
}
