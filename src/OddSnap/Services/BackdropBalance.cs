using System.Drawing;
using System.Drawing.Imaging;
using OddSnap.Models;

namespace OddSnap.Services;

/// <summary>Evens out the empty space around what is in a screenshot, so one that was cut out in a hurry looks neat.</summary>
internal static class BackdropBalance
{
    private const int Tolerance = 10;

    /// <summary>The part of the screenshot to keep, and how much empty space it gets on each side.</summary>
    public static (Rectangle Part, int Margin) Measure(Bitmap source, BackdropStyle style)
    {
        var whole = new Rectangle(Point.Empty, source.Size);
        if (!style.EvenMargins || FindContent(source) is not { } content || content == whole)
            return (whole, 0);

        // The narrowest side decides, within reason.
        int longest = Math.Max(source.Width, source.Height);
        int narrowest = Math.Min(Math.Min(content.Left, content.Top), Math.Min(source.Width - content.Right, source.Height - content.Bottom));
        return (content, (int)Math.Round(Math.Clamp(narrowest, longest * 0.025, longest * 0.06)));
    }

    /// <summary>The evened out screenshot, or null when it stays as it is.</summary>
    public static Bitmap? Apply(Bitmap source, BackdropStyle style)
    {
        var (part, margin) = Measure(source, style);
        if (margin == 0)
            return null;

        var result = new Bitmap(part.Width + margin * 2, part.Height + margin * 2, PixelFormat.Format32bppArgb);
        using var g = Graphics.FromImage(result);
        g.Clear(source.GetPixel(0, 0));
        g.InterpolationMode = System.Drawing.Drawing2D.InterpolationMode.NearestNeighbor;
        g.PixelOffsetMode = System.Drawing.Drawing2D.PixelOffsetMode.Half;
        g.DrawImage(source, new Rectangle(margin, margin, part.Width, part.Height), part.X, part.Y, part.Width, part.Height, GraphicsUnit.Pixel);
        return result;
    }

    /// <summary>Everything that differs from the plain color around it. Null when the edges are not one color.</summary>
    private static unsafe Rectangle? FindContent(Bitmap source)
    {
        int width = source.Width, height = source.Height;
        var data = source.LockBits(new Rectangle(0, 0, width, height), ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
        try
        {
            byte* origin = (byte*)data.Scan0;
            int stride = data.Stride;
            byte b = origin[0], g = origin[1], r = origin[2], a = origin[3];
            bool IsPlain(int x, int y)
            {
                byte* pixel = origin + y * (long)stride + x * 4;
                return Math.Abs(pixel[0] - b) <= Tolerance && Math.Abs(pixel[1] - g) <= Tolerance && Math.Abs(pixel[2] - r) <= Tolerance && Math.Abs(pixel[3] - a) <= Tolerance;
            }

            bool IsPlainRow(int y)
            {
                for (int x = 0; x < width; x++)
                {
                    if (!IsPlain(x, y))
                        return false;
                }

                return true;
            }

            if (!IsPlainRow(0) || !IsPlainRow(height - 1))
                return null;
            int top = 1, bottom = height - 1;
            while (top < height && IsPlainRow(top))
                top++;
            if (top >= height)
                return null; // nothing in it
            while (IsPlainRow(bottom - 1))
                bottom--;

            int left = width, right = 0;
            for (int y = top; y < bottom; y++)
            {
                int from = 0, to = width;
                while (from < left && IsPlain(from, y))
                    from++;
                while (to > right && IsPlain(to - 1, y))
                    to--;
                left = Math.Min(left, from);
                right = Math.Max(right, to);
            }

            return left == 0 || right == width ? null : Rectangle.FromLTRB(left, top, right, bottom);
        }
        finally { source.UnlockBits(data); }
    }
}
