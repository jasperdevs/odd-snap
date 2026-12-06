using System.Diagnostics;
using System.Windows.Media;
using Color = System.Windows.Media.Color;

namespace OddSnap.Presentation;

// Centralized theme colors.
public static class Theme
{
    public static bool IsDark { get; private set; } = true;

    /// <summary>The Windows contrast theme in use, or null. It replaces every color below.</summary>
    internal static ContrastPalette? Contrast { get; private set; }

    internal static Func<ContrastPalette?> ReadContrast { get; set; } = ContrastPalette.ReadFromWindows;

    // Backgrounds — Windows 11 Settings-inspired
    public static Color BgPrimary => Contrast?.Window ?? (IsDark ? C(31, 31, 31) : C(243, 243, 243));
    public static Color BgSecondary => Contrast?.Window ?? (IsDark ? C(30, 30, 30) : C(249, 249, 249));
    public static Color BgElevated => Contrast?.Window ?? (IsDark ? C(45, 45, 45) : C(255, 255, 255));
    public static Color BgHover => Contrast?.Window ?? (IsDark ? C(55, 55, 55) : C(229, 229, 229));
    public static Color BgCard => Contrast?.Window ?? (IsDark ? C(45, 45, 45) : C(255, 255, 255));
    public static Color BgOverlay => IsDark ? CA(0, 0, 0, 140) : CA(0, 0, 0, 100);

    // Text
    public static Color TextPrimary => Contrast?.WindowText ?? (IsDark ? C(245, 245, 245) : C(26, 26, 26));
    public static Color TextSecondary => Contrast?.WindowText ?? (IsDark ? C(162, 162, 162) : C(96, 96, 96));
    public static Color TextMuted => Contrast?.WindowText ?? (IsDark ? C(110, 110, 110) : C(128, 128, 128));

    // Borders
    public static Color Border => Contrast?.WindowText ?? (IsDark ? CA(255, 255, 255, 40) : CA(0, 0, 0, 22));
    public static Color BorderSubtle => Contrast?.WindowText ?? (IsDark ? CA(255, 255, 255, 24) : CA(0, 0, 0, 14));

    // Shared stroke: the one white outline used on preview, toast, buttons, cards
    public static Color Stroke => Contrast?.WindowText ?? (IsDark ? CA(255, 255, 255, 0xCC) : CA(0, 0, 0, 0x40));
    public const double StrokeThickness = 1.5;
    public static SolidColorBrush StrokeBrush() => Brush(Stroke);

    // Accent (monochrome - white tint in dark, dark tint in light)
    public static Color Accent => Contrast?.Highlight ?? (IsDark ? C(255, 255, 255) : C(0, 0, 0));
    /// <summary>
    /// The Windows accent in the shade Windows uses for the current theme, and the text color that
    /// goes on it. Published from the WPF-UI theme so GDI-drawn capture UI and the windows match.
    /// </summary>
    public static Color AccentFill { get; private set; } = C(76, 194, 255);
    public static Color TextOnAccent { get; private set; } = C(0, 0, 0);
    public static Color AccentSubtle => Contrast?.Window ?? (IsDark ? CA(255, 255, 255, 15) : CA(0, 0, 0, 18));
    public static Color AccentHover => Contrast?.Window ?? (IsDark ? CA(255, 255, 255, 25) : CA(0, 0, 0, 28));
    public static Color DangerHover => IsDark ? CA(196, 43, 28, 210) : CA(196, 43, 28, 225);

    // Selection
    public static Color SelectionBg => Contrast?.Window ?? (IsDark ? CA(255, 255, 255, 20) : CA(0, 0, 0, 10));

    // Window chrome
    public static Color TitleBar => Contrast?.Window ?? (IsDark ? C(26, 26, 26) : C(240, 240, 240));
    public static Color WindowBorder => Contrast?.WindowText ?? (IsDark ? CA(255, 255, 255, 18) : CA(0, 0, 0, 20));
    public static Color CardBg => Contrast?.Window ?? (IsDark ? C(45, 45, 45) : C(255, 255, 255));
    public static Color TabActiveBg => Contrast?.Window ?? (IsDark ? CA(255, 255, 255, 21) : CA(0, 0, 0, 16));
    public static Color TabHoverBg => Contrast?.Window ?? (IsDark ? CA(255, 255, 255, 12) : CA(0, 0, 0, 10));
    public static Color PreviewStroke => Contrast?.WindowText ?? (IsDark ? CA(0, 0, 0, 64) : CA(0, 0, 0, 25));

    // Section icon tints
    public static Color SectionIconBg => Contrast?.Window ?? (IsDark ? CA(255, 255, 255, 14) : CA(0, 0, 0, 8));
    public static Color SectionIconFg => Contrast?.WindowText ?? (IsDark ? CA(255, 255, 255, 200) : CA(0, 0, 0, 170));

    // Separator
    public static Color Separator => Contrast?.WindowText ?? (IsDark ? CA(255, 255, 255, 16) : CA(0, 0, 0, 10));

    // Toast background (needs to be opaque enough to read)
    public static Color ToastBg => Contrast?.Window ?? (IsDark ? C(48, 48, 48) : C(252, 252, 252));
    public static Color ToastBorder => Contrast?.WindowText ?? (IsDark ? CA(255, 255, 255, 30) : CA(0, 0, 0, 18));

    // Loading shimmer overlay (OCR translation)
    public static Color Shimmer => Contrast?.Window ?? (IsDark ? CA(255, 255, 255, 20) : CA(0, 0, 0, 18));

    // Floating capture chrome (rendered via GDI on the WinForms capture surfaces).
    // Helpers.UiChrome converts these to System.Drawing colors — add new surface
    // tokens here, not there, so the WPF and GDI palettes cannot drift.
    public static Color SurfaceWindowBackground => Contrast?.Window ?? (IsDark ? C(28, 28, 28) : C(245, 245, 245));
    public static Color SurfaceBackground => Contrast?.Window ?? (IsDark ? C(44, 44, 44) : C(249, 249, 249)); // Windows 11 flyout
    public static Color SurfaceElevated => Contrast?.Window ?? (IsDark ? C(56, 56, 56) : C(255, 255, 255));
    public static Color SurfaceBorder => Contrast?.WindowText ?? (IsDark ? CA(255, 255, 255, 24) : CA(0, 0, 0, 24));
    public static Color SurfaceBorderStrong => Contrast?.WindowText ?? (IsDark ? CA(255, 255, 255, 34) : CA(0, 0, 0, 36));
    public static Color SurfaceBorderSubtle => Contrast?.WindowText ?? (IsDark ? CA(255, 255, 255, 16) : CA(0, 0, 0, 14));
    public static Color SurfaceStroke => Contrast?.WindowText ?? (CA(0x75, 0x75, 0x75, 0x66)); // SurfaceStrokeColorDefault
    public static Color SurfacePressed => Contrast?.Window ?? (IsDark ? CA(255, 255, 255, 10) : CA(0, 0, 0, 6)); // SubtleFillColorTertiary
    public static Color SurfaceSelected => Contrast?.Window ?? (IsDark ? CA(255, 255, 255, 21) : CA(0, 0, 0, 15));
    public static Color SurfaceTextPrimary => Contrast?.WindowText ?? (IsDark ? C(255, 255, 255) : C(24, 24, 24));
    public static Color SurfaceTextSecondary => Contrast?.WindowText ?? (IsDark ? CA(255, 255, 255, 197) : CA(0, 0, 0, 158));
    public static Color SurfaceTextMuted => Contrast?.WindowText ?? (IsDark ? CA(255, 255, 255, 135) : CA(0, 0, 0, 114));
    public static Color SurfaceHover => Contrast?.Window ?? (IsDark ? CA(255, 255, 255, 15) : CA(0, 0, 0, 9)); // SubtleFillColorSecondary
    public static Color SurfacePill => Contrast?.Window ?? (IsDark ? C(44, 44, 44) : C(249, 249, 249));
    public static Color SurfaceTooltip => Contrast?.Window ?? (IsDark ? C(44, 44, 44) : C(249, 249, 249));
    public static Color SurfaceShadow => CA(0, 0, 0, IsDark ? (byte)60 : (byte)34);
    public static Color SurfaceDimOverlay => CA(0, 0, 0, IsDark ? (byte)35 : (byte)18);
    public static Color SurfaceSelectionOverlay => CA(0, 0, 0, IsDark ? (byte)100 : (byte)72);

    // Settings window palette (slightly tuned variants of the base surfaces).
    // SettingsWindow.ApplyThemeColors publishes these into its resource dictionary.
    public static Color SettingsCardBg => Contrast?.Window ?? (IsDark ? C(43, 43, 43) : C(255, 255, 255));
    public static Color SettingsInputBg => Contrast?.Window ?? (IsDark ? C(36, 36, 36) : C(249, 249, 249));
    public static Color SettingsTabActive => Contrast?.Window ?? (IsDark ? CA(255, 255, 255, 26) : CA(0, 0, 0, 18));
    public static Color SettingsTabHover => Contrast?.Window ?? (IsDark ? CA(255, 255, 255, 16) : CA(0, 0, 0, 12));
    public static Color SettingsInputBorder => Contrast?.WindowText ?? (IsDark ? CA(255, 255, 255, 28) : CA(0, 0, 0, 22));
    public static Color SettingsWindowBorder => Contrast?.WindowText ?? (IsDark ? CA(255, 255, 255, 30) : CA(0, 0, 0, 22));
    public static Color SettingsSeparator => Contrast?.WindowText ?? (IsDark ? CA(255, 255, 255, 20) : CA(0, 0, 0, 18));

    // Scrollbar thumb palette. Kept subtle so thin scrollbars do not draw
    // attention, with a brighter hover/drag state for affordance.
    public static Color ScrollThumb => Contrast?.WindowText ?? (IsDark ? CA(255, 255, 255, 70) : CA(0, 0, 0, 60));
    public static Color ScrollThumbHover => Contrast?.Highlight ?? (IsDark ? CA(255, 255, 255, 120) : CA(0, 0, 0, 100));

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

    public static void Refresh()
    {
        Contrast = ReadContrast();
        IsDark = Contrast?.IsDark ?? DetectDarkMode();
    }

    /// <summary>Reads a color from Windows Settings, Personalization, Colors.</summary>
    public static Color GetWindowsColor(Windows.UI.ViewManagement.UIColorType type)
    {
        var color = new Windows.UI.ViewManagement.UISettings().GetColorValue(type);
        return C(color.R, color.G, color.B);
    }

    /// <summary>
    /// Windows puts black text on the accent in dark mode and white text in light mode. With a very dark
    /// or very pale accent that is unreadable and buttons look disabled, so shift such a shade just far
    /// enough. Ordinary accents are returned unchanged.
    /// </summary>
    internal static Color EnsureReadableAccent(Color accent, bool dark)
        => EnsureContrast(accent, dark ? C(0, 0, 0) : C(255, 255, 255), lighten: dark, minimum: 5);

    /// <summary>Lightens or darkens a color until it reaches the given contrast with another one.</summary>
    internal static Color EnsureContrast(Color color, Color against, bool lighten, double minimum)
    {
        byte target = lighten ? (byte)255 : (byte)0;
        var result = color;
        for (int step = 1; step <= 20 && ContrastRatio(result, against) < minimum; step++)
        {
            double amount = step / 20d;
            byte Mix(byte from) => (byte)Math.Round(from + (target - from) * amount);
            result = C(Mix(color.R), Mix(color.G), Mix(color.B));
        }

        return result;
    }

    /// <summary>WCAG 2 contrast ratio, from 1 (identical) to 21 (black on white).</summary>
    internal static double ContrastRatio(Color a, Color b)
    {
        static double Linear(byte channel)
        {
            double value = channel / 255d;
            return value <= 0.04045 ? value / 12.92 : Math.Pow((value + 0.055) / 1.055, 2.4);
        }

        static double Luminance(Color c) => 0.2126 * Linear(c.R) + 0.7152 * Linear(c.G) + 0.0722 * Linear(c.B);

        double first = Luminance(a), second = Luminance(b);
        return (Math.Max(first, second) + 0.05) / (Math.Min(first, second) + 0.05);
    }

    // Not Contrast itself: opening a menu refreshes that before the change notification arrives.
    private static ContrastPalette? _lastContrast = ReadContrast();
    private static Color _lastAccent = GetWindowsColor(Windows.UI.ViewManagement.UIColorType.Accent);

    /// <summary>Raised on the UI thread after the OS light/dark preference or accent color changes and app-level resources have been re-applied.</summary>
    public static event Action? Changed;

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

    private static Color C(byte r, byte g, byte b) => Color.FromRgb(r, g, b);
    private static Color CA(byte r, byte g, byte b, byte a) => Color.FromArgb(a, r, g, b);
}
