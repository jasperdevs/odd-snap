using System.Drawing;
using System.Drawing.Drawing2D;
using OddSnap.Helpers;

namespace OddSnap.Capture;

internal static class SelectionFrameRenderer
{
    private static readonly SolidBrush FillBrush = new(Color.FromArgb(34, 0, 0, 0));

    private static Pen Line => SketchRenderer.GetRoundJoinPen(UiChrome.SystemAccent, 2f);

    public static void DrawRectangle(Graphics g, Rectangle rect, bool fill = true)
    {
        if (rect.Width <= 0 || rect.Height <= 0)
            return;

        var oldSmoothing = g.SmoothingMode;
        g.SmoothingMode = SmoothingMode.AntiAlias;

        if (fill)
            g.FillRectangle(FillBrush, rect);

        var outline = rect;
        outline.Width = Math.Max(1, outline.Width - 1);
        outline.Height = Math.Max(1, outline.Height - 1);

        g.DrawRectangle(Line, outline);

        g.SmoothingMode = oldSmoothing;
    }

    public static void DrawPath(Graphics g, IReadOnlyList<Point> points, bool closed, bool fill = true)
    {
        if (points.Count < 2)
            return;

        using var path = new GraphicsPath();
        path.StartFigure();
        path.AddLine(points[0], points[1]);
        for (int i = 2; i < points.Count; i++)
            path.AddLine(points[i - 1], points[i]);
        if (closed && points.Count >= 3)
            path.CloseFigure();

        DrawPath(g, path, fill && closed);
    }

    public static void DrawPath(Graphics g, GraphicsPath path, bool fill = true)
    {
        var oldSmoothing = g.SmoothingMode;
        g.SmoothingMode = SmoothingMode.AntiAlias;

        if (fill)
            g.FillPath(FillBrush, path);

        g.DrawPath(Line, path);

        g.SmoothingMode = oldSmoothing;
    }
}
