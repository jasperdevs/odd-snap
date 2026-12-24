namespace OddSnap.Native;

/// <summary>Frames, shadows and round corners belong to the window manager here, like they do on Windows 11.</summary>
internal static class Dwm
{
    public const int DWMWCP_DONOTROUND = 1, DWMWCP_ROUND = 2, DWMWCP_ROUNDSMALL = 3;

    public static bool IsWindows11 => true;

    /// <summary>A window here is only shown once its picture is there, so there is nothing to hide.</summary>
    public static bool TrySetCloak(IntPtr window, bool cloaked) => false;

    public static void TrySetWindowCornerPreference(IntPtr window, int preference) { }
    public static void TryRemoveOutline(IntPtr window) { }
    public static void TrySetImmersiveDarkMode(IntPtr window, bool enabled) { }

    public static void TryBlendTitleBar(IntPtr window, System.Windows.Media.Color? background)
    {
        if (background is { } color)
            System.Windows.Forms.Form.FromHandle(window)?.ColorTitleBar(System.Drawing.Color.FromArgb(color.R, color.G, color.B));
    }

    public static void DisableBackdrop(IntPtr window) { }
    public static void TryAddShadow(IntPtr window) => Toolkit.Desktop.Current.AddShadow(window);
}
