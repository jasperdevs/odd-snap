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

/// <summary>
/// Shared icon facade backed by Microsoft Fluent UI System Icons SVG path data.
/// Normal state uses Regular; active/hover/selected uses Filled.
/// </summary>
public static partial class StreamlineIcons
{
    private const int ViewBoxSize = 20;
    private const int WpfCacheLimit = 384;
    private const int GdiBitmapCacheLimit = 256;
    private static readonly ConcurrentDictionary<string, BitmapSource?> WpfCache = new();
    private static readonly ConcurrentDictionary<string, Geometry?> GeometryCache = new();
    private static readonly ConcurrentDictionary<string, Bitmap> GdiBitmapCache = new();
    private static readonly object GdiBitmapCacheLock = new();

    public static void Preload()
    {
        _ = FluentIconData.Icons.Count;
    }

    public static Bitmap? GetIcon(string id, bool active = false)
        => RenderBitmap(id, DrawingColor.White, 32, active);

    public static Bitmap? RenderBitmap(string id, DrawingColor color, int size, bool active = false)
    {
        Bitmap? drawn = null;
        DrawWithoutWpf(id, color, size, active, ref drawn);
        if (drawn is not null)
            return drawn;

        var source = RenderWpf(id, color, size, active);
        return source is null ? null : CreateGdiBitmap(source);
    }

    static partial void DrawWithoutWpf(string id, DrawingColor color, int size, bool active, ref Bitmap? drawn);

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

    private static Bitmap? GetCachedGdiBitmap(string id, DrawingColor color, int size, bool active)
    {
        var key = $"{id}|{active}|{color.ToArgb()}|{size}";
        if (GdiBitmapCache.TryGetValue(key, out var cached))
            return cached;

        var fresh = RenderBitmap(id, color, size, active);
        if (fresh is null)
            return null;

        if (GdiBitmapCache.Count >= GdiBitmapCacheLimit)
        {
            // Bounded cache: drop everything when full. Icons re-render lazily.
            foreach (var entry in GdiBitmapCache)
            {
                if (GdiBitmapCache.TryRemove(entry.Key, out var removed))
                    removed.Dispose();
            }
        }

        if (GdiBitmapCache.TryAdd(key, fresh))
            return fresh;

        // Lost the add race: dispose ours and return whatever the cache holds.
        fresh.Dispose();
        return GdiBitmapCache.TryGetValue(key, out var winner) ? winner : null;
    }

    public static bool HasIcon(string id) => FluentIconData.Icons.ContainsKey(id);

    public static void DrawIcon(DrawingGraphics g, string id, RectangleF bounds, DrawingColor color, float iconInset = 7f, bool active = false)
    {
        int size = Math.Max(1, (int)Math.Round(Math.Min(bounds.Width, bounds.Height) - iconInset * 2f));
        // Eviction must not dispose an icon while another UI thread is drawing it.
        lock (GdiBitmapCacheLock)
        {
            var bitmap = GetCachedGdiBitmap(id, color, size, active);
            if (bitmap is null)
                return;

            // On whole pixels and at its own size, or it would be blurred by being resampled.
            var dest = new DrawingRectangle(
                (int)Math.Round(bounds.X + (bounds.Width - size) / 2f),
                (int)Math.Round(bounds.Y + (bounds.Height - size) / 2f),
                size,
                size);
            var offset = g.PixelOffsetMode;
            g.InterpolationMode = System.Drawing.Drawing2D.InterpolationMode.HighQualityBicubic;
            g.PixelOffsetMode = System.Drawing.Drawing2D.PixelOffsetMode.HighQuality;
            g.DrawImage(bitmap, dest);
            g.PixelOffsetMode = offset;
        }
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
        if (CreateDrawing(id, color, active, forWindow: true) is not { } drawing)
            return null;

        // Keeps the margin of the icon, which an image of only its outline would lose.
        var group = new DrawingGroup();
        group.Children.Add(new GeometryDrawing(MediaBrushes.Transparent, null, new RectangleGeometry(new MediaRect(0, 0, ViewBoxSize, ViewBoxSize))));
        group.Children.Add(drawing);
        var image = new DrawingImage(group);
        image.Freeze();
        return image;
    }

    /// <summary>The icon that the system has for this itself, if it has one.</summary>
    static partial void FindInSystem(string id, bool active, SolidColorBrush brush, bool forWindow, ref Drawing? drawing);

    private static Drawing? CreateDrawing(string id, DrawingColor color, bool active, bool forWindow)
    {
        if (!FluentIconData.Icons.ContainsKey(id))
            return null;

        var brush = new SolidColorBrush(MediaColor.FromArgb(color.A, color.R, color.G, color.B));
        brush.Freeze();
        Drawing? own = null;
        FindInSystem(id, active, brush, forWindow, ref own);
        if (own is not null)
            return own;

        return GetOutline(id, active) is { } geometry ? new GeometryDrawing(brush, null, geometry) : null;
    }

    private static BitmapSource? RenderWpfUncached(string id, DrawingColor color, int size, bool active)
    {
        if (CreateDrawing(id, color, active, forWindow: false) is not { } drawing)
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
    public static Geometry? GetGeometry(string id) => GetOutline(id, active: false);

    private static Geometry? GetOutline(string id, bool active)
    {
        if (!FluentIconData.Icons.TryGetValue(id, out var icon) || (active ? icon.Filled : icon.Regular) is not { } pathData || string.IsNullOrWhiteSpace(pathData))
            return null;

        return GeometryCache.GetOrAdd($"{id}|{active}", _ => ParseGeometry(pathData));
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
