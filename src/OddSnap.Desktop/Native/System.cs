using System.IO;
using OddSnap.Services;
using OddSnap.Toolkit;

namespace OddSnap.Native;

/// <summary>Everything counts in real pixels here, so there is nothing to switch.</summary>
internal readonly struct PerMonitorDpiScope : IDisposable
{
    public void Dispose() { }
}

internal static class Kernel32
{
    public static IDisposable KeepAwake() => Desktop.Current.KeepAwake("Recording the screen");
}

internal static class Winmm
{
    // Threads wake up on time by themselves.
    public static uint timeBeginPeriod(uint milliseconds) => 0;
    public static uint timeEndPeriod(uint milliseconds) => 0;
}

internal static class MonitorAreas
{
    public static List<(Rectangle Bounds, Rectangle WorkingArea)> All() => Desktop.Current.Monitors.Select(monitor => (monitor.Bounds, monitor.WorkingArea)).ToList();
}

internal static class ProcessMemory
{
    public static long InUse => Desktop.Current.MemoryInUse;

    /// <summary>Gives back what is not needed right now.</summary>
    public static void TrimCurrentProcessWorkingSet()
    {
        SkiaSharp.SKGraphics.PurgeAllCaches();
        Desktop.Current.GiveBackMemory();
    }
}

internal static class RecycleBin
{
    public static void Send(string path)
    {
        Desktop.Current.MoveToTrash(Path.GetFullPath(path));
        if (File.Exists(path))
            throw new IOException(LocalizationService.Format("{0} was not deleted.", Path.GetFileName(path)));
    }
}

internal static class DesktopWallpaper
{
    public static string? GetPath() => Desktop.Current.WallpaperPath;
    public static bool CanRead => Desktop.Current.CanReadWallpaper;
}
