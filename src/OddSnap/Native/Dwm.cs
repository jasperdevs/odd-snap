using System.Runtime.InteropServices;

namespace OddSnap.Native;

internal static partial class Dwm
{
    public const int DWMWA_EXTENDED_FRAME_BOUNDS = 9;
    private const int DWMWA_CLOAK = 13;
    public const int DWMWA_CLOAKED = 14;
    public const int DWMWA_USE_IMMERSIVE_DARK_MODE = 20;
    public const int DWMWA_WINDOW_CORNER_PREFERENCE = 33;
    private const int DWMWA_BORDER_COLOR = 34;
    public const int DWMWA_CAPTION_COLOR = 35;
    public const int DWMWA_SYSTEMBACKDROP_TYPE = 38;
    private const int DWMWA_COLOR_NONE = unchecked((int)0xFFFFFFFE);
    private const int DWMWA_COLOR_DEFAULT = unchecked((int)0xFFFFFFFF);

    public const int DWMWCP_DEFAULT = 0;
    public const int DWMWCP_DONOTROUND = 1;
    public const int DWMWCP_ROUND = 2;
    public const int DWMWCP_ROUNDSMALL = 3;

    public const int DWMSBT_NONE = 1;        // No system backdrop
    public const int DWMSBT_MAINWINDOW = 2;  // Mica
    public const int DWMSBT_TRANSIENTWINDOW = 3;  // Acrylic
    public const int DWMSBT_TABBEDWINDOW = 4;  // Tabbed

    /// <summary>
    /// Windows 11 rounds windows and colors their title bar for us; on Windows 10 OddSnap draws both itself.
    /// Can be set, to see on Windows 11 how that looks.
    /// </summary>
    public static bool IsWindows11 { get; set; } = OperatingSystem.IsWindowsVersionAtLeast(10, 0, 22000);

    /// <summary>Disable system backdrop (Mica/Acrylic) on a window.</summary>
    public static void DisableBackdrop(IntPtr hwnd)
    {
        if (!IsWindows11)
            return;

        int val = DWMSBT_NONE;
        DwmSetWindowAttribute(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, ref val, sizeof(int));
    }

    public static void TrySetWindowCornerPreference(IntPtr hwnd, int preference)
    {
        if (!IsWindows11)
            return;

        DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, ref preference, sizeof(int));
    }

    /// <summary>Takes away the thin line Windows draws around a menu or tooltip. Contrast themes keep it.</summary>
    public static void TryRemoveOutline(IntPtr hwnd)
    {
        if (!IsWindows11)
            return;

        int color = Theme.Contrast is null ? DWMWA_COLOR_NONE : DWMWA_COLOR_DEFAULT;
        DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, ref color, sizeof(int));
    }

    /// <summary>Hides a window without closing or minimizing it; it keeps drawing meanwhile.</summary>
    public static bool TrySetCloak(IntPtr hwnd, bool cloaked)
    {
        int value = cloaked ? 1 : 0;
        return DwmSetWindowAttribute(hwnd, DWMWA_CLOAK, ref value, sizeof(int)) == 0;
    }

    /// <summary>Waits until Windows has put together the next picture of the screen, with everything drawn so far.</summary>
    [LibraryImport("dwmapi.dll", EntryPoint = "DwmFlush")]
    public static partial int WaitForNextFrame();

    public static void TrySetImmersiveDarkMode(IntPtr hwnd, bool enabled)
    {
        if (!SupportsImmersiveDarkMode())
            return;

        int value = enabled ? 1 : 0;
        DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, ref value, sizeof(int));
    }

    /// <summary>
    /// Makes the title bar part of the window, like in Windows Settings: same color, and without the icon. The system buttons and the snap menu stay. Null restores the normal title bar.
    /// </summary>
    public static void TryBlendTitleBar(IntPtr hwnd, System.Windows.Media.Color? background)
    {
        if (!IsWindows11)
            return;

        int color = background is { } c ? c.R | c.G << 8 | c.B << 16 : DWMWA_COLOR_DEFAULT;
        DwmSetWindowAttribute(hwnd, DWMWA_CAPTION_COLOR, ref color, sizeof(int));

        const uint icon = 0x2; // WTNCA_NODRAWICON
        var options = new WindowThemeOptions { Flags = background is null ? 0 : icon, Mask = icon };
        SetWindowThemeAttribute(hwnd, 1, ref options, Marshal.SizeOf<WindowThemeOptions>()); // WTA_NONCLIENT
    }

    /// <summary>Gives a window without a system title bar its shadow back.</summary>
    public static void TryAddShadow(IntPtr hwnd)
    {
        var margins = new Margins { Top = 1 };
        DwmExtendFrameIntoClientArea(hwnd, ref margins);
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct Margins
    {
        public int Left, Right, Top, Bottom;
    }

    [LibraryImport("dwmapi.dll")]
    private static partial int DwmExtendFrameIntoClientArea(IntPtr hwnd, ref Margins margins);

    [StructLayout(LayoutKind.Sequential)]
    private struct WindowThemeOptions
    {
        public uint Flags;
        public uint Mask;
    }

    [LibraryImport("uxtheme.dll")]
    private static partial int SetWindowThemeAttribute(IntPtr hwnd, int attribute, ref WindowThemeOptions options, int size);

    [LibraryImport("dwmapi.dll")]
    public static partial int DwmSetWindowAttribute(
        IntPtr hwnd, int dwAttribute, ref int pvAttribute, int cbAttribute);

    [LibraryImport("dwmapi.dll")]
    public static partial int DwmGetWindowAttribute(
        IntPtr hwnd, int dwAttribute, out User32.RECT pvAttribute, int cbAttribute);

    [LibraryImport("dwmapi.dll")]
    public static partial int DwmGetWindowAttribute(
        IntPtr hwnd, int dwAttribute, out int pvAttribute, int cbAttribute);

    /// <summary>Get the visual (DWM extended) frame bounds, falling back to GetWindowRect.</summary>
    public static System.Drawing.Rectangle GetExtendedFrameBounds(IntPtr hwnd)
    {
        int hr = DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS,
            out User32.RECT rect, System.Runtime.InteropServices.Marshal.SizeOf<User32.RECT>());
        if (hr == 0)
            return rect.ToRectangle();

        if (User32.GetWindowRect(hwnd, out var wr))
            return wr.ToRectangle();

        return System.Drawing.Rectangle.Empty;
    }

    /// <summary>Check if a window is cloaked (hidden UWP/virtual-desktop window).</summary>
    public static bool IsWindowCloaked(IntPtr hwnd)
    {
        int hr = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED,
            out int cloaked, sizeof(int));
        return hr == 0 && cloaked != 0;
    }

    private static bool SupportsImmersiveDarkMode() => OperatingSystem.IsWindowsVersionAtLeast(10, 0, 17763);
}
