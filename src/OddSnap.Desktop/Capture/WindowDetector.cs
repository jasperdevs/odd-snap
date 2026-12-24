using OddSnap.Models;
using OddSnap.Toolkit;

namespace OddSnap.Capture;

/// <summary>Finds the window under the pointer. All in real screen pixels.</summary>
public static class WindowDetector
{
    private static readonly HashSet<IntPtr> Ignored = [];
    private static readonly object Gate = new();
    private static (Rectangle VirtualBounds, Rectangle[] Windows)? _snapshot;

    internal static Rectangle ClickedWindow(Rectangle outlinedAtPress, Point release)
        => outlinedAtPress.Contains(release) ? outlinedAtPress : Rectangle.Empty;

    /// <summary>Everything that can be captured, topmost first.</summary>
    private static IEnumerable<DesktopWindow> Windows()
    {
        foreach (var window in Desktop.Current.GetWindows())
        {
            lock (Gate)
                if (Ignored.Contains(window.Handle))
                    continue;
            if (window.Bounds is { Width: > 2, Height: > 2 })
                yield return window;
        }
    }

    private static Rectangle ToOverlay(Rectangle bounds, Rectangle virtualBounds) => bounds with { X = bounds.X - virtualBounds.X, Y = bounds.Y - virtualBounds.Y };

    internal static IntPtr FindWindow(Rectangle overlayBounds, Rectangle virtualBounds)
        => Windows().FirstOrDefault(window => ToOverlay(window.Bounds, virtualBounds) == overlayBounds)?.Handle ?? 0;

    public static bool TryGetCapturableWindowBounds(IntPtr hwnd, Rectangle virtualBounds, out Rectangle rect, out string failureMessage)
    {
        rect = Rectangle.Empty;
        failureMessage = "";
        if (hwnd == 0 || Desktop.Current.GetWindows().FirstOrDefault(window => window.Handle == hwnd) is not { } found)
        {
            failureMessage = "Couldn't find the active window. Focus a visible app window and try again.";
            return false;
        }

        lock (Gate)
            if (Ignored.Contains(hwnd))
            {
                failureMessage = "OddSnap cannot capture its own capture controls. Focus another visible window and try again.";
                return false;
            }

        rect = ToOverlay(found.Bounds, virtualBounds);
        if (rect is { Width: > 1, Height: > 1 })
            return true;
        failureMessage = "The active window is not a regular capturable window. Focus a visible app window or use region capture.";
        return false;
    }

    public static Rectangle GetDetectionRectAtPoint(Point screenPoint, Rectangle virtualBounds, WindowDetectionMode mode)
    {
        if (mode == WindowDetectionMode.Off)
            return Rectangle.Empty;
        return Windows().Select(window => ToOverlay(window.Bounds, virtualBounds)).FirstOrDefault(bounds => bounds.Contains(screenPoint));
    }

    public static Rectangle GetFastDetectionRectAtPoint(Point screenPoint, Rectangle virtualBounds, WindowDetectionMode mode)
        => GetDetectionRectAtPoint(screenPoint, virtualBounds, mode);

    public static bool TryGetSnapshotDetectionRectAtPoint(Point overlayPoint, Rectangle virtualBounds, WindowDetectionMode mode, out Rectangle rect)
    {
        rect = Rectangle.Empty;
        if (mode == WindowDetectionMode.Off)
            return true;
        lock (Gate)
        {
            if (_snapshot is not { } snapshot || snapshot.VirtualBounds != virtualBounds)
                return false;
            rect = snapshot.Windows.FirstOrDefault(window => window.Contains(overlayPoint));
            return true;
        }
    }

    public static void SnapshotWindows(Rectangle virtualBounds)
    {
        var windows = Windows().Select(window => ToOverlay(window.Bounds, virtualBounds)).ToArray();
        lock (Gate)
            _snapshot = (virtualBounds, windows);
    }

    public static void ClearSnapshot()
    {
        lock (Gate)
            _snapshot = null;
    }

    public static void RegisterIgnoredWindow(IntPtr window)
    {
        lock (Gate)
            Ignored.Add(window);
    }

    public static void UnregisterIgnoredWindow(IntPtr window)
    {
        lock (Gate)
            Ignored.Remove(window);
    }
}
