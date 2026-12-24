using System.Collections.Concurrent;
using SkiaSharp;

namespace OddSnap.Toolkit;

/// <summary>Draws the icons that the system has itself in place of ours.</summary>
internal static class SystemIcons
{
    private const int Limit = 512;
    private static readonly ConcurrentDictionary<(string Icon, bool Filled, float Size), SKImage?> Cache = new();

    /// <summary>In the middle of the area. False when the system has no such icon.</summary>
    /// <param name="detail">How many pixels a unit of the canvas can become later. Windows are drawn first and enlarged for the screen after that.</param>
    public static bool Draw(SKCanvas canvas, string icon, bool filled, float textSize, SKPoint middle, SKPaint paint, float detail = 1)
    {
        var matrix = canvas.TotalMatrix;
        float unit = MathF.Sqrt(matrix.ScaleX * matrix.ScaleX + matrix.SkewY * matrix.SkewY), scale = unit * detail;
        if (!(scale > 0) || textSize * scale is < 1 or > 1024)
            return false;
        if (Cache.Count > Limit)
            Cache.Clear();
        float size = MathF.Round(textSize * scale * 4) / 4;
        if (Cache.GetOrAdd((icon, filled, size), static key => Make(key.Icon, key.Filled, key.Size)) is not { } picture)
            return false;

        using var tinted = new SKPaint { Color = paint.Color, Shader = paint.Shader, IsAntialias = true };
        float width = picture.Width / scale, height = picture.Height / scale;
        var area = SKRect.Create(middle.X - width / 2, middle.Y - height / 2, width, height);
        bool upright = matrix.SkewX == 0 && matrix.SkewY == 0;
        if (upright)
        {
            // On whole pixels, or it would be blurred.
            var corner = matrix.MapPoint(area.Left, area.Top);
            float x = MathF.Round(corner.X * detail) / detail, y = MathF.Round(corner.Y * detail) / detail;
            area = SKRect.Create((x - matrix.TransX) / matrix.ScaleX, (y - matrix.TransY) / matrix.ScaleY, width, height);
        }

        canvas.DrawImage(picture, area, detail > 1 ? new SKSamplingOptions(SKFilterMode.Linear, SKMipmapMode.Linear) : new SKSamplingOptions(upright ? SKFilterMode.Nearest : SKFilterMode.Linear), tinted);
        return true;
    }

    private static SKImage? Make(string icon, bool filled, float size)
    {
        using var drawn = Desktop.Current.GetIcon(icon, filled, size);
        if (drawn is null)
            return null;
        using var mask = new SKBitmap(new SKImageInfo(drawn.Width, drawn.Height, SKColorType.Alpha8, SKAlphaType.Premul));
        using (var canvas = new SKCanvas(mask))
            canvas.DrawBitmap(drawn.Pixels, 0, 0);
        mask.SetImmutable();
        return SKImage.FromBitmap(mask);
    }
}
