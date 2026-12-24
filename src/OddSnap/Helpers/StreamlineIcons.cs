using System.Collections.Concurrent;
using System.Drawing;
using DrawingColor = System.Drawing.Color;
using DrawingGraphics = System.Drawing.Graphics;
using DrawingPixelFormat = System.Drawing.Imaging.PixelFormat;
using DrawingRectangle = System.Drawing.Rectangle;

namespace OddSnap.Helpers;

/// <summary>
/// Shared icon facade backed by Microsoft Fluent UI System Icons SVG path data.
/// Normal state uses Regular; active/hover/selected uses Filled.
/// </summary>
public static partial class StreamlineIcons
{
    private const int ViewBoxSize = 20;
    private const int GdiBitmapCacheLimit = 256;
    private static readonly ConcurrentDictionary<string, Bitmap> GdiBitmapCache = new();
    private static readonly object GdiBitmapCacheLock = new();

    public static void Preload()
    {
        _ = FluentIconData.Icons.Count;
    }

    public static Bitmap? GetIcon(string id, bool active = false)
        => RenderBitmap(id, DrawingColor.White, 32, active);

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
}
