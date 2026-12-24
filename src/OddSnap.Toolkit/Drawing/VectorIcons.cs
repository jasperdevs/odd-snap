using System.Collections.Concurrent;
using System.Drawing;
using System.Drawing.Imaging;
using SkiaSharp;

namespace OddSnap.Toolkit;

/// <summary>Draws icons that are given as the outline of an SVG path.</summary>
public static class VectorIcons
{
    private static readonly ConcurrentDictionary<string, SKPath?> Paths = new();

    public static Bitmap? Render(string outline, float box, Color color, int size)
    {
        if (Paths.GetOrAdd(outline, SKPath.ParseSvgPathData) is not { } path)
            return null;
        var picture = new Bitmap(size, size, PixelFormat.Format32bppPArgb);
        using var canvas = new SKCanvas(picture.Pixels);
        using var paint = new SKPaint { Color = color.ToSk(), IsAntialias = true };
        canvas.Scale(size / box);
        canvas.DrawPath(path, paint);
        return picture;
    }
}
