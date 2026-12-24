using System.Windows.Media;
using OddSnap.Toolkit;

namespace System.Windows;

/// <summary>
/// How controls look on this system. Styles and templates are in Looks/Mac.xaml and Looks/Linux.xaml, the colors are here.
/// A look can also have its own version of something that a window defines: a style with the same key replaces the one of
/// the window, and one with the key "#Name" sets properties of the element with that name.
/// </summary>
public static class SystemLook
{
    private static readonly ResourceDictionary Colors = [];
    private static bool? _loaded;

    /// <summary>Whether it is that of a Mac. Only pictures of the look for tests set it.</summary>
    public static bool IsMac { get; internal set; } = OperatingSystem.IsMacOS();

    public static bool IsDark { get; private set; }

    /// <summary>The line between two rows of a box starts at the text on a Mac. On GNOME it goes all the way.</summary>
    public static double LineInset => IsMac ? 10 : 0;

    public static ResourceDictionary Resources { get; } = [];

    /// <summary>The app is made for the 14 pixels of Windows. The text of macOS has 13, and that of GNOME 11 points.</summary>
    internal static double TextScale => _loaded is null ? 1 : (IsMac ? 13 : 11 * 96 / 72.0) / 14;

    /// <summary>For an element of this type, or of the nearest one it is made from.</summary>
    internal static Style? StyleFor(Type type)
    {
        for (var current = type; current is not null && current != typeof(FrameworkElement); current = current.BaseType)
            if (Resources.TryFind(current, out var style))
                return (Style?)style;
        return null;
    }

    internal static Style? Replacement(object key) => key is string && Resources.TryFind(key, out var value) ? value as Style : null;

    public static void Apply(bool dark, Color accent)
    {
        IsDark = dark;
        foreach (var (key, color) in IsMac ? Mac(dark, accent) : Linux(dark, accent))
        {
            Brush brush = GlassOf(key) is { } glass && Desktop.Current.Glass != GlassKind.None ? new GlassBrush(color, glass) : new SolidColorBrush(color);
            brush.Freeze();
            Colors[key] = brush;
        }

        // Liquid Glass came with rounder menus.
        bool round = Desktop.Current.Glass == GlassKind.Liquid;
        Colors["PopupCornerRadius"] = new CornerRadius(round ? 13 : 7);
        Colors["PopupItemCornerRadius"] = new CornerRadius(round ? 8 : 5);
        Colors["SearchFieldCornerRadius"] = new CornerRadius(round ? 13 : 6);
        Colors["NavSelectedWeight"] = round ? FontWeights.SemiBold : FontWeights.Normal;

        if (_loaded != IsMac)
        {
            _loaded = IsMac;
            Resources.MergedDictionaries.Clear();
            Resources.MergedDictionaries.Add(Colors);
            using var stream = typeof(SystemLook).Assembly.GetManifestResourceStream(IsMac ? "Looks/Mac.xaml" : "Looks/Linux.xaml")!;
            Resources.MergedDictionaries.Add((ResourceDictionary)Markup.XamlReader.Load(stream));
        }

        Application.RaiseResourcesChanged();
    }

    private static GlassUse? GlassOf(string key) => key switch
    {
        "PopupBackgroundBrush" => GlassUse.Menu,
        "PanelBackgroundBrush" => GlassUse.Panel,
        "SidebarBackgroundBrush" => GlassUse.Sidebar,
        _ => null
    };

    private static Color C(uint rgb, double alpha = 1) => Color.FromArgb((byte)Math.Round(alpha * 255), (byte)(rgb >> 16), (byte)(rgb >> 8), (byte)rgb);

    /// <summary>Black or white, whichever can be read better on it.</summary>
    public static Color On(Color color) => color.R * 0.299 + color.G * 0.587 + color.B * 0.114 > 165 ? C(0, 0.85) : C(0xFFFFFF);

    private static Color Mix(Color color, uint other, double amount)
    {
        byte Part(byte from, uint to) => (byte)Math.Round(from + ((byte)to - from) * amount);
        return Color.FromRgb(Part(color.R, other >> 16), Part(color.G, other >> 8), Part(color.B, other));
    }

    private static IEnumerable<(string, Color)> Mac(bool dark, Color accent)
    {
        Color Ink(double light, double inDark) => dark ? C(0xFFFFFF, inDark) : C(0, light);
        var none = C(0, 0);
        IEnumerable<(string, Color)> before =
        [
            ("TextFillColorPrimaryBrush", Ink(0.85, 0.85)), ("TextFillColorSecondaryBrush", Ink(0.5, 0.55)), ("TextFillColorTertiaryBrush", Ink(0.26, 0.28)), ("TextFillColorDisabledBrush", Ink(0.26, 0.28)),
            ("AccentFillColorDefaultBrush", accent), ("AccentFillColorSecondaryBrush", Mix(accent, 0, 0.12)), ("AccentTextFillColorPrimaryBrush", accent),
            ("TextOnAccentFillColorPrimaryBrush", On(accent)), ("TextOnAccentFillColorSecondaryBrush", On(accent)),
            ("SolidBackgroundFillColorBaseBrush", dark ? C(0x262626) : C(0xF5F5F5)), ("SolidBackgroundFillColorTertiaryBrush", dark ? C(0x323232) : C(0xFFFFFF)), ("SolidBackgroundFillColorQuarternaryBrush", dark ? C(0x2E2E2E) : C(0xF6F6F6)),
            ("CardBackgroundFillColorDefaultBrush", Ink(0.028, 0.045)), ("CardBackgroundFillColorSecondaryBrush", Ink(0.05, 0.07)), ("CardStrokeColorDefaultBrush", Ink(0.06, 0.07)), ("CardStrokeColorDefaultSolidBrush", dark ? C(0x383838) : C(0xE4E4E4)),
            ("ControlFillColorDefaultBrush", dark ? C(0xFFFFFF, 0.18) : C(0xFFFFFF)), ("ControlFillColorSecondaryBrush", dark ? C(0xFFFFFF, 0.22) : C(0xFBFBFB)), ("ControlFillColorTertiaryBrush", dark ? C(0xFFFFFF, 0.3) : C(0xE8E8E8)),
            ("ControlStrokeColorDefaultBrush", dark ? C(0xFFFFFF, 0.06) : C(0, 0.14)), ("ControlStrokeColorSecondaryBrush", Ink(0.18, 0.1)), ("ControlStrongStrokeColorDisabledBrush", Ink(0.18, 0.1)), ("DividerStrokeColorDefaultBrush", Ink(0.08, 0.09)),
            ("SubtleFillColorSecondaryBrush", Ink(0.06, 0.09)), ("SubtleFillColorTertiaryBrush", Ink(0.11, 0.14)), ("LayerFillColorAltBrush", none),
            ("SurfaceStrokeColorDefaultBrush", Ink(0.12, 0.16)), ("SurfaceStrokeColorFlyoutBrush", Ink(0.12, 0.16)),
            ("DestructiveFillBrush", dark ? C(0xE0352B) : C(0xE5342A)), ("SystemFillColorCriticalBrush", dark ? C(0xFF453A) : C(0xD70015)), ("SystemFillColorCriticalBackgroundBrush", dark ? C(0xFF453A, 0.2) : C(0xFF3B30, 0.14)),
            ("SystemFillColorCautionBrush", dark ? C(0xFF9F0A) : C(0xB25000)), ("SystemFillColorAttentionBrush", accent), ("SystemFillColorSuccessBrush", dark ? C(0x32D74B) : C(0x248A3D)),
            ("PopupBackgroundBrush", dark ? C(0x2F2F31) : C(0xF4F4F4)), ("PanelBackgroundBrush", dark ? C(0x2E2E2E) : C(0xF6F6F6)), ("SidebarBackgroundBrush", dark ? C(0x2E2E2E) : C(0xF6F6F6)), ("TextFieldBackgroundBrush", dark ? C(0xFFFFFF, 0.07) : C(0xFFFFFF)), ("TextFieldBorderBrush", dark ? C(0xFFFFFF, 0.12) : C(0, 0.12)),
            ("ToolTipBackgroundBrush", dark ? C(0x2F2F31) : C(0xF0F0F0)), ("MenuHighlightBrush", accent), ("MenuHighlightTextBrush", On(accent)), ("NavSelectedBrush", accent), ("NavSelectedTextBrush", On(accent)), ("NavHoverBrush", none),
            ("ToggleSwitchOffBrush", Ink(0.11, 0.16)), ("ToggleSwitchOffHoverBrush", Ink(0.11, 0.16)), ("ToggleSwitchPressedBrush", C(0, 0.08)), ("ToggleSwitchThumbBrush", dark ? C(0xEDEDED) : C(0xFFFFFF)),
            ("ScrollBarThumbBrush", Ink(0.35, 0.4)), ("ScrollBarTrackBrush", none), ("ProgressBarTrackBrush", Ink(0.09, 0.13)), ("SliderTrackBrush", Ink(0.11, 0.16)), ("SliderThumbBrush", dark ? C(0xD8D8D8) : C(0xFFFFFF)),
            ("TextSelectionBrush", Mix(accent, dark ? 0x202020u : 0xFFFFFFu, dark ? 0.45 : 0.65)), ("TextCaretBrush", accent), ("HyperlinkForeground", accent), ("PressOverlayBrush", Ink(0.08, 0.12)), ("HoverOverlayBrush", none)
        ];
        if (Desktop.Current.Glass != GlassKind.Liquid)
            return before;
        // With Liquid Glass boxes and buttons lost their outlines. Measured in a window of macOS itself.
        return before.Concat(
        [
            ("SolidBackgroundFillColorBaseBrush", dark ? C(0x202021) : C(0xFFFFFF)), ("CardBackgroundFillColorDefaultBrush", Ink(0.031, 0.032)), ("CardStrokeColorDefaultBrush", none), ("DividerStrokeColorDefaultBrush", Ink(0.05, 0.048)),
            ("ControlFillColorDefaultBrush", Ink(0.077, 0.075)), ("ControlFillColorSecondaryBrush", Ink(0.077, 0.075)), ("ControlFillColorTertiaryBrush", Ink(0.14, 0.15)), ("ControlStrokeColorDefaultBrush", none),
            ("ToggleSwitchOffBrush", Ink(0.105, 0.097)), ("ToggleSwitchOffHoverBrush", Ink(0.105, 0.097)), ("ToggleSwitchThumbBrush", C(0xFFFFFF)), ("SliderThumbBrush", C(0xFFFFFF)), ("SliderTrackBrush", Ink(0.105, 0.097)),
            ("SidebarBackgroundBrush", dark ? C(0x26272A) : C(0xECEDEE)), ("NavSelectedBrush", Ink(0.095, 0.135)), ("NavSelectedTextBrush", Ink(0.85, 0.92))
        ]);
    }

    private static IEnumerable<(string, Color)> Linux(bool dark, Color accent)
    {
        // The colors of GNOME's own library, libadwaita.
        Color Ink(double alpha) => dark ? C(0xFFFFFF, alpha) : C(0x000006, alpha);
        return
        [
            ("TextFillColorPrimaryBrush", dark ? C(0xFFFFFF) : C(0x333338)), ("TextFillColorSecondaryBrush", dark ? C(0xFFFFFF, 0.65) : C(0x000006, 0.6)), ("TextFillColorTertiaryBrush", Ink(0.45)), ("TextFillColorDisabledBrush", Ink(0.4)),
            ("AccentFillColorDefaultBrush", accent), ("AccentFillColorSecondaryBrush", Mix(accent, 0xFFFFFF, 0.1)), ("AccentTextFillColorPrimaryBrush", Mix(accent, dark ? 0xFFFFFFu : 0u, dark ? 0.35 : 0.2)),
            ("TextOnAccentFillColorPrimaryBrush", On(accent)), ("TextOnAccentFillColorSecondaryBrush", On(accent)),
            ("SolidBackgroundFillColorBaseBrush", dark ? C(0x222226) : C(0xFAFAFB)), ("SolidBackgroundFillColorTertiaryBrush", dark ? C(0x2E2E32) : C(0xFFFFFF)), ("SolidBackgroundFillColorQuarternaryBrush", dark ? C(0x36363A) : C(0xFFFFFF)),
            ("CardBackgroundFillColorDefaultBrush", dark ? C(0xFFFFFF, 0.08) : C(0xFFFFFF)), ("CardBackgroundFillColorSecondaryBrush", dark ? C(0xFFFFFF, 0.11) : C(0xF5F5F6)),
            ("CardStrokeColorDefaultBrush", dark ? C(0, 0) : C(0x000006, 0.09)), ("CardStrokeColorDefaultSolidBrush", dark ? C(0x2E2E32) : C(0xE6E6E7)),
            ("ControlFillColorDefaultBrush", Ink(0.1)), ("ControlFillColorSecondaryBrush", Ink(0.15)), ("ControlFillColorTertiaryBrush", Ink(0.3)),
            ("ControlStrokeColorDefaultBrush", C(0, 0)), ("ControlStrokeColorSecondaryBrush", Ink(0.15)), ("ControlStrongStrokeColorDisabledBrush", Ink(0.15)), ("DividerStrokeColorDefaultBrush", dark ? C(0, 0.36) : C(0x000006, 0.09)),
            ("SubtleFillColorSecondaryBrush", Ink(0.07)), ("SubtleFillColorTertiaryBrush", Ink(0.13)), ("LayerFillColorAltBrush", C(0, 0)),
            ("SurfaceStrokeColorDefaultBrush", dark ? C(0xFFFFFF, 0.1) : C(0x000006, 0.12)), ("SurfaceStrokeColorFlyoutBrush", dark ? C(0xFFFFFF, 0.1) : C(0x000006, 0.12)),
            ("DestructiveFillBrush", dark ? C(0xC01C28) : C(0xE01B24)), ("SystemFillColorCriticalBrush", dark ? C(0xFF938C) : C(0xC30000)), ("SystemFillColorCriticalBackgroundBrush", dark ? C(0xC01C28, 0.35) : C(0xE01B24, 0.15)),
            ("SystemFillColorCautionBrush", dark ? C(0xFFC252) : C(0x905400)), ("SystemFillColorAttentionBrush", accent), ("SystemFillColorSuccessBrush", dark ? C(0x78E9AB) : C(0x007C3D)),
            ("PopupBackgroundBrush", dark ? C(0x36363A) : C(0xFFFFFF)), ("PanelBackgroundBrush", dark ? C(0x36363A) : C(0xFFFFFF)), ("SidebarBackgroundBrush", dark ? C(0x2E2E32) : C(0xEBEBED)), ("TextFieldBackgroundBrush", Ink(0.1)), ("TextFieldBorderBrush", C(0, 0)),
            ("ToolTipBackgroundBrush", C(0x1E1E20, 0.94)), ("MenuHighlightBrush", Ink(0.1)), ("MenuHighlightTextBrush", dark ? C(0xFFFFFF) : C(0x333338)), ("NavSelectedBrush", Ink(0.1)), ("NavSelectedTextBrush", dark ? C(0xFFFFFF) : C(0x333338)), ("NavHoverBrush", Ink(0.07)),
            ("ToggleSwitchOffBrush", Ink(0.15)), ("ToggleSwitchOffHoverBrush", Ink(0.2)), ("ToggleSwitchPressedBrush", Ink(0.08)), ("ToggleSwitchThumbBrush", C(0xFFFFFF)),
            ("ScrollBarThumbBrush", Ink(0.4)), ("ScrollBarTrackBrush", Ink(0.05)), ("ProgressBarTrackBrush", Ink(0.15)), ("SliderTrackBrush", Ink(0.15)), ("SliderThumbBrush", C(0xFFFFFF)),
            ("TextSelectionBrush", C((uint)(accent.R << 16 | accent.G << 8 | accent.B), 0.35)), ("TextCaretBrush", dark ? C(0xFFFFFF) : C(0x333338)), ("HyperlinkForeground", Mix(accent, dark ? 0xFFFFFFu : 0u, dark ? 0.35 : 0.2)),
            ("PressOverlayBrush", Ink(0.16)), ("HoverOverlayBrush", Ink(0.05))
        ];
    }
}
