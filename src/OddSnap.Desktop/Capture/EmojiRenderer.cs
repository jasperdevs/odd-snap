using System.Drawing.Text;

namespace OddSnap.Capture;

/// <summary>Draws color emoji with the font the system has for them.</summary>
public sealed class EmojiRenderer : IDisposable
{
    private const int MaxCacheSize = 512;
    private readonly Dictionary<(string Emoji, int Size), Bitmap> _cache = [];

    public Bitmap GetEmoji(string emoji, float size)
    {
        if (TryGetCachedEmoji(emoji, size, out var cached))
            return cached;
        if (_cache.Count >= MaxCacheSize)
            Clear();

        // As large as the Windows version makes it, so that the same drawing looks the same.
        int side = (int)(size * 1.4f) + 4;
        var picture = new Bitmap(side, side, System.Drawing.Imaging.PixelFormat.Format32bppPArgb);
        using (var graphics = Graphics.FromImage(picture))
        using (var font = new Font("Segoe UI Emoji", size, GraphicsUnit.Pixel))
        using (var format = new StringFormat(StringFormat.GenericTypographic))
        {
            graphics.TextRenderingHint = TextRenderingHint.AntiAlias;
            var measured = graphics.MeasureString(emoji, font, PointF.Empty, format);
            // Other fonts are wider than Windows' one, which takes 1.37 times its size.
            float fit = Math.Min(1, size * 1.37f / Math.Max(1, measured.Width));
            graphics.ScaleTransform(fit, fit);
            graphics.DrawString(emoji, font, Brushes.White, 0, (side / fit - measured.Height) / 2, format);
        }

        _cache[(emoji, (int)MathF.Round(size * 10))] = picture;
        return picture;
    }

    public bool TryGetCachedEmoji(string emoji, float size, out Bitmap bitmap) => _cache.TryGetValue((emoji, (int)MathF.Round(size * 10)), out bitmap!);

    private void Clear()
    {
        foreach (var picture in _cache.Values)
            picture.Dispose();
        _cache.Clear();
    }

    public void Dispose() => Clear();
}
