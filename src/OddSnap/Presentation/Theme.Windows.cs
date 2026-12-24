using System.Diagnostics;
using System.Windows.Media;
using Color = System.Windows.Media.Color;

namespace OddSnap.Presentation;

public static partial class Theme
{
    internal static Func<ContrastPalette?> ReadContrast { get; set; } = ContrastPalette.ReadFromWindows;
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
