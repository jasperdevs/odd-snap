using System.Drawing;
using System.Drawing.Text;
using System.Runtime.InteropServices;
using OddSnap.Services;

namespace OddSnap.Helpers;

/// <summary>
/// Shared visual tokens for the capture chrome, pickers, and other floating surfaces.
/// Keeps spacing, typography, and icon sizing aligned across the app.
/// </summary>
public static class UiChrome
{
    public const int SurfacePadding = 10;
    public const int SurfaceGap = 8;
    public const int SurfaceRadius = 8;

    public const int ToolbarHeight = 48;
    public const int ToolbarButtonSize = 36;
    public const int ToolbarButtonSpacing = 3;
    public const int ToolbarTopMargin = 14;
    public const int ToolbarGroupGap = 10;
    public const int ToolbarInnerPadding = 8;
    public const int ToolbarFlyoutPadding = 7;
    public const float ToolbarCornerRadius = 8f;

    public const int PopupMargin = 20;
    public const int PopupGap = 8;
    public const int PopupRadius = 8;

    public const float IconGlyphSize = 15f;
    public const float ChromeBodySize = 9.5f;
    public const float ChromeBodyBoldSize = 10f;
    public const float ChromeSmallSize = 8.25f;
    public const float ChromeTitleSize = 11f;
    public const float ChromeHintSize = 13f;
    public const string DefaultFontFamily = "Segoe UI";

    public static double UiScale { get; private set; } = 1.0;

    /// <summary>Called when a capture or the editor starts, on its thread. The mouse is on the screen it is for.</summary>
    public static void SetUiScale(double scale)
    {
        UiScale = Math.Clamp(double.IsFinite(scale) ? scale : 1.0, 0.8, 1.4);
        UseScreenAt(System.Windows.Forms.Cursor.Position);
    }

    /// <summary>
    /// How much larger than 100% the screen with the capture chrome shows things. The chrome is painted in real
    /// pixels, so without this it is tiny on a screen set to 150% or 200%. Per thread: every overlay and editor has
    /// its own, and they can be on different screens.
    /// </summary>
    public static double DpiScale => _dpiScale > 0 ? _dpiScale : 1.0;

    [ThreadStatic] private static double _dpiScale;

    /// <summary>The size setting and the screen together.</summary>
    public static double Scale => UiScale * DpiScale;

    public static void SetDpiScale(double scale)
        => _dpiScale = Math.Clamp(double.IsFinite(scale) ? scale : 1.0, 1.0, 5.0);

    /// <summary>Sizes the chrome of this thread for the screen that has this point. True when that changed something.</summary>
    public static bool UseScreenAt(Point screenPoint)
    {
        double before = DpiScale;
        SetDpiScale(DpiScaleAt(screenPoint));
        return before != DpiScale;
    }

    /// <summary>How much larger than 100% the screen with the mouse shows things. From any thread.</summary>
    public static double ScaleUnderMouse()
    {
        using var pixels = new Native.PerMonitorDpiScope();
        return DpiScaleAt(System.Windows.Forms.Cursor.Position);
    }

    private static double DpiScaleAt(Point screenPoint)
    {
        try
        {
            using var perMonitor = new Native.PerMonitorDpiScope();
            var monitor = MonitorFromPoint(screenPoint, 2 /* MONITOR_DEFAULTTONEAREST */);
            return monitor != IntPtr.Zero && Native.Shcore.GetDpiForMonitor(monitor, Native.Shcore.MonitorDpiType.EffectiveDpi, out uint dpi, out _) == 0 && dpi > 0
                ? dpi / 96.0
                : 1.0;
        }
        catch
        {
            return 1.0; // before Windows 8.1
        }
    }

    [DllImport("user32.dll")]
    private static extern IntPtr MonitorFromPoint(Point point, uint flags);

    public static int ScaleInt(int value)
        => Math.Max(1, (int)Math.Round(value * Scale, MidpointRounding.AwayFromZero));

    public static float ScaleFloat(float value)
        => (float)(value * Scale);

    public static int ScaledSurfacePadding => ScaleInt(SurfacePadding);
    public static int ScaledSurfaceGap => ScaleInt(SurfaceGap);
    public static int ScaledSurfaceRadius => ScaleInt(SurfaceRadius);
    public static int ScaledToolbarHeight => ScaleInt(ToolbarHeight);
    public static int ScaledToolbarButtonSize => ScaleInt(ToolbarButtonSize);
    public static int ScaledToolbarButtonSpacing => ScaleInt(ToolbarButtonSpacing);
    public static int ScaledToolbarTopMargin => ScaleInt(ToolbarTopMargin);
    public static int ScaledToolbarGroupGap => ScaleInt(ToolbarGroupGap);
    public static int ScaledToolbarInnerPadding => ScaleInt(ToolbarInnerPadding);
    public static int ScaledToolbarFlyoutPadding => ScaleInt(ToolbarFlyoutPadding);
    public static float ScaledToolbarCornerRadius => ScaleFloat(ToolbarCornerRadius);
    public static int ScaledPopupMargin => ScaleInt(PopupMargin);
    public static int ScaledPopupGap => ScaleInt(PopupGap);
    public static int ScaledPopupRadius => ScaleInt(PopupRadius);

    /// <summary>Milliseconds until a button says what it does. Only long enough to not flicker when sweeping across.</summary>
    public const int ToolTipDelay = 80;

    /// <summary>The same for WPF, where the default is a whole second. Text that only repeats itself keeps that.</summary>
    public static void UseQuickToolTips()
    {
        foreach (var type in (Type[])[typeof(UI.Controls.ButtonBorder), typeof(System.Windows.Controls.Primitives.ButtonBase)])
        {
            System.Windows.Controls.ToolTipService.InitialShowDelayProperty.OverrideMetadata(type, new System.Windows.FrameworkPropertyMetadata(ToolTipDelay));
            System.Windows.Controls.ToolTipService.BetweenShowDelayProperty.OverrideMetadata(type, new System.Windows.FrameworkPropertyMetadata(400));
        }
    }

    /// <summary>Windows 11 UI font. Bold requests use the semibold face, the heaviest Windows UI text weight.</summary>
    /// <remarks>In pixels, so it follows <see cref="Scale"/> like the boxes around it, and not the main screen's setting.</remarks>
    public static Font ChromeFont(float size = ChromeBodySize, FontStyle style = FontStyle.Regular)
    {
        bool strong = (style & FontStyle.Bold) != 0;
        return new Font(strong ? StrongFamilyName.Value : TextFamilyName.Value, Pixels(size), style & ~FontStyle.Bold, GraphicsUnit.Pixel);
    }

    /// <summary>Segoe Fluent Icons, or the Windows 10 icon font with the same glyph codes.</summary>
    public static Font IconFont(float size) => new(IconFamilyName.Value, Pixels(size), GraphicsUnit.Pixel);

    private static float Pixels(float points) => ScaleFloat(points) * 96f / 72f;

    /// <summary>
    /// The same font for what becomes part of the picture. Not sized for the screen: a step number has to look the
    /// same wherever the toolbar is.
    /// </summary>
    public static Font PointFont(float size, FontStyle style = FontStyle.Regular)
    {
        bool strong = (style & FontStyle.Bold) != 0;
        return new Font(strong ? StrongFamilyName.Value : TextFamilyName.Value, (float)(size * UiScale), style & ~FontStyle.Bold);
    }

    /// <summary>A chrome font that is kept, and made again when the scale changes. Not to be disposed.</summary>
    public static Font SharedFont(float size, FontStyle style = FontStyle.Regular, bool icons = false)
    {
        var key = (size, style, icons, Scale);
        lock (SharedFonts)
        {
            if (!SharedFonts.TryGetValue(key, out var font))
                SharedFonts[key] = font = icons ? IconFont(size) : ChromeFont(size, style);
            return font;
        }
    }

    private static readonly Dictionary<(float, FontStyle, bool, double), Font> SharedFonts = [];

    private static readonly Lazy<string> IconFamilyName = new(() => FirstInstalledFamily("Segoe Fluent Icons", "Segoe MDL2 Assets"));

    // GDI+ silently substitutes Microsoft Sans Serif for a missing family, so resolve the names up front
    // (Segoe UI Variable only exists on Windows 11).
    private static readonly Lazy<string> TextFamilyName = new(() => FirstInstalledFamily(PreferredFamilyName, FallbackFamilyName));
    private static readonly Lazy<string> StrongFamilyName = new(() => FirstInstalledFamily("Segoe UI Variable Text Semibold", "Segoe UI Semibold", FallbackFamilyName));

    private static string FirstInstalledFamily(params string[] names)
    {
        foreach (var name in names)
        {
            using var family = TryCreateFontFamily(name);
            if (family is not null)
                return name;
        }

        return names[^1];
    }

    public static bool IsDark => Theme.IsDark;
    public static string PreferredFamilyName => "Segoe UI Variable Text";
    public static string FallbackFamilyName => "Segoe UI";

    /// <summary>
    /// Language-aware WPF font stack for elements built in code. Mirrors the
    /// <c>{DynamicResource UiFontFamily}</c> used in XAML so code-built and XAML surfaces
    /// render CJK identically (see <see cref="LocalizationService.UiFontStack"/>). Cached
    /// because it is read while building long history/media lists.
    /// </summary>
    public static System.Windows.Media.FontFamily UiFontFamily
    {
        get
        {
            var stack = LocalizationService.UiFontStack();
            if (!string.Equals(_uiFontFamilyKey, stack, StringComparison.Ordinal))
            {
                _uiFontFamilyKey = stack;
                _uiFontFamily = new System.Windows.Media.FontFamily(stack);
            }

            return _uiFontFamily!;
        }
    }

    private static string? _uiFontFamilyKey;
    private static System.Windows.Media.FontFamily? _uiFontFamily;

    public static FontFamily FontFamily =>
        TryCreateFontFamily(PreferredFamilyName) ?? TryCreateFontFamily(FallbackFamilyName) ?? SystemFonts.DefaultFont.FontFamily;

    // Surface colors are single-sourced from Presentation.Theme (the WPF token set) and
    // converted to System.Drawing here. Add or tune tokens in Theme, not here.
    public static System.Drawing.Color SurfaceWindowBackground => Gdi(Theme.SurfaceWindowBackground);
    public static System.Drawing.Color SurfaceBackground => Gdi(Theme.SurfaceBackground);
    public static System.Drawing.Color SurfaceElevated => Gdi(Theme.SurfaceElevated);
    public static System.Drawing.Color SurfaceBorder => Gdi(Theme.SurfaceBorder);
    public static System.Drawing.Color SurfaceBorderStrong => Gdi(Theme.SurfaceBorderStrong);
    public static System.Drawing.Color SurfaceBorderSubtle => Gdi(Theme.SurfaceBorderSubtle);
    public static System.Drawing.Color SurfaceTextPrimary => Gdi(Theme.SurfaceTextPrimary);
    public static System.Drawing.Color SurfaceTextSecondary => Gdi(Theme.SurfaceTextSecondary);
    public static System.Drawing.Color SurfaceTextMuted => Gdi(Theme.SurfaceTextMuted);
    public static System.Drawing.Color SurfaceHover => Gdi(Theme.SurfaceHover);

    /// <summary>The "recording" red, readable on both light and dark surfaces.</summary>
    public static System.Drawing.Color RecordingRed => System.Drawing.Color.FromArgb(232, 56, 56);
    public static System.Drawing.Color SurfacePressed => Gdi(Theme.SurfacePressed);
    public static System.Drawing.Color SurfaceSelected => Gdi(Theme.SurfaceSelected);
    public static System.Drawing.Color SurfaceStroke => Gdi(Theme.SurfaceStroke);

    /// <summary>The Windows accent color, in the same shade the app's WPF controls use.</summary>
    public static System.Drawing.Color SystemAccent => Gdi(Theme.AccentFill);
    public static System.Drawing.Color TextOnAccent => Gdi(Theme.TextOnAccent);
    public static System.Drawing.Color SurfacePill => Gdi(Theme.SurfacePill);
    public static System.Drawing.Color SurfaceTooltip => Gdi(Theme.SurfaceTooltip);
    public static System.Drawing.Color SurfaceShadow => Gdi(Theme.SurfaceShadow);
    public static System.Drawing.Color SurfaceDimOverlay => Gdi(Theme.SurfaceDimOverlay);
    public static System.Drawing.Color SurfaceSelectionOverlay => Gdi(Theme.SurfaceSelectionOverlay);

    private static System.Drawing.Color Gdi(System.Windows.Media.Color c)
        => System.Drawing.Color.FromArgb(c.A, c.R, c.G, c.B);

    // ─── Monitor refresh rate ────────────────────────────────────────

    /// <summary>Milliseconds per frame for the primary monitor's refresh rate.</summary>
    public static int FrameIntervalMs { get; private set; } = 16;

    /// <summary>The detected refresh rate in Hz (e.g. 60, 144, 240).</summary>
    public static int RefreshRateHz { get; private set; } = 60;

    /// <summary>
    /// Queries the primary monitor's refresh rate via EnumDisplaySettings.
    /// Call once at app startup. Safe to call multiple times (just updates cached values).
    /// </summary>
    public static void DetectRefreshRate()
    {
        try
        {
            var dm = new DEVMODE();
            dm.dmSize = (short)Marshal.SizeOf(dm);
            if (EnumDisplaySettings(null, -1 /* ENUM_CURRENT_SETTINGS */, ref dm) && dm.dmDisplayFrequency > 0)
            {
                RefreshRateHz = dm.dmDisplayFrequency;
                FrameIntervalMs = Math.Max(1, (int)Math.Round(1000.0 / RefreshRateHz));
            }
        }
        catch
        {
            // Fall back to 60 Hz defaults
        }
    }

    [DllImport("user32.dll", CharSet = CharSet.Auto)]
    private static extern bool EnumDisplaySettings(string? deviceName, int modeNum, ref DEVMODE devMode);

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Auto)]
    private struct DEVMODE
    {
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)]
        public string dmDeviceName;
        public short dmSpecVersion, dmDriverVersion;
        public short dmSize, dmDriverExtra;
        public int dmFields;
        public int dmPositionX, dmPositionY;
        public int dmDisplayOrientation, dmDisplayFixedOutput;
        public short dmColor, dmDuplex, dmYResolution, dmTTOption, dmCollate;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)]
        public string dmFormName;
        public short dmLogPixels;
        public int dmBitsPerPel, dmPelsWidth, dmPelsHeight;
        public int dmDisplayFlags, dmDisplayFrequency;
        public int dmICMMethod, dmICMIntent, dmMediaType, dmDitherType;
        public int dmReserved1, dmReserved2, dmPanningWidth, dmPanningHeight;
    }

    private static FontFamily? TryCreateFontFamily(string name)
    {
        try { return new FontFamily(name); }
        catch { return null; }
    }
}
