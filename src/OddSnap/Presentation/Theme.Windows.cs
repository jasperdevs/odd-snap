using System.Diagnostics;
using System.Windows.Media;
using Color = System.Windows.Media.Color;

namespace OddSnap.Presentation;

public static partial class Theme
{
    internal static Func<ContrastPalette?> ReadContrast { get; set; } = ContrastPalette.ReadFromWindows;
    public static SolidColorBrush StrokeBrush() => Brush(Stroke);

    public static SolidColorBrush Brush(Color c) { var b = new SolidColorBrush(c); b.Freeze(); return b; }

    public static void ApplyTo(System.Windows.ResourceDictionary resources)
    {
        // Every write to the app resources restyles all open windows, so collect the final values first
        // and only write the ones that changed.
        var brushes = new Dictionary<string, System.Windows.Media.Brush>();
        brushes["ChromeButtonBackground"] = Brush(BgSecondary);
        brushes["ChromeButtonForeground"] = Brush(TextPrimary);
        brushes["ChromeButtonBorderBrush"] = Brush(BorderSubtle);
        brushes["ChromeButtonHoverBrush"] = Brush(BgHover);
        brushes["ChromeButtonPressedBrush"] = Brush(SelectionBg);
        brushes["ChromeDangerButtonBackground"] = Brush(IsDark ? CA(196, 43, 28, 42) : CA(196, 43, 28, 24));
        brushes["ChromeDangerButtonBorderBrush"] = Brush(IsDark ? CA(196, 43, 28, 92) : CA(196, 43, 28, 72));
        brushes["ThemeTextPrimaryBrush"] = Brush(TextPrimary);
        brushes["ThemeTextSecondaryBrush"] = Brush(TextSecondary);
        brushes["ThemeMutedBrush"] = Brush(TextMuted);
        brushes["ThemeCardBrush"] = Brush(BgCard);
        brushes["ThemeWindowBackgroundBrush"] = Brush(BgPrimary);
        brushes["ThemeInputBackgroundBrush"] = Brush(BgSecondary);
        brushes["ThemeInputBorderBrush"] = Brush(BorderSubtle);
        brushes["ThemeTabHoverBrush"] = Brush(TabHoverBg);
        brushes["ThemeTabActiveBrush"] = Brush(TabActiveBg);
        brushes["ThemeWindowBorderBrush"] = Brush(WindowBorder);
        brushes["ThemeSeparatorBrush"] = Brush(Separator);
        brushes["ThemeAccentBrush"] = Brush(Accent);
        AliasFluentBrushes(resources, brushes);

        foreach (var (key, brush) in brushes)
        {
            if (!IsSameBrush(resources[key], brush))
                resources[key] = brush;
        }
    }

    private static bool IsSameBrush(object? current, System.Windows.Media.Brush brush)
        => ReferenceEquals(current, brush) ||
           (current is SolidColorBrush a && brush is SolidColorBrush b && a.Color == b.Color && a.Opacity == b.Opacity);

    // OddSnap's own brush keys, pointed at the Windows 11 (WPF-UI) theme brushes so any
    // surface still using them matches the Windows controls exactly. Only applies once the
    // WPF-UI theme dictionary is merged into the app resources.
    private static readonly (string Key, string Fluent)[] FluentBrushAliases =
    {
        ("ThemeTextPrimaryBrush", "TextFillColorPrimaryBrush"),
        ("ThemeTextSecondaryBrush", "TextFillColorSecondaryBrush"),
        ("ThemeMutedBrush", "TextFillColorTertiaryBrush"),
        ("ThemeCardBrush", "CardBackgroundFillColorDefaultBrush"),
        ("ThemeWindowBackgroundBrush", "SolidBackgroundFillColorBaseBrush"),
        ("ThemeInputBackgroundBrush", "ControlFillColorDefaultBrush"),
        ("ThemeInputBorderBrush", "ControlStrokeColorDefaultBrush"),
        ("ThemeTabHoverBrush", "SubtleFillColorTertiaryBrush"),
        ("ThemeTabActiveBrush", "SubtleFillColorSecondaryBrush"),
        ("ThemeWindowBorderBrush", "SurfaceStrokeColorDefaultBrush"),
        ("ThemeSeparatorBrush", "DividerStrokeColorDefaultBrush"),
        ("ThemeAccentBrush", "AccentFillColorDefaultBrush"),
        ("ChromeButtonBackground", "ControlFillColorDefaultBrush"),
        ("ChromeButtonForeground", "TextFillColorPrimaryBrush"),
        ("ChromeButtonBorderBrush", "ControlStrokeColorDefaultBrush"),
        ("ChromeButtonHoverBrush", "ControlFillColorSecondaryBrush"),
        ("ChromeButtonPressedBrush", "ControlFillColorTertiaryBrush"),
    };

    private static void AliasFluentBrushes(
        System.Windows.ResourceDictionary resources,
        Dictionary<string, System.Windows.Media.Brush> brushes)
    {
        foreach (var (key, fluent) in FluentBrushAliases)
        {
            if (resources[fluent] is System.Windows.Media.Brush brush)
                brushes[key] = brush;
        }

        if (resources["AccentFillColorDefaultBrush"] is SolidColorBrush accent)
            AccentFill = Color.FromRgb(accent.Color.R, accent.Color.G, accent.Color.B);
        if (resources["TextOnAccentFillColorPrimaryBrush"] is SolidColorBrush onAccent)
            TextOnAccent = Color.FromRgb(onAccent.Color.R, onAccent.Color.G, onAccent.Color.B);
    }

    /// <summary>Reads a color from Windows Settings, Personalization, Colors.</summary>
    public static Color GetWindowsColor(Windows.UI.ViewManagement.UIColorType type)
    {
        var color = new Windows.UI.ViewManagement.UISettings().GetColorValue(type);
        return C(color.R, color.G, color.B);
    }

    // Not Contrast itself: opening a menu refreshes that before the change notification arrives.
    private static ContrastPalette? _lastContrast = ReadContrast();
    private static Color _lastAccent = GetWindowsColor(Windows.UI.ViewManagement.UIColorType.Accent);

    /// <summary>Re-detect the OS theme, push the palette app-wide, refresh DWM chrome on open windows, and notify subscribers.</summary>
    public static void OnSystemThemeChanged()
    {
        bool wasDark = IsDark;
        var previousContrast = _lastContrast;
        Refresh();

        var app = System.Windows.Application.Current;
        if (app is null)
            return;

        ApplyTo(app.Resources);
        foreach (System.Windows.Window window in app.Windows)
        {
            var hwnd = new System.Windows.Interop.WindowInteropHelper(window).Handle;
            if (hwnd != IntPtr.Zero)
                Native.Dwm.TrySetImmersiveDarkMode(hwnd, IsDark);
        }

        var accent = GetWindowsColor(Windows.UI.ViewManagement.UIColorType.Accent);
        bool accentChanged = accent != _lastAccent;
        _lastAccent = accent;
        _lastContrast = Contrast;
        if (wasDark != IsDark || accentChanged || previousContrast != Contrast)
            Changed?.Invoke();
    }

    private static bool DetectDarkMode()
    {
        try
        {
            using var key = Microsoft.Win32.Registry.CurrentUser.OpenSubKey(
                @"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
            var val = key?.GetValue("AppsUseLightTheme");
            return val is int i && i == 0;
        }
        catch (Exception ex)
        {
            Trace.TraceWarning("Failed to read the Windows app theme; using dark mode. {0}", ex);
            return true;
        }
    }
}
