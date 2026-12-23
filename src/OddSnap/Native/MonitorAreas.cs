using System.Drawing;
using System.Runtime.InteropServices;

namespace OddSnap.Native;

/// <summary>
/// Where the monitors are. Not from <see cref="System.Windows.Forms.Screen.AllScreens"/>: that is one list for the
/// whole program, while threads with and without <see cref="PerMonitorDpiScope"/> count screen pixels differently when
/// per-monitor scaling is turned off for OddSnap in its compatibility settings.
/// </summary>
internal static class MonitorAreas
{
    /// <summary>Every monitor, in the coordinates of the calling thread.</summary>
    public static List<(Rectangle Bounds, Rectangle WorkingArea)> All()
    {
        var areas = new List<(Rectangle, Rectangle)>();
        EnumDisplayMonitors(IntPtr.Zero, IntPtr.Zero, (IntPtr monitor, IntPtr _, IntPtr _, IntPtr _) =>
        {
            if (Read(monitor) is { } info)
                areas.Add((info.Bounds.ToRectangle(), info.WorkingArea.ToRectangle()));
            return true;
        }, IntPtr.Zero);
        return areas;
    }

    /// <summary>One monitor in real pixels, whatever the calling thread uses. Null when it is gone.</summary>
    public static Rectangle? PixelBoundsOf(IntPtr monitor)
    {
        using var pixels = new PerMonitorDpiScope();
        return Read(monitor)?.Bounds.ToRectangle();
    }

    private static MonitorInfo? Read(IntPtr monitor)
    {
        var info = new MonitorInfo { Size = Marshal.SizeOf<MonitorInfo>() };
        return GetMonitorInfoW(monitor, ref info) ? info : null;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct MonitorInfo
    {
        public int Size;
        public User32.RECT Bounds;
        public User32.RECT WorkingArea;
        public uint Flags;
    }

    private delegate bool MonitorCallback(IntPtr monitor, IntPtr dc, IntPtr bounds, IntPtr data);

    [DllImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool EnumDisplayMonitors(IntPtr dc, IntPtr clip, MonitorCallback callback, IntPtr data);

    [DllImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool GetMonitorInfoW(IntPtr monitor, ref MonitorInfo info);
}
