using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using OddSnap.Helpers;
using OddSnap.Models;

namespace OddSnap.Services;

/// <summary>The frames a screenshot can get before it goes on its background, drawn like the windows people know.</summary>
internal static class BackdropFrames
{
    /// <summary>The colors of a window around a light or a dark screenshot.</summary>
    private sealed record Look(Color Bar, Color Raised, Color Ink, Color Quiet, Color Line);

    private static readonly Look Light = new(Color.FromArgb(243, 243, 243), Color.White, Color.FromArgb(28, 28, 28), Color.FromArgb(110, 110, 114), Color.FromArgb(222, 222, 226));
    private static readonly Look Dark = new(Color.FromArgb(32, 32, 32), Color.FromArgb(50, 50, 50), Color.FromArgb(240, 240, 240), Color.FromArgb(160, 160, 164), Color.FromArgb(60, 60, 62));

    /// <summary>How large one pixel of a normal window is on a screenshot of this size.</summary>
    private static float Unit(Size source) => Math.Clamp(Math.Max(source.Width, source.Height) / 1000f, 0.9f, 3.2f);

    /// <summary>True for the ones that go around the finished shape instead of being part of the picture.</summary>
    public static bool IsAround(BackdropFrame frame) => frame is BackdropFrame.None or BackdropFrame.Glass or BackdropFrame.Edge or BackdropFrame.Stack;

    /// <summary>How much a frame adds on each side.</summary>
    public static (int Left, int Top, int Right, int Bottom) Measure(Size source, BackdropFrame frame)
    {
        if (IsAround(frame))
            return default;
        if (frame == BackdropFrame.Photo)
        {
            int edge = (int)Math.Round(Math.Clamp(Math.Max(source.Width, source.Height) * 0.035f, 10, 90));
            return (edge, edge, edge, edge * 4);
        }

        return (0, (int)Math.Round((frame == BackdropFrame.Browser ? 76 : 32) * Unit(source)), 0, 0);
    }

    /// <summary>The screenshot with a title bar, browser bar or photo edge around it.</summary>
    public static Bitmap Add(Bitmap source, BackdropFrame frame)
    {
        if (IsAround(frame))
            return source.Clone(new Rectangle(Point.Empty, source.Size), PixelFormat.Format32bppArgb);

        var (left, top, right, bottom) = Measure(source.Size, frame);
        var result = new Bitmap(source.Width + left + right, source.Height + top + bottom, PixelFormat.Format32bppArgb);
        using var g = Graphics.FromImage(result);
        float unit = Unit(source.Size);
        if (frame == BackdropFrame.Photo)
        {
            g.Clear(Color.FromArgb(250, 249, 246));
            CopyExactly(g, source, left, top);
            // The picture lies a little deeper than the paper.
            using var edge = new Pen(Color.FromArgb(40, 0, 0, 0), Math.Max(1, unit));
            g.DrawRectangle(edge, left - edge.Width / 2, top - edge.Width / 2, source.Width + edge.Width, source.Height + edge.Width);
            return result;
        }

        var look = BackdropRenderer.IsDark(source) ? Dark : Light;
        g.Clear(frame == BackdropFrame.Browser ? Blend(look.Bar, look.Line) : look.Bar);
        CopyExactly(g, source, 0, top);
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.PixelOffsetMode = PixelOffsetMode.Half;
        float width = source.Width / unit;
        g.ScaleTransform(unit, unit);
        switch (frame)
        {
            case BackdropFrame.Window:
                DrawWindowButtons(g, look, width);
                break;
            case BackdropFrame.Dots:
                DrawDots(g, 14);
                break;
            default:
                DrawBrowser(g, look, width);
                break;
        }

        return result;
    }

    /// <summary>Minimize, maximize and close, as Windows 11 draws them.</summary>
    private static void DrawWindowButtons(Graphics g, Look look, float width)
    {
        // Narrower screenshots keep the close button at least.
        const float step = 46, size = 10, y = 16;
        using var pen = new Pen(look.Ink, 1) { StartCap = LineCap.Round, EndCap = LineCap.Round };
        float x = width - step / 2;
        g.DrawLine(pen, x - size / 2, y - size / 2, x + size / 2, y + size / 2);
        g.DrawLine(pen, x + size / 2, y - size / 2, x - size / 2, y + size / 2);
        if (width < step * 3)
            return;
        using var square = WindowsDockRenderer.RoundedRect(new RectangleF(x - step - size / 2, y - size / 2, size, size), 1.5f);
        g.DrawPath(pen, square);
        g.DrawLine(pen, x - step * 2 - size / 2, y, x - step * 2 + size / 2, y);
    }

    private static void DrawDots(Graphics g, float x)
    {
        foreach (int color in (int[])[0xFF5F57, 0xFEBC2E, 0x28C840])
        {
            using var brush = new SolidBrush(Color.FromArgb(255, Color.FromArgb(color)));
            g.FillEllipse(brush, x, 10, 12, 12);
            x += 20;
        }
    }

    /// <summary>One tab, and below it the buttons and the address.</summary>
    private static void DrawBrowser(Graphics g, Look look, float width)
    {
        const float tabTop = 8, rowTop = 36, rowHeight = 40;
        DrawWindowButtons(g, look, width);
        using var bar = new SolidBrush(look.Bar);
        g.FillRectangle(bar, 0, rowTop, width, rowHeight);

        float tabWidth = Math.Min(220, width - 160);
        if (tabWidth > 60)
        {
            // The tab runs into the row below it, so only its top is round.
            using var tab = new GraphicsPath();
            tab.AddArc(8, tabTop, 16, 16, 180, 90);
            tab.AddArc(8 + tabWidth - 16, tabTop, 16, 16, 270, 90);
            tab.AddLine(8 + tabWidth, rowTop, 8, rowTop);
            tab.CloseFigure();
            g.FillPath(bar, tab);
            using var icon = new SolidBrush(look.Quiet);
            g.FillEllipse(icon, 20, 15, 14, 14);
            using var name = new SolidBrush(Color.FromArgb(120, look.Quiet));
            using var line = WindowsDockRenderer.RoundedRect(new RectangleF(42, 19, Math.Max(8, tabWidth * 0.42f), 6), 3);
            g.FillPath(name, line);
            using var close = new Pen(look.Quiet, 1.1f) { StartCap = LineCap.Round, EndCap = LineCap.Round };
            float x = tabWidth - 10;
            g.DrawLine(close, x - 3.5f, 18.5f, x + 3.5f, 25.5f);
            g.DrawLine(close, x + 3.5f, 18.5f, x - 3.5f, 25.5f);
        }

        const float middle = rowTop + rowHeight / 2;
        using var pen = new Pen(look.Ink, 1.4f) { StartCap = LineCap.Round, EndCap = LineCap.Round, LineJoin = LineJoin.Round };
        using var faint = new Pen(Color.FromArgb(110, look.Quiet), 1.4f) { StartCap = LineCap.Round, EndCap = LineCap.Round, LineJoin = LineJoin.Round };
        DrawArrow(g, pen, 24, middle, -1);
        DrawArrow(g, faint, 58, middle, 1);
        g.DrawArc(pen, 86, middle - 6, 12, 12, -20, -300);
        g.DrawLines(pen, [new PointF(98.5f, middle - 6.5f), new PointF(98.5f, middle - 2f), new PointF(94, middle - 2f)]);

        float fieldLeft = 116, fieldWidth = width - fieldLeft - 16;
        if (fieldWidth < 40)
            return;
        using var field = WindowsDockRenderer.RoundedRect(new RectangleF(fieldLeft, rowTop + 6, fieldWidth, rowHeight - 12), 14);
        using var fill = new SolidBrush(look.Raised);
        g.FillPath(fill, field);
        using var lockBody = new SolidBrush(look.Quiet);
        using var body = WindowsDockRenderer.RoundedRect(new RectangleF(fieldLeft + 13, middle - 1.5f, 10, 7.5f), 1.5f);
        g.FillPath(lockBody, body);
        using var shackle = new Pen(look.Quiet, 1.4f);
        g.DrawArc(shackle, fieldLeft + 15, middle - 6, 6, 8, 180, 180);
        using var address = new SolidBrush(Color.FromArgb(110, look.Quiet));
        using var text = WindowsDockRenderer.RoundedRect(new RectangleF(fieldLeft + 32, middle - 3, Math.Min(150, fieldWidth * 0.4f), 6), 3);
        if (fieldWidth > 100)
            g.FillPath(address, text);
    }

    private static void DrawArrow(Graphics g, Pen pen, float x, float y, int direction)
    {
        g.DrawLine(pen, x - 6, y, x + 6, y);
        g.DrawLines(pen, [new PointF(x + direction * 1.5f, y - 4.5f), new PointF(x + direction * 6, y), new PointF(x + direction * 1.5f, y + 4.5f)]);
    }

    /// <summary>What goes behind the screenshot, once it is known where that ends up.</summary>
    public static void PaintAround(Graphics g, BackdropFrame frame, Rectangle picture, float radius, float unit)
    {
        switch (frame)
        {
            case BackdropFrame.Glass:
                {
                    float edge = Math.Max(3, 9 * unit), line = Math.Max(1, unit);
                    using var fill = new SolidBrush(Color.FromArgb(80, 255, 255, 255));
                    using var glass = Rounded(RectangleF.Inflate(picture, edge, edge), radius + edge);
                    g.FillPath(fill, glass);
                    using var rim = new Pen(Color.FromArgb(110, 255, 255, 255), line);
                    using var outline = Rounded(RectangleF.Inflate(picture, edge - line / 2, edge - line / 2), radius + edge - line / 2);
                    g.DrawPath(rim, outline);
                    break;
                }
            case BackdropFrame.Edge:
                {
                    float edge = Math.Max(4, 12 * unit);
                    using var card = Rounded(RectangleF.Inflate(picture, edge, edge), radius + edge);
                    g.FillPath(Brushes.White, card);
                    break;
                }
            case BackdropFrame.Stack:
                for (int i = 2; i > 0; i--)
                {
                    float inset = picture.Width * 0.045f * i, lift = Math.Max(4, 17 * unit) * i;
                    using var fill = new SolidBrush(Color.FromArgb(i == 1 ? 150 : 80, 255, 255, 255));
                    // Only what sticks out: a see-through screenshot must not show the cards behind it.
                    var state = g.Save();
                    float below = i == 1 ? picture.Y : picture.Y - lift / 2;
                    g.SetClip(new RectangleF(picture.X, picture.Y - lift - 1, picture.Width, below - picture.Y + lift + 1 + (i == 1 ? radius : 0)));
                    using var card = Rounded(new RectangleF(picture.X + inset, picture.Y - lift, picture.Width - inset * 2, lift * 2 + radius), radius);
                    g.FillPath(fill, card);
                    g.Restore(state);
                }

                break;
        }
    }

    private static GraphicsPath Rounded(RectangleF area, float radius) => WindowsDockRenderer.RoundedRect(area, Math.Max(0.1f, radius));

    private static Color Blend(Color a, Color b) => Color.FromArgb((a.R + b.R) / 2, (a.G + b.G) / 2, (a.B + b.B) / 2);

    /// <summary>Pixel for pixel, without softening the edges.</summary>
    private static void CopyExactly(Graphics g, Bitmap source, int x, int y)
    {
        var state = g.Save();
        g.InterpolationMode = InterpolationMode.NearestNeighbor;
        g.PixelOffsetMode = PixelOffsetMode.Half;
        g.DrawImage(source, new Rectangle(x, y, source.Width, source.Height), 0, 0, source.Width, source.Height, GraphicsUnit.Pixel);
        g.Restore(state);
    }
}
