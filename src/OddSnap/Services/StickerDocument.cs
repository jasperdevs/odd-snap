using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.IO;
using System.IO.Compression;
using System.Runtime.InteropServices;
using System.Text.Json;

namespace OddSnap.Services;

/// <summary>A sticker and the picture it was cut from, so parts can be brought back or erased with a brush.</summary>
/// <remarks>Kept next to the drawings of screenshots, on this PC only.</remarks>
internal sealed class StickerDocument
{
    // The same name and property as for drawings, so cleaning up treats both alike.
    private const string Index = "drawing.json", SourceName = "source.png", CutoutName = "cutout.png", MaskName = "mask";

    private readonly byte[] _source;
    private readonly byte[] _cutout;
    private readonly byte[] _mask;

    public int Width { get; }
    public int Height { get; }

    /// <summary>False for stickers from before this was kept: those can only be erased, not extended.</summary>
    public bool HasSource { get; }
    public bool Outline { get; set; }
    public bool Shadow { get; set; }

    private sealed record Stored(bool Outline, bool Shadow, string? SavedAs);

    private StickerDocument(Size size, byte[] source, byte[] cutout, byte[] mask, bool hasSource)
    {
        (Width, Height) = (size.Width, size.Height);
        (_source, _cutout, _mask, HasSource) = (source, cutout, mask, hasSource);
    }

    /// <summary>Copies what it needs. Null when the sticker is not the same view as the picture.</summary>
    public static StickerDocument? Create(Bitmap picture, Bitmap cutout, bool outline, bool shadow)
    {
        // Online services may send it back smaller.
        double shape = (double)picture.Width / picture.Height, other = (double)cutout.Width / cutout.Height;
        if (Math.Abs(shape / other - 1) > 0.02)
            return null;
        var pixels = ReadPixels(cutout, picture.Size);
        return new StickerDocument(picture.Size, ReadPixels(picture, picture.Size), pixels, AlphaOf(pixels), hasSource: true) { Outline = outline, Shadow = shadow };
    }

    /// <summary>For a sticker without its picture. Its outline or shadow is part of it by now.</summary>
    public static StickerDocument FromSticker(Bitmap sticker)
    {
        var pixels = ReadPixels(sticker, sticker.Size);
        return new StickerDocument(sticker.Size, pixels, pixels, AlphaOf(pixels), hasSource: false);
    }

    /// <summary>How much of a pixel is there, from 0 to 255.</summary>
    public byte this[int x, int y] => _mask[y * Width + x];

    /// <summary>One dab of a round brush with a soft edge.</summary>
    /// <returns>What may have changed.</returns>
    public Rectangle Dab(PointF at, float radius, bool bringBack)
    {
        var area = Rectangle.Intersect(new Rectangle(0, 0, Width, Height), Rectangle.FromLTRB((int)Math.Floor(at.X - radius), (int)Math.Floor(at.Y - radius), (int)Math.Ceiling(at.X + radius) + 1, (int)Math.Ceiling(at.Y + radius) + 1));
        float soft = Math.Max(1f, radius * 0.18f);
        for (int y = area.Top; y < area.Bottom; y++)
        {
            for (int x = area.Left; x < area.Right; x++)
            {
                float dx = x + 0.5f - at.X, dy = y + 0.5f - at.Y, inside = (radius - MathF.Sqrt(dx * dx + dy * dy)) / soft;
                if (inside <= 0)
                    continue;
                int i = y * Width + x, strength = (int)(Math.Min(1f, inside) * 255);
                _mask[i] = bringBack
                    ? Math.Max(_mask[i], (byte)(HasSource ? strength : Math.Min(strength, _cutout[i * 4 + 3])))
                    : Math.Min(_mask[i], (byte)(255 - strength));
            }
        }

        return area;
    }

    /// <summary>A line of dabs, close enough together to look like one stroke.</summary>
    public Rectangle Stroke(PointF from, PointF to, float radius, bool bringBack)
    {
        float dx = to.X - from.X, dy = to.Y - from.Y, length = MathF.Sqrt(dx * dx + dy * dy);
        int steps = Math.Max(1, (int)Math.Ceiling(length / Math.Max(1f, radius * 0.25f)));
        var changed = Rectangle.Empty;
        for (int i = 0; i <= steps; i++)
        {
            var area = Dab(new PointF(from.X + dx * i / steps, from.Y + dy * i / steps), radius, bringBack);
            if (!area.IsEmpty)
                changed = changed.IsEmpty ? area : Rectangle.Union(changed, area);
        }

        return changed;
    }

    public byte[] CopyMask() => (byte[])_mask.Clone();

    public void RestoreMask(byte[] mask) => mask.CopyTo(_mask, 0);

    /// <summary>The subject as blue, green, red and alpha, multiplied by the alpha or not.</summary>
    public byte[] ReadResult(Rectangle area, bool premultiplied)
    {
        var result = new byte[area.Width * area.Height * 4];
        for (int y = 0; y < area.Height; y++)
        {
            for (int x = 0; x < area.Width; x++)
            {
                int from = (area.Y + y) * Width + area.X + x, to = (y * area.Width + x) * 4;
                int alpha = _mask[from];
                // The cutout has clean edges without the old background in them. Whatever was brought back comes from the picture.
                var pixels = alpha > _cutout[from * 4 + 3] ? _source : _cutout;
                for (int channel = 0; channel < 3; channel++)
                    result[to + channel] = premultiplied ? (byte)((pixels[from * 4 + channel] * alpha + 127) / 255) : pixels[from * 4 + channel];
                result[to + 3] = (byte)alpha;
            }
        }

        return result;
    }

    /// <summary>The picture it was cut from.</summary>
    public byte[] Source => _source;

    /// <summary>The finished sticker.</summary>
    public Bitmap Render()
    {
        using var subject = ToBitmap(ReadResult(new Rectangle(0, 0, Width, Height), premultiplied: false), new Size(Width, Height));
        return LocalStickerEngineService.ApplyPresentationEffects(subject, Outline, Shadow);
    }

    public void Write(Stream stream, string? savedAs)
    {
        using var archive = new ZipArchive(stream, ZipArchiveMode.Create, leaveOpen: true);
        var size = new Size(Width, Height);
        if (HasSource)
            AddPicture(archive, SourceName, _source, size);
        AddPicture(archive, CutoutName, _cutout, size);
        using (var mask = archive.CreateEntry(MaskName, CompressionLevel.Fastest).Open())
            mask.Write(_mask);
        using var index = archive.CreateEntry(Index).Open();
        JsonSerializer.Serialize(index, new Stored(Outline, Shadow, savedAs));
    }

    public static StickerDocument Read(Stream stream)
    {
        using var archive = new ZipArchive(stream, ZipArchiveMode.Read, leaveOpen: true);
        Stored stored;
        using (var index = Open(archive, Index))
            stored = JsonSerializer.Deserialize<Stored>(index) ?? throw new InvalidDataException("The sticker is empty.");
        var (cutout, size) = ReadPicture(archive, CutoutName);
        bool hasSource = archive.GetEntry(SourceName) is not null;
        var source = cutout;
        if (hasSource)
        {
            (source, var other) = ReadPicture(archive, SourceName);
            if (other != size)
                throw new InvalidDataException("The sticker does not fit its picture.");
        }

        var mask = new byte[size.Width * size.Height];
        using (var content = Open(archive, MaskName))
            content.ReadExactly(mask);
        return new StickerDocument(size, source, cutout, mask, hasSource) { Outline = stored.Outline, Shadow = stored.Shadow };
    }

    private static Stream Open(ZipArchive archive, string name) => (archive.GetEntry(name) ?? throw new InvalidDataException($"{name} is missing.")).Open();

    private static void AddPicture(ZipArchive archive, string name, byte[] pixels, Size size)
    {
        using var picture = ToBitmap(pixels, size);
        using var memory = new MemoryStream();
        picture.Save(memory, ImageFormat.Png);
        using var entry = archive.CreateEntry(name, CompressionLevel.NoCompression).Open();
        memory.WriteTo(entry);
    }

    private static (byte[] Pixels, Size Size) ReadPicture(ZipArchive archive, string name)
    {
        using var content = Open(archive, name);
        using var memory = new MemoryStream();
        content.CopyTo(memory);
        memory.Position = 0;
        using var picture = new Bitmap(memory);
        return (ReadPixels(picture, picture.Size), picture.Size);
    }

    private static byte[] AlphaOf(byte[] pixels)
    {
        var alpha = new byte[pixels.Length / 4];
        for (int i = 0; i < alpha.Length; i++)
            alpha[i] = pixels[i * 4 + 3];
        return alpha;
    }

    private static byte[] ReadPixels(Bitmap picture, Size size)
    {
        Bitmap? scaled = null;
        if (picture.Size != size)
        {
            scaled = new Bitmap(size.Width, size.Height, PixelFormat.Format32bppArgb);
            using var g = Graphics.FromImage(scaled);
            g.InterpolationMode = InterpolationMode.HighQualityBicubic;
            g.PixelOffsetMode = PixelOffsetMode.Half;
            g.DrawImage(picture, new Rectangle(Point.Empty, size));
        }

        using (scaled)
        {
            var from = scaled ?? picture;
            var data = from.LockBits(new Rectangle(Point.Empty, size), ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
            try
            {
                var pixels = new byte[size.Width * size.Height * 4];
                for (int y = 0; y < size.Height; y++)
                    Marshal.Copy(data.Scan0 + y * data.Stride, pixels, y * size.Width * 4, size.Width * 4);
                return pixels;
            }
            finally
            {
                from.UnlockBits(data);
            }
        }
    }

    private static Bitmap ToBitmap(byte[] pixels, Size size)
    {
        var bitmap = new Bitmap(size.Width, size.Height, PixelFormat.Format32bppArgb);
        var data = bitmap.LockBits(new Rectangle(Point.Empty, size), ImageLockMode.WriteOnly, PixelFormat.Format32bppArgb);
        try
        {
            for (int y = 0; y < size.Height; y++)
                Marshal.Copy(pixels, y * size.Width * 4, data.Scan0 + y * data.Stride, size.Width * 4);
        }
        finally
        {
            bitmap.UnlockBits(data);
        }

        return bitmap;
    }
}
