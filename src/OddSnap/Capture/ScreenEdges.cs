using System.Drawing;

namespace OddSnap.Capture;

/// <summary>Areas that were dragged up to the end of a screen.</summary>
internal static class ScreenEdges
{
    /// <summary>
    /// The mouse stops on the last pixel of a screen and an area ends before the pixel under the mouse, so a whole
    /// screen could never be chosen: one row and one column were always missing.
    /// </summary>
    public static Rectangle Reach(Rectangle area, IEnumerable<Rectangle> screens)
    {
        if (area.Width < 1 || area.Height < 1)
            return area;

        foreach (var screen in screens)
        {
            if (!screen.IntersectsWith(area))
                continue;
            if (area.Right == screen.Right - 1)
                area.Width++;
            if (area.Bottom == screen.Bottom - 1)
                area.Height++;
        }

        return area;
    }
}
