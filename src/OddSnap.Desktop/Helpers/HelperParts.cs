using System.IO;
using OddSnap.Toolkit;

namespace OddSnap.Helpers;

public static partial class UiChrome
{
    private static double DpiScaleAt(Point screenPoint)
        => (Desktop.Current.Monitors.FirstOrDefault(monitor => monitor.Bounds.Contains(screenPoint)) ?? Desktop.Current.Monitors[0]).Scale;

    public static void DetectRefreshRate()
    {
        RefreshRateHz = Math.Max(30, Desktop.Current.Monitors.OrderByDescending(monitor => monitor.IsPrimary).First().RefreshRate);
        FrameIntervalMs = Math.Max(1, (int)Math.Round(1000.0 / RefreshRateHz));
    }
}

/// <summary>The folder of a file, with the file selected.</summary>
internal static class FileLocation
{
    public static void Show(string path) => Desktop.Current.ShowInFolder(path);
}

/// <summary>The pictures that come with OddSnap.</summary>
internal static class Assets
{
    public static Stream Open(string name) => typeof(Assets).Assembly.GetManifestResourceStream("Assets/" + name) ?? throw new FileNotFoundException(name);
}
