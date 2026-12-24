using System.Drawing;
using OddSnap.Services;

namespace OddSnap.Capture;

/// <summary>
/// The parts of a window around a point: its panes, lists, buttons and pictures, as the program describes them
/// to screen readers. Lets a capture snap to one of them instead of the whole window.
/// </summary>
internal static partial class WindowParts
{
    /// <summary>Smaller than this is a letter or an icon, not something to capture.</summary>
    private const int SmallestPart = 16;

    /// <summary>A part this close to the one around it looks the same when outlined.</summary>
    private const int SameWithin = 4;

    /// <summary>
    /// Leaves out parts that are too small, or that are nearly the same as the one around them, and cuts every
    /// part to what is inside the window.
    /// </summary>
    internal static List<Rectangle> Simplify(IEnumerable<Rectangle> nested, Rectangle windowBounds)
    {
        var parts = new List<Rectangle>();
        var around = windowBounds;
        foreach (var bounds in nested)
        {
            var part = Rectangle.Intersect(bounds, around);
            if (part.Width < SmallestPart || part.Height < SmallestPart)
                continue;
            if (part.Left - around.Left < SameWithin && part.Top - around.Top < SameWithin &&
                around.Right - part.Right < SameWithin && around.Bottom - part.Bottom < SameWithin)
                continue;

            parts.Add(part);
            around = part;
        }

        return parts;
    }

    /// <summary>
    /// What to outline: the part <paramref name="stepsIn"/> steps inside the window, or the innermost there is.
    /// The window itself when the pointer is not over a known part.
    /// </summary>
    internal static Rectangle PartAt(IReadOnlyList<Rectangle> parts, int stepsIn, Point point, Rectangle window)
    {
        for (int index = Math.Min(stepsIn, parts.Count) - 1; index >= 0; index--)
        {
            if (parts[index].Contains(point))
                return parts[index];
        }

        return window;
    }
}
