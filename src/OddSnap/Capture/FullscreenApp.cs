using System.Drawing;
using System.Runtime.InteropServices;
using OddSnap.Native;

namespace OddSnap.Capture;

/// <summary>Finds a game or video that fills a monitor, because the normal way to read the screen can miss it.</summary>
internal static class FullscreenApp
{
    private const int RunningDirect3DFullScreen = 3;

    /// <summary>The monitor that the app in use fills completely, or null.</summary>
    public static DesktopMonitor? FindMonitor(Rectangle region)
    {
        var window = User32.GetForegroundWindow();
        if (window == IntPtr.Zero || !User32.GetWindowRect(window, out var rect))
            return null;

        return DesktopMonitors.Intersecting(region).Find(monitor => Fills(rect.ToRectangle(), monitor.Bounds));
    }

    internal static bool Fills(Rectangle window, Rectangle monitor) => window.Contains(monitor);

    /// <summary>Whether a game has the screen to itself. What Windows then hands out can be the desktop below it.</summary>
    public static bool OwnsTheScreen() =>
        SHQueryUserNotificationState(out int state) == 0 && state == RunningDirect3DFullScreen;

    [DllImport("shell32.dll", ExactSpelling = true)]
    private static extern int SHQueryUserNotificationState(out int state);
}
