using System.Drawing;
using System.Drawing.Drawing2D;
using OddSnap.Helpers;

namespace OddSnap.Capture;

/// <summary>How every selection looks: what is chosen stays as it is, and everything around it gets darker.</summary>
internal static class SelectionFrameRenderer
{
    /// <summary>How dark it gets around a selection, from 0 to 255.</summary>
    public const int DimAlpha = 110;

    /// <summary>A line around what is chosen is white, with a thin dark edge so it also shows on white.</summary>
    public static readonly Color LineColor = Color.White;
    public static readonly Color EdgeColor = Color.FromArgb(120, 0, 0, 0);

    private static readonly SolidBrush DimBrush = new(Color.FromArgb(DimAlpha, 0, 0, 0));

    private static int LineWidth => Math.Max(1, UiChrome.ScaleInt(2));

    /// <summary>Whether a selection is big enough to be drawn.</summary>
    public static bool IsShown(Rectangle selection) => selection is { Width: > 2, Height: > 2 };

    /// <summary>Darkens everything but the selection. An empty one darkens everything.</summary>
    /// <param name="clip">What is being repainted. Nothing else is touched, which keeps dragging fast.</param>
    public static void DimAround(Graphics g, Rectangle selection, Rectangle clip)
    {
        var smoothing = g.SmoothingMode;
        g.SmoothingMode = SmoothingMode.None;
        foreach (var part in Around(selection, clip))
            g.FillRectangle(DimBrush, part);
        g.SmoothingMode = smoothing;
    }

    /// <summary>The parts of an area around a hole in it: above, below, left and right.</summary>
    internal static IEnumerable<Rectangle> Around(Rectangle hole, Rectangle area)
    {
        if (area.Width <= 0 || area.Height <= 0)
            yield break;

        hole.Intersect(area);
        if (hole.Width <= 0 || hole.Height <= 0)
        {
            yield return area;
            yield break;
        }

        if (hole.Top > area.Top)
            yield return Rectangle.FromLTRB(area.Left, area.Top, area.Right, hole.Top);
        if (hole.Bottom < area.Bottom)
            yield return Rectangle.FromLTRB(area.Left, hole.Bottom, area.Right, area.Bottom);
        if (hole.Left > area.Left)
            yield return Rectangle.FromLTRB(area.Left, hole.Top, hole.Left, hole.Bottom);
        if (hole.Right < area.Right)
            yield return Rectangle.FromLTRB(hole.Right, hole.Top, area.Right, hole.Bottom);
    }

    /// <summary>
    /// A frame of whole pixels just outside the selection, so it is sharp and covers nothing that is captured.
    /// Along the edge of the screen it moves inside, where it can still be seen.
    /// </summary>
    public static void DrawFrame(Graphics g, Rectangle selection, Rectangle limits)
    {
        if (selection.Width <= 0 || selection.Height <= 0)
            return;

        int line = LineWidth;
        var outer = Rectangle.Intersect(Rectangle.Inflate(selection, line + 1, line + 1), limits);
        var middle = Rectangle.Inflate(outer, -1, -1);
        var inner = Rectangle.Inflate(middle, -line, -line);
        var smoothing = g.SmoothingMode;
        g.SmoothingMode = SmoothingMode.None;
        var edge = SketchRenderer.GetToolColorBrush(EdgeColor);
        foreach (var side in Around(middle, outer))
            g.FillRectangle(edge, side);
        var white = SketchRenderer.GetToolColorBrush(LineColor);
        foreach (var side in Around(inner, middle))
            g.FillRectangle(white, side);
        g.SmoothingMode = smoothing;
    }

    /// <summary>The frame around a drawing that is selected.</summary>
    public static void DrawOutline(Graphics g, Rectangle rect)
    {
        var (smoothing, offset) = (g.SmoothingMode, g.PixelOffsetMode);
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.PixelOffsetMode = PixelOffsetMode.Half; // or the line lies on half pixels and gets blurred
        g.DrawRectangle(Edge, rect);
        g.DrawRectangle(Line, rect);
        g.PixelOffsetMode = offset;
        g.SmoothingMode = smoothing;
    }

    /// <summary>A selection drawn by hand. It gets dark around it once it encloses something.</summary>
    public static void DrawFreeform(Graphics g, IReadOnlyList<Point> points, bool closed, Rectangle clip)
    {
        using var path = new GraphicsPath();
        if (points.Count >= 2)
            path.AddLines([.. points]);
        if (closed)
            path.CloseFigure();

        var smoothing = g.SmoothingMode;
        g.SmoothingMode = SmoothingMode.AntiAlias;
        if (closed)
        {
            using var around = new Region(clip);
            around.Exclude(path);
            g.FillRegion(DimBrush, around);
        }

        if (points.Count >= 2)
        {
            g.DrawPath(Edge, path);
            g.DrawPath(Line, path);
        }

        g.SmoothingMode = smoothing;
    }

    private static Pen Line => SketchRenderer.GetRoundJoinPen(LineColor, LineWidth);
    private static Pen Edge => SketchRenderer.GetRoundJoinPen(EdgeColor, LineWidth + 2);
}
