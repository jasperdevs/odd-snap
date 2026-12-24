using System.Diagnostics;
using System.Drawing;
using System.Windows.Automation;
using OddSnap.Services;

namespace OddSnap.Capture;

internal static partial class WindowParts
{
    /// <summary>Some programs describe themselves slowly. What was found by then has to do.</summary>
    private static readonly TimeSpan LongestRead = TimeSpan.FromMilliseconds(600);

    /// <summary>
    /// The parts that contain <paramref name="point"/>, each inside the one before, the largest first. Without
    /// the window itself. All in screen pixels. Empty when the program tells nothing.
    /// </summary>
    public static List<Rectangle> Around(IntPtr window, Point point, Rectangle windowBounds)
    {
        var nested = new List<Rectangle>();
        try
        {
            var started = Stopwatch.GetTimestamp();
            var cache = new CacheRequest { TreeFilter = Automation.ControlViewCondition };
            cache.Add(AutomationElement.BoundingRectangleProperty);

            nested = Inside(AutomationElement.FromHandle(window), point, cache, started, depth: 0);
        }
        catch (Exception ex) when (ex is ElementNotAvailableException or InvalidOperationException or System.Runtime.InteropServices.COMException or TimeoutException or ArgumentException or UnauthorizedAccessException)
        {
            // The window closed, belongs to an elevated program, or does not describe itself.
            AppDiagnostics.LogWarning("capture.window-parts", ex.Message);
        }

        return Simplify(nested, windowBounds);
    }

    /// <summary>What is around the point inside <paramref name="element"/>, the largest first.</summary>
    private static List<Rectangle> Inside(AutomationElement element, Point point, CacheRequest cache, long started, int depth)
    {
        if (depth >= 40 || Stopwatch.GetElapsedTime(started) >= LongestRead)
            return [];

        AutomationElementCollection children;
        using (cache.Activate())
            children = element.FindAll(TreeScope.Children, Condition.TrueCondition);

        var around = new List<(AutomationElement Part, Rectangle Bounds)>();
        foreach (AutomationElement child in children)
        {
            var bounds = child.Cached.BoundingRectangle;
            if (bounds.IsEmpty || double.IsInfinity(bounds.Width) || double.IsInfinity(bounds.Height))
                continue;
            var area = Rectangle.Round(new RectangleF((float)bounds.X, (float)bounds.Y, (float)bounds.Width, (float)bounds.Height));
            if (area.Contains(point))
                around.Add((child, area));
        }

        if (around.Count == 0)
            return [];

        // Parts can lie on top of each other. The smallest is the one that was meant. Several of the same size,
        // like the page and the frame of a browser, are all looked into: only one of them has what is in it.
        around.Sort((a, b) => ((long)a.Bounds.Width * a.Bounds.Height).CompareTo((long)b.Bounds.Width * b.Bounds.Height));
        var best = new List<Rectangle>();
        foreach (var (part, bounds) in around.Where(other => other.Bounds == around[0].Bounds).Take(4))
        {
            List<Rectangle> found = [bounds, .. Inside(part, point, cache, started, depth + 1)];
            if (found.Count > best.Count)
                best = found;
        }

        return best;
    }
}
