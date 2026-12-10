using System.Drawing;

namespace OddSnap.Models;

/// <summary>Takes drawings along when the picture below them is cropped, cut, turned or resized.</summary>
internal static class DrawingTransform
{
    /// <param name="map">Where a point of the old picture ends up.</param>
    /// <param name="scale">How much larger things get. Line thickness and text follow.</param>
    /// <param name="bounds">What a drawing covers; needed for those that are placed by a single point.</param>
    /// <returns>Null when nothing of the drawing is left.</returns>
    public static Annotation? Apply(Annotation drawing, Func<PointF, PointF> map, float scale, Func<Annotation, Rectangle> bounds)
    {
        Point At(Point p) => Point.Round(map(p));
        List<Point> All(List<Point> points) => points.Select(At).ToList();

        Rectangle Area(Rectangle rect)
        {
            var (a, b) = (map(rect.Location), map(new PointF(rect.Right, rect.Bottom)));
            return Rectangle.FromLTRB((int)Math.Round(Math.Min(a.X, b.X)), (int)Math.Round(Math.Min(a.Y, b.Y)), (int)Math.Round(Math.Max(a.X, b.X)), (int)Math.Round(Math.Max(a.Y, b.Y)));
        }

        // What hides something may only get larger by rounding, never smaller.
        Rectangle Cover(Rectangle rect)
        {
            var (a, b) = (map(rect.Location), map(new PointF(rect.Right, rect.Bottom)));
            return Rectangle.FromLTRB((int)Math.Floor(Math.Min(a.X, b.X) + 0.001), (int)Math.Floor(Math.Min(a.Y, b.Y) + 0.001), (int)Math.Ceiling(Math.Max(a.X, b.X) - 0.001), (int)Math.Ceiling(Math.Max(a.Y, b.Y) - 0.001));
        }

        // Stays upright, and its middle stays on the same spot.
        Point Upright(Point position)
        {
            var area = bounds(drawing);
            var middle = new PointF(area.X + area.Width / 2f, area.Y + area.Height / 2f);
            var to = map(middle);
            return Point.Round(new PointF(to.X - (middle.X - position.X) * scale, to.Y - (middle.Y - position.Y) * scale));
        }

        Annotation moved = drawing switch
        {
            ArrowAnnotation a => a with { From = At(a.From), To = At(a.To) },
            LineAnnotation a => a with { From = At(a.From), To = At(a.To) },
            RulerAnnotation a => a with { From = At(a.From), To = At(a.To) },
            CurvedArrowAnnotation a => a with { Points = All(a.Points) },
            DrawStroke a => a with { Points = All(a.Points) },
            BlurRect a => a with { Rect = Cover(a.Rect) },
            BlackoutRect a => a with { Rect = Cover(a.Rect) },
            SpotlightAnnotation a => a with { Rect = Area(a.Rect) },
            ImageAnnotation a => a with { Rect = Area(a.Rect) },
            HighlightAnnotation a => a with { Rect = Area(a.Rect) },
            RectShapeAnnotation a => a with { Rect = Area(a.Rect) },
            CircleShapeAnnotation a => a with { Rect = Area(a.Rect) },
            EraserFill a => a with { Rect = Cover(a.Rect) },
            StepNumberAnnotation a => a with { Pos = At(a.Pos) },
            EmojiAnnotation a => a with { Pos = Upright(a.Pos), Size = Math.Max(1f, a.Size * scale) },
            TextAnnotation a => a with { Pos = Upright(a.Pos), FontSize = Math.Max(1f, a.FontSize * scale), StrokeWidth = a.StrokeWidth * scale },
            MagnifierAnnotation a => a with { Pos = Upright(a.Pos), SrcRect = Around(map(new PointF(a.SrcRect.X + a.SrcRect.Width / 2f, a.SrcRect.Y + a.SrcRect.Height / 2f)), a.SrcRect.Width * scale) },
            _ => drawing,
        };

        // Mirrored, it turns the other way.
        if (moved.Rotation != 0)
        {
            PointF origin = map(PointF.Empty), across = map(new PointF(1, 0)), down = map(new PointF(0, 1));
            if ((across.X - origin.X) * (down.Y - origin.Y) - (across.Y - origin.Y) * (down.X - origin.X) < 0)
                moved = moved with { Rotation = -moved.Rotation };
        }

        // Emoji, text and magnifiers carry their size themselves.
        if (moved is not (EmojiAnnotation or TextAnnotation or MagnifierAnnotation) && scale != 1f)
            moved = moved with { Scale = moved.Scale * scale };
        return AreaOf(moved) is { } area && (area.Width < 1 || area.Height < 1) ? null : moved;
    }

    private static Rectangle Around(PointF middle, float size)
    {
        int edge = Math.Max(3, (int)Math.Round(size));
        return new Rectangle((int)Math.Round(middle.X - edge / 2f), (int)Math.Round(middle.Y - edge / 2f), edge, edge);
    }

    private static Rectangle? AreaOf(Annotation drawing) => drawing switch
    {
        BlurRect a => a.Rect,
        BlackoutRect a => a.Rect,
        SpotlightAnnotation a => a.Rect,
        ImageAnnotation a => a.Rect,
        HighlightAnnotation a => a.Rect,
        RectShapeAnnotation a => a.Rect,
        CircleShapeAnnotation a => a.Rect,
        EraserFill a => a.Rect,
        _ => null,
    };
}
