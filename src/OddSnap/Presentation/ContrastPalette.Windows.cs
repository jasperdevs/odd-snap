using System.Windows.Media;
using Color = System.Windows.Media.Color;
using ResourceDictionary = System.Windows.ResourceDictionary;

namespace OddSnap.Presentation;

internal sealed partial record ContrastPalette
{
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
