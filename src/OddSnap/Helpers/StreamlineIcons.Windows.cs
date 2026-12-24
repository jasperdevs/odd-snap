using System.Collections.Concurrent;
using System.Drawing;
using System.Drawing.Imaging;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows;
using DrawingColor = System.Drawing.Color;
using DrawingGraphics = System.Drawing.Graphics;
using DrawingPixelFormat = System.Drawing.Imaging.PixelFormat;
using DrawingRectangle = System.Drawing.Rectangle;
using MediaColor = System.Windows.Media.Color;
using MediaBrushes = System.Windows.Media.Brushes;
using MediaRect = System.Windows.Rect;

namespace OddSnap.Helpers;

public static partial class StreamlineIcons
{
    private const int WpfCacheLimit = 384;
    private static readonly ConcurrentDictionary<string, BitmapSource?> WpfCache = new();
    private static readonly ConcurrentDictionary<string, Geometry?> GeometryCache = new();

    public static Bitmap? RenderBitmap(string id, DrawingColor color, int size, bool active = false)
    {
        var source = RenderWpf(id, color, size, active);
        if (source is null)
            return null;

        return CreateGdiBitmap(source);
    }

    private static Bitmap CreateGdiBitmap(BitmapSource source)
    {
        var bitmap = new Bitmap(source.PixelWidth, source.PixelHeight, DrawingPixelFormat.Format32bppPArgb);
        var rect = new DrawingRectangle(0, 0, bitmap.Width, bitmap.Height);
        var data = bitmap.LockBits(rect, ImageLockMode.WriteOnly, DrawingPixelFormat.Format32bppPArgb);
        try
        {
            source.CopyPixels(Int32Rect.Empty, data.Scan0, data.Stride * data.Height, data.Stride);
        }
        finally
        {
            bitmap.UnlockBits(data);
        }

        return bitmap;
    }

    public static BitmapSource? RenderWpf(string id, DrawingColor color, int size, bool active = false)
    {
        var key = $"{id}|{active}|{color.ToArgb()}|{size}";
        if (WpfCache.Count >= WpfCacheLimit && !WpfCache.ContainsKey(key))
            WpfCache.Clear();

        return WpfCache.GetOrAdd(key, _ => RenderWpfUncached(id, color, size, active));
    }

    /// <summary>For showing in a window: sharp at any size and on any screen.</summary>
    public static ImageSource? GetImage(string id, DrawingColor color, bool active = false)
    {
        if (CreateDrawing(id, color, active) is not { } drawing)
            return null;

        // Keeps the margin of the icon, which an image of only its outline would lose.
        var group = new DrawingGroup();
        group.Children.Add(new GeometryDrawing(MediaBrushes.Transparent, null, new RectangleGeometry(new MediaRect(0, 0, ViewBoxSize, ViewBoxSize))));
        group.Children.Add(drawing);
        var image = new DrawingImage(group);
        image.Freeze();
        return image;
    }

    private static GeometryDrawing? CreateDrawing(string id, DrawingColor color, bool active)
    {
        if (!FluentIconData.Icons.TryGetValue(id, out var icon))
            return null;

        var pathData = active ? icon.Filled : icon.Regular;
        if (string.IsNullOrWhiteSpace(pathData) || GeometryCache.GetOrAdd($"{id}|{active}", _ => ParseGeometry(pathData)) is not { } geometry)
            return null;

        var brush = new SolidColorBrush(MediaColor.FromArgb(color.A, color.R, color.G, color.B));
        brush.Freeze();
        return new GeometryDrawing(brush, null, geometry);
    }

    private static BitmapSource? RenderWpfUncached(string id, DrawingColor color, int size, bool active)
    {
        if (CreateDrawing(id, color, active) is not { } drawing)
            return null;

        // The icons have their own margin, and are drawn for this grid: an extra margin takes their lines off the pixels.
        var group = new DrawingGroup { Transform = new ScaleTransform((double)size / ViewBoxSize, (double)size / ViewBoxSize) };
        group.Children.Add(drawing);
        group.Freeze();

        var visual = new DrawingVisual();
        using (var dc = visual.RenderOpen())
        {
            dc.DrawRectangle(MediaBrushes.Transparent, null, new MediaRect(0, 0, size, size));
            dc.DrawDrawing(group);
        }

        var bitmap = new RenderTargetBitmap(size, size, 96, 96, PixelFormats.Pbgra32);
        bitmap.Render(visual);
        bitmap.Freeze();
        return bitmap;
    }

    /// <summary>The icon's vector outline in a 20x20 box (regular weight), for crisp WPF display at any size.</summary>
    public static Geometry? GetGeometry(string id)
    {
        if (!FluentIconData.Icons.TryGetValue(id, out var icon) || string.IsNullOrWhiteSpace(icon.Regular))
            return null;

        return GeometryCache.GetOrAdd($"{id}|False", _ => ParseGeometry(icon.Regular));
    }

    private static Geometry? ParseGeometry(string pathData)
    {
        try
        {
            var geometry = Geometry.Parse(pathData);
            geometry.Freeze();
            return geometry;
        }
        catch
        {
            return null;
        }
    }
}
