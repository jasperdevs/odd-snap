using System.Drawing;
using System.Drawing.Drawing2D;

namespace OddSnap.Capture;

/// <summary>
/// Skia smooths the edges of a whole line in another way once it is long enough, so a stroke that was only
/// partly drawn again would show where. Here it is always drawn as a whole.
/// </summary>
public static partial class SketchRenderer
{
    internal static RectangleF AddFreehandPoint(List<Point> stroke, Point point, bool preservePoints)
    {
        stroke.Add(point);
        return RectangleF.FromLTRB(stroke.Min(p => p.X), stroke.Min(p => p.Y), stroke.Max(p => p.X), stroke.Max(p => p.Y));
    }

    private static GraphicsPath VisiblePart(Graphics g, GraphicsPath path, int step, float size) => path;
}
