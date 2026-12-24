using System.Drawing;
using System.Drawing.Text;
using System.Runtime.InteropServices;
using OddSnap.Services;

namespace OddSnap.Helpers;

public static partial class UiChrome
{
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

    /// <summary>The same for WPF, where the default is a whole second. Text that only repeats itself keeps that.</summary>
    public static void UseQuickToolTips()
    {
        foreach (var type in (Type[])[typeof(UI.Controls.ButtonBorder), typeof(System.Windows.Controls.Primitives.ButtonBase)])
        {
            System.Windows.Controls.ToolTipService.InitialShowDelayProperty.OverrideMetadata(type, new System.Windows.FrameworkPropertyMetadata(ToolTipDelay));
            System.Windows.Controls.ToolTipService.BetweenShowDelayProperty.OverrideMetadata(type, new System.Windows.FrameworkPropertyMetadata(400));
        }
    }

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
}
