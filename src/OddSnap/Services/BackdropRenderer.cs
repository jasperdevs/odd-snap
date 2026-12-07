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

    /// <summary>Several colors are blended into each other, one is solid.</summary>
    public static readonly IReadOnlyList<(string Name, Color[] Colors)> Presets =
    [
        ("sunset", Hex(0xFFB27A, 0xFF7A93, 0xFF9A76, 0x8E62E8, 0xE56BB8)),
        ("peach", Hex(0xFFE7CF, 0xFFC7A6, 0xFFB3B0, 0xF7A3C4, 0xFFD9C0)),
        ("candy", Hex(0xFFD3EC, 0xA9C9FF, 0xFFA6D6, 0xB79CFF, 0xF3C6FF)),
        ("lavender", Hex(0xEFE4FF, 0xC6B4FF, 0xB9D3FF, 0x9C8CF5, 0xD9C8FF)),
        ("aurora", Hex(0xB9F7D8, 0x5EC8F2, 0x4FE0C0, 0x6A6CF0, 0x7FD9E8)),
        ("ocean", Hex(0x86E6F5, 0x3F9DFF, 0x58C4FA, 0x2746C7, 0x3B7BF0)),
        ("mint", Hex(0xE6FBF0, 0xA5E8D8, 0xC9F2DD, 0x6CC6CF, 0xB8ECE4)),
        ("meadow", Hex(0xF3F6A0, 0x9BDD6B, 0xC9E86F, 0x2C9C8B, 0x6CC97A)),
        ("ember", Hex(0xFFD577, 0xFF8744, 0xF95F52, 0x8A2357, 0xFF9F45)),
        ("rose", Hex(0xFFE1E6, 0xFFAFC0, 0xF58BA9, 0xB64A78, 0xFFC4CE)),
        ("forest", Hex(0xBFE0AE, 0x4E9A72, 0x7DBB8A, 0x123F3B, 0x2F7561)),
        ("midnight", Hex(0x4A63B8, 0x252E66, 0x513B96, 0x0C1030, 0x33428C)),
        ("ice", Hex(0xFFFFFF, 0xDCEBFF, 0xF0F0FF, 0xBFD3F5, 0xE9F3FF)),
        ("graphite", Hex(0x5A606D, 0x343841, 0x454A55, 0x15171B, 0x3C414B)),
        ("white", Hex(0xFFFFFF)),
        ("cream", Hex(0xF5EFE3)),
        ("gray", Hex(0xB4BAC4)),
        ("blue", Hex(0x1D55C9)),
        ("black", Hex(0x0F0F10)),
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

    /// <summary>Where the screenshot itself ends up, inside its frame.</summary>
    public static Rectangle Place(Size source, BackdropStyle style)
    {
        var (left, top, right, bottom) = MeasureFrame(source, style.Frame);
        var (_, picture) = Measure(new Size(source.Width + left + right, source.Height + top + bottom), style);
        return new Rectangle(picture.X + left, picture.Y + top, source.Width, source.Height);
    }

    /// <summary>How much a frame adds on each side.</summary>
    private static (int Left, int Top, int Right, int Bottom) MeasureFrame(Size source, BackdropFrame frame)
    {
        float longest = Math.Max(source.Width, source.Height);
        switch (frame)
        {
            case BackdropFrame.None or BackdropFrame.Glass:
                return default;
            case BackdropFrame.Photo:
                int edge = (int)Math.Round(Math.Clamp(longest * 0.035f, 10, 90));
                return (edge, edge, edge, edge * 4);
            default:
                return (0, (int)Math.Round(Math.Clamp(longest * (frame == BackdropFrame.Browser ? 0.045f : 0.035f), 28, 110)), 0, 0);
        }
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

            if (style.Background != BackdropStyle.Transparent && IsDark(source))
            {
                // A faint light edge, like Windows draws, or a dark screenshot melts into a dark background.
                float line = Math.Max(1, unit);
                using var rim = new Pen(Color.FromArgb(46, 255, 255, 255), line);
                using var outline = Rounded(RectangleF.Inflate(picture, line / 2, line / 2), radius + line / 2);
                g.DrawPath(rim, outline);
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
        switch (style.Background)
        {
            case BackdropStyle.Transparent:
                return;
            case BackdropStyle.Blur:
                PaintBlurred(g, source, canvas);
                return;
            case BackdropStyle.Hills or BackdropStyle.HillsSunset or BackdropStyle.HillsNight when LoadHills() is { } hills:
                using (hills)
                {
                    if (style.Background == BackdropStyle.HillsSunset)
                        BackdropPainter.Recolor(hills, Hex(0x2C1B5A, 0x6E3A8C, 0xD95F86, 0xFF9D6E, 0xFFE3A8), Hex(0x160F2E, 0x35204F, 0x6A3566, 0xA94F6B, 0xF0936B));
                    else if (style.Background == BackdropStyle.HillsNight)
                        BackdropPainter.Recolor(hills, Hex(0x04061A, 0x0C1440, 0x1C2F78, 0x3F62B5, 0xC3D8FF), Hex(0x04101C, 0x0B2A33, 0x154848, 0x2A6E5E, 0x58A083));
                    PaintPixelArt(g, hills, canvas);
                }

                return;
            case BackdropStyle.Wallpaper or BackdropStyle.OwnImage when LoadPicture(style) is { } picture:
                using (picture)
                    Cover(g, picture, canvas);
                return;
        }

        int layout = 0;
        Color[] colors;
        if (style.Background == BackdropStyle.Match)
        {
            colors = BackdropPainter.MatchColors(source);
        }
        else if (style.Background == BackdropStyle.OwnColors && ParseColors(style.OwnColorList) is { Length: > 0 } own)
        {
            colors = own;
        }
        else
        {
            // The first one also when a picture can no longer be opened.
            layout = Math.Max(0, Presets.ToList().FindIndex(preset => preset.Name == style.Background));
            colors = Presets[layout].Colors;
        }

        using var painted = new Bitmap(canvas.Width, canvas.Height, PixelFormat.Format32bppArgb);
        BackdropPainter.Paint(painted, colors, layout);
        var state = g.Save();
        g.InterpolationMode = InterpolationMode.NearestNeighbor;
        g.DrawImage(painted, new Rectangle(Point.Empty, canvas), 0, 0, canvas.Width, canvas.Height, GraphicsUnit.Pixel);
        g.Restore(state);
    }

    /// <summary>Reads colors like "#FF8800, 2266CC". Anything that is not a color is skipped.</summary>
    internal static Color[] ParseColors(string? text) => (text ?? "")
        .Split([',', ' ', ';'], StringSplitOptions.RemoveEmptyEntries)
        .Select(part => part.TrimStart('#'))
        .Where(part => part.Length == 6 && part.All(char.IsAsciiHexDigit))
        .SelectMany(part => Hex(Convert.ToInt32(part, 16)))
        .Take(5)
        .ToArray();

    /// <summary>Whole-number scaling keeps every pixel square.</summary>
    private static void PaintPixelArt(Graphics g, Bitmap art, Size canvas)
    {
        int scale = (int)Math.Ceiling(Math.Max((double)canvas.Width / art.Width, (double)canvas.Height / art.Height));
        var state = g.Save();
        g.InterpolationMode = InterpolationMode.NearestNeighbor;
        // The horizon stays in view: the bottom is always visible, the sky is cut.
        g.DrawImage(art, new Rectangle((canvas.Width - art.Width * scale) / 2, (int)((canvas.Height - art.Height * scale) * 0.75), art.Width * scale, art.Height * scale),
            0, 0, art.Width, art.Height, GraphicsUnit.Pixel);
        g.Restore(state);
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
        BackdropPainter.Enliven(tiny);
        Cover(g, tiny, canvas);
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

        var (edge, bar, _, bottom) = MeasureFrame(source.Size, frame);
        if (frame == BackdropFrame.Photo)
        {
            var photo = new Bitmap(source.Width + edge * 2, source.Height + edge + bottom, PixelFormat.Format32bppArgb);
            using var p = Graphics.FromImage(photo);
            p.Clear(Color.FromArgb(250, 249, 246));
            CopyExactly(p, source, edge, edge);
            return photo;
        }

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
