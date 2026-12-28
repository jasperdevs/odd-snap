using System.Drawing;
using System.Drawing.Drawing2D;

namespace OddSnap.Capture;

/// <summary>Adding to a long pen stroke costs as much as to a short one.</summary>
public static partial class SketchRenderer
{
    // Kept before and after what can be seen: without the piece before it, a long line starts a tiny bit elsewhere.
    private const int PiecesAround = 2;

    /// <summary>Adds a point, and returns the middle of the line where it looks different now.</summary>
    internal static RectangleF AddFreehandPoint(List<Point> stroke, Point point, bool preservePoints)
    {
        var before = FreehandShape(stroke, preservePoints);
        stroke.Add(point);
        var after = FreehandShape(stroke, preservePoints);

        // Smoothing looks at the whole stroke, so now and then a new point also moves a part from long before it.
        // A curve starts at most 3 points before the first one that is different.
        int from = Math.Max(0, before.AsSpan().CommonPrefixLength(after) - 3);
        return BoundsOf([.. before.AsSpan(Math.Min(from, before.Length)), .. after.AsSpan(Math.Min(from, after.Length))]);
    }

    private static PointF[] FreehandShape(List<Point> points, bool preservePoints)
    {
        if (points.Count < 2) return [];
        using var path = FreehandPath(points, preservePoints, out _);
        return path.PointCount == 0 ? [] : path.PathPoints;
    }

    /// <summary>
    /// Leaves out what the clip hides anyway. What is left stays one path: drawn one by one, see-through pieces
    /// would be darker where they meet.
    /// </summary>
    private static GraphicsPath VisiblePart(Graphics g, GraphicsPath path, int step, float size)
    {
        using var position = g.Transform;
        if (path.PointCount == 0 || position.Elements is not [1, 0, 0, 1, _, _])
            return path;

        // The new ends have to stay out of sight as well, with their round caps and shadow.
        var clip = RectangleF.Inflate(g.ClipBounds, size + 12, size + 12);
        var points = path.PathPoints;
        int pieces = (points.Length - 1) / step, from = 0, to = -1;
        var part = new GraphicsPath();
        for (int i = 0; i < pieces; i++)
        {
            var piece = BoundsOf(points.AsSpan(i * step, step + 1));
            if (piece.Left > clip.Right || piece.Right < clip.Left || piece.Top > clip.Bottom || piece.Bottom < clip.Top)
                continue;

            if (i - PiecesAround > to)
            {
                AddPieces(from, to);
                from = Math.Max(0, i - PiecesAround);
            }
            to = Math.Min(pieces, i + 1 + PiecesAround);
        }

        if (from == 0 && to == pieces)
        {
            part.Dispose();
            return path;
        }
        AddPieces(from, to);
        return part;

        void AddPieces(int first, int end)
        {
            if (end <= first)
                return;
            part.StartFigure();
            if (step == 3)
                part.AddBeziers(points[(first * step)..(end * step + 1)]);
            else
                part.AddLines(points[first..(end + 1)]);
        }
    }

    private static RectangleF BoundsOf(ReadOnlySpan<PointF> points)
    {
        if (points.IsEmpty) return RectangleF.Empty;
        float left = points[0].X, top = points[0].Y, right = left, bottom = top;
        foreach (var point in points)
        {
            left = Math.Min(left, point.X);
            top = Math.Min(top, point.Y);
            right = Math.Max(right, point.X);
            bottom = Math.Max(bottom, point.Y);
        }
        return RectangleF.FromLTRB(left, top, right, bottom);
    }
}
