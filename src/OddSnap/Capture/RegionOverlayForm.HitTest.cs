using System.Drawing;
using OddSnap.Models;

namespace OddSnap.Capture;

/// <summary>Where drawings are, and which one is under the pointer.</summary>
public sealed partial class RegionOverlayForm
{
    private const int GrabReach = 8;

    /// <summary>What a drawing covers.</summary>
    private Rectangle GetAnnotationBounds(Annotation drawing) => drawing switch
    {
        ArrowAnnotation a => RectFromPoints(a.From, a.To, 8 + (int)(6 * a.Thickness)),
        CurvedArrowAnnotation a => BoundsOfPoints(a.Points, 8 + (int)(6 * a.Thickness)),
        LineAnnotation a => RectFromPoints(a.From, a.To, 6 + (int)(3 * a.Thickness)),
        RulerAnnotation a => GetRulerPaintBounds(a.From, a.To),
        DrawStroke a => BoundsOfPoints(a.Points, 4),
        BlurRect a => a.Rect,
        BlackoutRect a => a.Rect,
        SpotlightAnnotation a => a.Rect,
        ImageAnnotation a => a.Rect,
        HighlightAnnotation a => a.Rect,
        RectShapeAnnotation a => a.Rect,
        CircleShapeAnnotation a => a.Rect,
        EraserFill a => a.Rect,
        StepNumberAnnotation a => BoundsOfStep(a),
        EmojiAnnotation a => new Rectangle(a.Pos.X, a.Pos.Y, (int)a.Size, (int)a.Size),
        MagnifierAnnotation a => GetMagnifierGlass(a),
        TextAnnotation a => Rectangle.Round(MeasureTextRect(a.Pos, a.Text, a.FontSize, a.FontFamily, a.Bold, a.Italic, a.Background)),
        _ => Rectangle.Empty,
    };

    private static Rectangle BoundsOfStep(StepNumberAnnotation step)
    {
        var size = MeasureStepNumber(step);
        return Rectangle.Round(new RectangleF(step.Pos.X - size.Width / 2, step.Pos.Y - size.Height / 2, size.Width, size.Height));
    }

    private static Rectangle RectFromPoints(Point a, Point b, int pad) =>
        Rectangle.FromLTRB(Math.Min(a.X, b.X) - pad, Math.Min(a.Y, b.Y) - pad, Math.Max(a.X, b.X) + pad, Math.Max(a.Y, b.Y) + pad);

    private static Rectangle BoundsOfPoints(List<Point> points, int pad)
    {
        if (points.Count == 0)
            return Rectangle.Empty;

        int left = int.MaxValue, top = int.MaxValue, right = int.MinValue, bottom = int.MinValue;
        foreach (var p in points)
        {
            left = Math.Min(left, p.X);
            top = Math.Min(top, p.Y);
            right = Math.Max(right, p.X);
            bottom = Math.Max(bottom, p.Y);
        }

        return Rectangle.FromLTRB(left - pad, top - pad, right + pad, bottom + pad);
    }

    /// <summary>The topmost drawing under the pointer, or -1.</summary>
    private int HitTestAnnotation(Point p)
    {
        for (int i = _drawings.Count - 1; i >= 0; i--)
        {
            if (IsOnDrawing(_drawings[i], p))
                return i;
        }

        // Inside an empty shape also counts, but only when nothing else is there. The smallest is what people mean.
        int best = -1;
        long smallest = long.MaxValue;
        for (int i = _drawings.Count - 1; i >= 0; i--)
        {
            if (_drawings[i] is not (RectShapeAnnotation or CircleShapeAnnotation))
                continue;
            var bounds = GetAnnotationBounds(_drawings[i]);
            long size = (long)bounds.Width * bounds.Height;
            if (size < smallest && bounds.Contains(p))
                (best, smallest) = (i, size);
        }

        return best;
    }

    private bool IsOnDrawing(Annotation drawing, Point p)
    {
        switch (drawing)
        {
            case ArrowAnnotation a: return IsNear(p, a.From, a.To, GrabReach + 3 * a.Thickness);
            case LineAnnotation a: return IsNear(p, a.From, a.To, GrabReach + 2 * a.Thickness);
            case RulerAnnotation a: return IsNear(p, a.From, a.To, GrabReach + 4);
            case CurvedArrowAnnotation a: return IsNear(p, a.Points, GrabReach + 3 * a.Thickness);
            case DrawStroke a: return IsNear(p, a.Points, GrabReach + 3 * a.Thickness);
            case RectShapeAnnotation { Filled: false } a:
                var inner = Rectangle.Inflate(a.Rect, -GrabReach, -GrabReach);
                return Rectangle.Inflate(a.Rect, GrabReach, GrabReach).Contains(p) && (inner.Width <= 0 || inner.Height <= 0 || !inner.Contains(p));
            case CircleShapeAnnotation a:
                double rx = Math.Max(1, a.Rect.Width / 2d), ry = Math.Max(1, a.Rect.Height / 2d);
                double x = (p.X - a.Rect.X - rx) / rx, y = (p.Y - a.Rect.Y - ry) / ry, away = Math.Sqrt(x * x + y * y), reach = GrabReach / Math.Min(rx, ry);
                return away <= 1 + reach && (a.Filled || away >= 1 - reach);
            default:
                return GetAnnotationBounds(drawing).Contains(p);
        }
    }

    private static bool IsNear(Point p, List<Point> line, double reach)
    {
        for (int i = 1; i < line.Count; i++)
        {
            if (IsNear(p, line[i - 1], line[i], reach))
                return true;
        }

        return false;
    }

    private static bool IsNear(Point p, Point from, Point to, double reach)
    {
        double dx = to.X - from.X, dy = to.Y - from.Y, length = dx * dx + dy * dy;
        double along = length < 1 ? 0 : Math.Clamp(((p.X - from.X) * dx + (p.Y - from.Y) * dy) / length, 0, 1);
        double x = p.X - from.X - along * dx, y = p.Y - from.Y - along * dy;
        return x * x + y * y <= reach * reach;
    }
}
