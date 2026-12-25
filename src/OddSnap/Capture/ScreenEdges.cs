using System.Drawing;

namespace OddSnap.Capture;

/// <summary>Areas that were dragged up to the end of a screen.</summary>
internal static class ScreenEdges
{
    /// <summary>
    /// The mouse stops on the last pixel of a screen and an area ends before the pixel under the mouse, so a whole
    /// screen could never be chosen: one row and one column were always missing.
    /// </summary>
    /// <param name="end">Where the mouse is. Only the screen it is on counts, and only the sides it was dragged to.</param>
    public static Rectangle Reach(Rectangle area, Point end, IEnumerable<Rectangle> screens)
    {
        if (area.Width < 1 || area.Height < 1)
            return area;

        foreach (var screen in screens)
        {
            if (!screen.Contains(end))
                continue;
            if (end.X == screen.Right - 1 && area.Right == end.X)
                area.Width++;
            if (end.Y == screen.Bottom - 1 && area.Bottom == end.Y)
                area.Height++;
            break;
        }

        return area;
    }
}
