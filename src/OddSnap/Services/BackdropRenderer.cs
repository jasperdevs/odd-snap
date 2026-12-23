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
        int right = canvas.Width - framed.Width, bottom = canvas.Height - framed.Height;
        var at = style.Placement switch
        {
            BackdropPlacement.Top => new Point(right / 2, 0),
            BackdropPlacement.Bottom => new Point(right / 2, bottom),
            BackdropPlacement.Left => new Point(0, bottom / 2),
            BackdropPlacement.Right => new Point(right, bottom / 2),
            _ => new Point(right / 2, bottom / 2),
        };
        return (canvas, new Rectangle(at, framed));
    }

    /// <summary>Where the screenshot itself ends up, inside its frame.</summary>
    public static Rectangle Place(Bitmap source, BackdropStyle style)
    {
        var (part, margin) = BackdropBalance.Measure(source, style);
        var shown = new Size(part.Width + margin * 2, part.Height + margin * 2);
        var (left, top, right, bottom) = BackdropFrames.Measure(shown, style.Frame);
        var (_, picture) = Measure(new Size(shown.Width + left + right, shown.Height + top + bottom), style);
        return new Rectangle(picture.X + left + margin - part.X, picture.Y + top + margin - part.Y, source.Width, source.Height);
    }

    public static Bitmap Render(Bitmap source, BackdropStyle style)
    {
        using var balanced = BackdropBalance.Apply(source, style);
        using var framed = BackdropFrames.Add(balanced ?? source, style.Frame);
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
            // Against an edge, the corners there are outside the picture.
            var body = Reach(picture, style.Placement, (int)Math.Ceiling(Math.Max(radius, 0) + 60 * unit));
            if (style.Shadow > 0)
                PaintShadow(g, canvas, body, radius, unit, (float)Math.Clamp(style.Shadow / 100, 0, 1));

            BackdropFrames.PaintAround(g, style.Frame, body, radius, unit);

            if (radius < 0.5f)
            {
                g.DrawImage(framed, picture, 0, 0, framed.Width, framed.Height, GraphicsUnit.Pixel);
            }
            else
            {
                // Filling a shape with the picture gives smooth corners; clipping would not.
                using var brush = new TextureBrush(framed, WrapMode.Clamp);
                brush.TranslateTransform(picture.X, picture.Y);
                using var shape = Rounded(body, radius);
                g.InterpolationMode = InterpolationMode.NearestNeighbor;
                g.FillPath(brush, shape);
            }

            if (style.Background != BackdropStyle.Transparent && style.Frame != BackdropFrame.Edge && IsDark(source))
            {
                // A faint light edge, like Windows draws, or a dark screenshot melts into a dark background.
                float line = Math.Max(1, unit);
                using var rim = new Pen(Color.FromArgb(46, 255, 255, 255), line);
                using var outline = Rounded(RectangleF.Inflate(body, line / 2, line / 2), radius + line / 2);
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

    private static Rectangle Reach(Rectangle picture, BackdropPlacement placement, int by) => placement switch
    {
        BackdropPlacement.Top => Rectangle.FromLTRB(picture.Left, picture.Top - by, picture.Right, picture.Bottom),
        BackdropPlacement.Bottom => Rectangle.FromLTRB(picture.Left, picture.Top, picture.Right, picture.Bottom + by),
        BackdropPlacement.Left => Rectangle.FromLTRB(picture.Left - by, picture.Top, picture.Right, picture.Bottom),
        BackdropPlacement.Right => Rectangle.FromLTRB(picture.Left, picture.Top, picture.Right + by, picture.Bottom),
        _ => picture,
    };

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
            case BackdropStyle.Blue:
                PaintSelection(g, canvas, 0x08228A, 0x0B2FB8);
                return;
            case BackdropStyle.Sunset:
                PaintSelection(g, canvas, 0xB5432F, 0xEC6C45);
                return;
            case BackdropStyle.Night:
                PaintSelection(g, canvas, 0x060A20, 0x10183F);
                return;
            case BackdropStyle.Wallpaper or BackdropStyle.OwnImage when LoadPicture(style) is { } picture:
                using (picture)
                    Cover(g, picture, canvas);
                return;
        }

        using var painted = new Bitmap(canvas.Width, canvas.Height, PixelFormat.Format32bppArgb);
        if (BackdropWaves.All.FirstOrDefault(waves => waves.Name == style.Background).Look is { } waves)
        {
            BackdropPainter.Paint(painted, waves);
            PutExactly(g, painted);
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

        BackdropPainter.Paint(painted, colors, layout);
        PutExactly(g, painted);
    }

    private static void PutExactly(Graphics g, Bitmap painted)
    {
        var state = g.Save();
        g.InterpolationMode = InterpolationMode.NearestNeighbor;
        g.DrawImage(painted, new Rectangle(Point.Empty, painted.Size), 0, 0, painted.Width, painted.Height, GraphicsUnit.Pixel);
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

    /// <summary>Smaller than this, a line around the area would only look like a mistake.</summary>
    private const float SmallestWithLine = 200;

    /// <summary>A selected area that follows the edge of the canvas, dark on the outside, like while capturing.</summary>
    private static void PaintSelection(Graphics g, Size canvas, int around, int inside)
    {
        float shorter = Math.Min(canvas.Width, canvas.Height), inset = shorter * (shorter < SmallestWithLine ? 0.1f : 0.035f), line = Math.Max(1, shorter * 0.0025f), handle = shorter * 0.0075f;
        var area = RectangleF.FromLTRB(inset, inset, canvas.Width - inset, canvas.Height - inset);
        var before = g.SmoothingMode;
        g.SmoothingMode = SmoothingMode.AntiAlias;
        using var dark = new SolidBrush(Hex(around)[0]);
        using var bright = new SolidBrush(Hex(inside)[0]);
        using var pen = new Pen(Color.White, line);
        g.FillRectangle(dark, 0, 0, canvas.Width, canvas.Height);
        g.FillRectangle(bright, area);
        if (shorter >= SmallestWithLine)
        {
            g.DrawRectangle(pen, area.X, area.Y, area.Width, area.Height);
            foreach (var corner in (PointF[])[new(area.Left, area.Top), new(area.Right, area.Top), new(area.Right, area.Bottom), new(area.Left, area.Bottom)])
                g.FillEllipse(Brushes.White, corner.X - handle, corner.Y - handle, handle * 2, handle * 2);
        }

        g.SmoothingMode = before;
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
