using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.IO;
using OddSnap.Helpers;
using OddSnap.Models;

namespace OddSnap.Services;

/// <summary>Puts a screenshot in a frame, on a background.</summary>
internal static class BackdropRenderer
{
    private const double MaxPadding = 30, MaxCorners = 60;

    /// <summary>Two or three colors make a gradient from the top left, one is solid.</summary>
    public static readonly IReadOnlyList<(string Name, Color[] Colors)> Presets =
    [
        ("sunset", Hex(0xFF9A62, 0xFF5E7E, 0x8F4BD8)),
        ("ocean", Hex(0x43C6F0, 0x2F6BEA)),
        ("meadow", Hex(0xB6E35A, 0x2FA36B)),
        ("grape", Hex(0xB58CFF, 0x5B3FD6)),
        ("candy", Hex(0xFFC1E3, 0xA8C8FF)),
        ("peach", Hex(0xFFE2B8, 0xFF9E8A)),
        ("mint", Hex(0xD5F7E6, 0x7FD4D0)),
        ("night", Hex(0x2B3A67, 0x0B1026)),
        ("ember", Hex(0xF9B23B, 0xD93A2B)),
        ("silver", Hex(0xF4F6F9, 0xC9D1DC)),
        ("white", Hex(0xFFFFFF)),
        ("gray", Hex(0x8A8F98)),
        ("black", Hex(0x111111)),
    ];

    private static Color[] Hex(params int[] colors) => colors.Select(color => Color.FromArgb(255, Color.FromArgb(color))).ToArray();

    /// <summary>The size of the result for a framed screenshot of the given size, and where the screenshot goes.</summary>
    internal static (Size Canvas, Rectangle Picture) Measure(Size framed, BackdropStyle style)
    {
        int padding = (int)Math.Round(Math.Max(framed.Width, framed.Height) * Math.Clamp(style.Padding, 0, MaxPadding) / 100);
        double width = framed.Width + padding * 2, height = framed.Height + padding * 2;
        double ratio = style.Shape switch
        {
            BackdropShape.Square => 1,
            BackdropShape.Landscape4x3 => 4d / 3,
            BackdropShape.Widescreen16x9 => 16d / 9,
            BackdropShape.Portrait4x5 => 4d / 5,
            BackdropShape.Portrait9x16 => 9d / 16,
            _ => width / height,
        };
        // The background grows to the shape; the screenshot never shrinks.
        if (width / height < ratio)
            width = height * ratio;
        else
            height = width / ratio;

        var canvas = new Size((int)Math.Round(width), (int)Math.Round(height));
        return (canvas, new Rectangle((canvas.Width - framed.Width) / 2, (canvas.Height - framed.Height) / 2, framed.Width, framed.Height));
    }

    public static Bitmap Render(Bitmap source, BackdropStyle style)
    {
        using var framed = AddFrame(source, style.Frame);
        var (canvas, picture) = Measure(framed.Size, style);
        var result = new Bitmap(canvas.Width, canvas.Height, PixelFormat.Format32bppArgb);
        try
        {
            using var g = Graphics.FromImage(result);
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.PixelOffsetMode = PixelOffsetMode.Half;
            g.InterpolationMode = InterpolationMode.HighQualityBicubic;
            PaintBackground(g, source, style, canvas);

            float unit = Math.Max(framed.Width, framed.Height) / 1000f;
            float radius = Math.Min((float)Math.Clamp(style.Corners, 0, MaxCorners) * unit, Math.Min(framed.Width, framed.Height) / 2f);
            if (style.Shadow > 0)
                PaintShadow(g, canvas, picture, radius, unit, (float)Math.Clamp(style.Shadow / 100, 0, 1));

            if (style.Frame == BackdropFrame.Glass)
            {
                float edge = Math.Max(3, 9 * unit);
                using var glass = Rounded(RectangleF.Inflate(picture, edge, edge), radius + edge);
                using var fill = new SolidBrush(Color.FromArgb(80, 255, 255, 255));
                using var rim = new Pen(Color.FromArgb(110, 255, 255, 255), Math.Max(1, unit));
                g.FillPath(fill, glass);
                g.DrawPath(rim, glass);
            }

            if (radius < 0.5f)
            {
                g.DrawImage(framed, picture, 0, 0, framed.Width, framed.Height, GraphicsUnit.Pixel);
            }
            else
            {
                // Filling a shape with the picture gives smooth corners; clipping would not.
                using var brush = new TextureBrush(framed, WrapMode.Clamp);
                brush.TranslateTransform(picture.X, picture.Y);
                using var shape = Rounded(picture, radius);
                g.InterpolationMode = InterpolationMode.NearestNeighbor;
                g.FillPath(brush, shape);
            }

            return result;
        }
        catch
        {
            result.Dispose();
            throw;
        }
    }

    /// <summary>Just the background, for showing what can be chosen.</summary>
    public static Bitmap RenderBackground(Bitmap source, BackdropStyle style, Size size)
    {
        var result = new Bitmap(size.Width, size.Height, PixelFormat.Format32bppArgb);
        using var g = Graphics.FromImage(result);
        g.PixelOffsetMode = PixelOffsetMode.Half;
        g.InterpolationMode = InterpolationMode.HighQualityBicubic;
        PaintBackground(g, source, style, size);
        return result;
    }

    private static void PaintBackground(Graphics g, Bitmap source, BackdropStyle style, Size canvas)
    {
        var area = new Rectangle(Point.Empty, canvas);
        switch (style.Background)
        {
            case BackdropStyle.Transparent:
                return;
            case BackdropStyle.Blur:
                PaintBlurred(g, source, canvas);
                return;
            case BackdropStyle.Hills when LoadHills() is { } hills:
                using (hills)
                {
                    g.InterpolationMode = InterpolationMode.NearestNeighbor;
                    Cover(g, hills, canvas);
                    g.InterpolationMode = InterpolationMode.HighQualityBicubic;
                }

                return;
            case BackdropStyle.Wallpaper or BackdropStyle.OwnImage when LoadPicture(style) is { } picture:
                using (picture)
                    Cover(g, picture, canvas);
                return;
        }

        // Also when a picture can no longer be opened.
        var colors = Presets.FirstOrDefault(preset => preset.Name == style.Background).Colors ?? Presets[0].Colors;
        using var brush = CreateBrush(colors, area);
        g.FillRectangle(brush, area);
    }

    private static Brush CreateBrush(Color[] colors, Rectangle area)
    {
        if (colors.Length == 1)
            return new SolidBrush(colors[0]);

        // A pixel larger, so the last row does not start over with the first color.
        return new LinearGradientBrush(Rectangle.Inflate(area, 1, 1), colors[0], colors[^1], 45f, isAngleScaleable: true)
        {
            InterpolationColors = new ColorBlend
            {
                Colors = colors,
                Positions = colors.Select((_, i) => i / (float)(colors.Length - 1)).ToArray(),
            },
        };
    }

    private static void Cover(Graphics g, Image picture, Size canvas)
    {
        float scale = Math.Max((float)canvas.Width / picture.Width, (float)canvas.Height / picture.Height);
        float width = picture.Width * scale, height = picture.Height * scale;
        float left = (canvas.Width - width) / 2, top = (canvas.Height - height) / 2;
        using var attributes = new ImageAttributes();
        attributes.SetWrapMode(WrapMode.TileFlipXY);
        g.DrawImage(picture, [new PointF(left, top), new PointF(left + width, top), new PointF(left, top + height)],
            new RectangleF(0, 0, picture.Width, picture.Height), GraphicsUnit.Pixel, attributes);
    }

    private static void PaintBlurred(Graphics g, Bitmap source, Size canvas)
    {
        // Shrinking to a handful of pixels and blurring those is fast at any size, and no text survives it.
        const int longest = 48;
        double scale = (double)longest / Math.Max(source.Width, source.Height);
        using var tiny = new Bitmap(Math.Max(4, (int)(source.Width * scale)), Math.Max(4, (int)(source.Height * scale)), PixelFormat.Format32bppArgb);
        using (var t = Graphics.FromImage(tiny))
        {
            t.InterpolationMode = InterpolationMode.HighQualityBicubic;
            t.PixelOffsetMode = PixelOffsetMode.Half;
            using var attributes = new ImageAttributes();
            attributes.SetWrapMode(WrapMode.TileFlipXY);
            t.DrawImage(source, new Rectangle(Point.Empty, tiny.Size), 0, 0, source.Width, source.Height, GraphicsUnit.Pixel, attributes);
        }

        BoxBlur(tiny, 4, passes: 3);
        Cover(g, tiny, canvas);
        using var veil = new SolidBrush(Color.FromArgb(40, 0, 0, 0));
        g.FillRectangle(veil, new Rectangle(Point.Empty, canvas));
    }

    private static void PaintShadow(Graphics g, Size canvas, Rectangle picture, float radius, float unit, float strength)
    {
        // Drawn small and scaled up: a soft shadow has no detail to lose.
        float shrink = Math.Max(1, Math.Max(canvas.Width, canvas.Height) / 400f);
        using var small = new Bitmap((int)Math.Ceiling(canvas.Width / shrink), (int)Math.Ceiling(canvas.Height / shrink), PixelFormat.Format32bppArgb);
        using (var s = Graphics.FromImage(small))
        {
            s.SmoothingMode = SmoothingMode.AntiAlias;
            s.ScaleTransform(1 / shrink, 1 / shrink);
            s.TranslateTransform(0, 14 * unit);
            using var shape = Rounded(picture, Math.Max(radius, 1));
            using var ink = new SolidBrush(Color.FromArgb((int)(190 * strength), 0, 0, 0));
            s.FillPath(ink, shape);
        }

        BoxBlur(small, Math.Max(1, (int)Math.Round(15 * unit / shrink)), passes: 3);
        using var attributes = new ImageAttributes();
        attributes.SetWrapMode(WrapMode.TileFlipXY);
        g.DrawImage(small, new Rectangle(0, 0, (int)Math.Round(small.Width * shrink), (int)Math.Round(small.Height * shrink)),
            0, 0, small.Width, small.Height, GraphicsUnit.Pixel, attributes);
    }

    /// <summary>The screenshot with a title bar, browser bar or photo edge around it.</summary>
    internal static Bitmap AddFrame(Bitmap source, BackdropFrame frame)
    {
        if (frame is BackdropFrame.None or BackdropFrame.Glass)
            return source.Clone(new Rectangle(Point.Empty, source.Size), PixelFormat.Format32bppArgb);

        float longest = Math.Max(source.Width, source.Height);
        if (frame == BackdropFrame.Photo)
        {
            int edge = (int)Math.Round(Math.Clamp(longest * 0.035f, 10, 90)), bottom = edge * 4;
            var photo = new Bitmap(source.Width + edge * 2, source.Height + edge + bottom, PixelFormat.Format32bppArgb);
            using var p = Graphics.FromImage(photo);
            p.Clear(Color.FromArgb(250, 249, 246));
            CopyExactly(p, source, edge, edge);
            return photo;
        }

        int bar = (int)Math.Round(Math.Clamp(longest * (frame == BackdropFrame.Browser ? 0.045f : 0.035f), 28, 110));
        bool dark = IsDark(source);
        var ink = dark ? Color.FromArgb(210, 210, 210) : Color.FromArgb(80, 80, 84);
        var result = new Bitmap(source.Width, source.Height + bar, PixelFormat.Format32bppArgb);
        using var g = Graphics.FromImage(result);
        g.Clear(dark ? Color.FromArgb(43, 43, 43) : Color.FromArgb(238, 238, 240));
        CopyExactly(g, source, 0, bar);
        g.SmoothingMode = SmoothingMode.AntiAlias;

        if (frame == BackdropFrame.Window)
        {
            float size = bar * 0.28f, step = bar * 1.35f, y = bar / 2f, x = source.Width - step / 2;
            using var pen = new Pen(ink, Math.Max(1, bar * 0.035f));
            g.DrawLine(pen, x - size / 2, y - size / 2, x + size / 2, y + size / 2);
            g.DrawLine(pen, x + size / 2, y - size / 2, x - size / 2, y + size / 2);
            g.DrawRectangle(pen, x - step - size / 2, y - size / 2, size, size);
            g.DrawLine(pen, x - step * 2 - size / 2, y, x - step * 2 + size / 2, y);
            return result;
        }

        float dot = bar * 0.3f, left = bar * 0.5f;
        foreach (var color in Hex(0xFF5F57, 0xFEBC2E, 0x28C840))
        {
            using var brush = new SolidBrush(color);
            g.FillEllipse(brush, left, (bar - dot) / 2, dot, dot);
            left += dot * 1.65f;
        }

        if (frame == BackdropFrame.Browser)
        {
            float height = bar * 0.58f, x = left + bar * 0.35f, width = source.Width - x * 2;
            if (width > bar)
            {
                using var field = Rounded(new RectangleF(x, (bar - height) / 2, width, height), height / 2);
                using var fill = new SolidBrush(dark ? Color.FromArgb(28, 28, 28) : Color.White);
                g.FillPath(fill, field);
            }
        }

        return result;
    }

    /// <summary>Pixel for pixel, without softening the edges.</summary>
    private static void CopyExactly(Graphics g, Bitmap source, int x, int y)
    {
        var state = g.Save();
        g.InterpolationMode = InterpolationMode.NearestNeighbor;
        g.PixelOffsetMode = PixelOffsetMode.Half;
        g.DrawImage(source, new Rectangle(x, y, source.Width, source.Height), 0, 0, source.Width, source.Height, GraphicsUnit.Pixel);
        g.Restore(state);
    }

    /// <summary>The title bar follows what is right below it.</summary>
    internal static bool IsDark(Bitmap source)
    {
        long sum = 0;
        int count = 0, rows = Math.Min(source.Height, 24);
        for (int y = 0; y < rows; y += Math.Max(1, rows / 4))
        {
            for (int x = 0; x < source.Width; x += Math.Max(1, source.Width / 40))
            {
                var pixel = source.GetPixel(x, y);
                sum += (pixel.R * 299 + pixel.G * 587 + pixel.B * 114) / 1000;
                count++;
            }
        }

        return count > 0 && sum / count < 110;
    }

    private static GraphicsPath Rounded(RectangleF area, float radius) => WindowsDockRenderer.RoundedRect(area, Math.Max(0.1f, radius));

    private static Bitmap? LoadHills()
    {
        if (System.Windows.Application.GetResourceStream(new Uri("pack://application:,,,/OddSnap;component/Assets/pixel_hills.png")) is not { } resource)
            return null;
        using (resource.Stream)
        using (var loaded = new Bitmap(resource.Stream))
            return new Bitmap(loaded);
    }

    private static Bitmap? LoadPicture(BackdropStyle style)
    {
        string? path = style.Background == BackdropStyle.OwnImage ? style.ImagePath : Native.DesktopWallpaper.GetPath();
        try
        {
            return File.Exists(path) ? BitmapPerf.LoadDetached(path) : null;
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("backdrop.picture", ex.Message, ex);
            return null;
        }
    }

    private static unsafe void BoxBlur(Bitmap bitmap, int radius, int passes)
    {
        int width = bitmap.Width, height = bitmap.Height;
        var data = bitmap.LockBits(new Rectangle(0, 0, width, height), ImageLockMode.ReadWrite, PixelFormat.Format32bppPArgb);
        try
        {
            var line = new byte[Math.Max(width, height) * 4];
            byte* origin = (byte*)data.Scan0;
            for (int pass = 0; pass < passes; pass++)
            {
                for (int y = 0; y < height; y++)
                    BlurLine(origin + y * data.Stride, width, 4, radius, line);
                for (int x = 0; x < width; x++)
                    BlurLine(origin + x * 4, height, data.Stride, radius, line);
            }
        }
        finally { bitmap.UnlockBits(data); }
    }

    private static unsafe void BlurLine(byte* start, int length, int step, int radius, byte[] line)
    {
        for (int i = 0; i < length; i++)
        {
            byte* pixel = start + i * (long)step;
            for (int channel = 0; channel < 4; channel++)
                line[i * 4 + channel] = pixel[channel];
        }

        int window = radius * 2 + 1;
        for (int channel = 0; channel < 4; channel++)
        {
            int sum = 0;
            for (int i = -radius; i <= radius; i++)
                sum += line[Math.Clamp(i, 0, length - 1) * 4 + channel];
            for (int i = 0; i < length; i++)
            {
                start[i * (long)step + channel] = (byte)(sum / window);
                sum += line[Math.Min(length - 1, i + radius + 1) * 4 + channel] - line[Math.Max(0, i - radius) * 4 + channel];
            }
        }
    }
}
