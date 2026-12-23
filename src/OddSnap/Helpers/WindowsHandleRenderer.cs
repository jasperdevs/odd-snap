using System.Drawing;

namespace OddSnap.Helpers;

public static class WindowsHandleRenderer
{
    public static int Size => UiChrome.ScaleInt(9);
    public static int HitSize => UiChrome.ScaleInt(22);

    public static RectangleF CenteredAt(PointF point) =>
        new(point.X - Size / 2f, point.Y - Size / 2f, Size, Size);

    public static Rectangle HitRect(Point point) =>
        new(point.X - HitSize / 2, point.Y - HitSize / 2, HitSize, HitSize);

    public static void Paint(Graphics g, RectangleF rect)
    {
        g.SmoothingMode = System.Drawing.Drawing2D.SmoothingMode.AntiAlias;
        g.FillEllipse(Capture.SketchRenderer.GetToolColorBrush(Capture.SelectionFrameRenderer.EdgeColor), RectangleF.Inflate(rect, 1f, 1f));
        g.FillEllipse(Capture.SketchRenderer.GetToolColorBrush(Capture.SelectionFrameRenderer.LineColor), rect);
    }
}
