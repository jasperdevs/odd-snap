using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using DrawingPixelFormat = System.Drawing.Imaging.PixelFormat;
using System.Windows.Media;
using System.Windows.Media.Imaging;

namespace OddSnap.Helpers;

internal static class BitmapPerf
{
    public static Bitmap LoadDetached(string path)
    {
        using var stream = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete);
        if (Services.WebpCodec.IsWebp(path))
            return Services.WebpCodec.Read(stream);
        using var source = new Bitmap(stream);
        return new Bitmap(source);
    }

    public static Bitmap Clone32bppArgb(Bitmap source)
    {
        if (source.PixelFormat == DrawingPixelFormat.Format32bppArgb)
            return new Bitmap(source);

        var clone = new Bitmap(source.Width, source.Height, DrawingPixelFormat.Format32bppArgb);
        using var g = Graphics.FromImage(clone);
        g.DrawImage(source, new Rectangle(0, 0, source.Width, source.Height));
        return clone;
    }

    public static BitmapSource ToBitmapSource(Bitmap source)
    {
        Bitmap? ownedClone = null;
        var bitmap = source;
        if (source.PixelFormat != DrawingPixelFormat.Format32bppArgb)
        {
            ownedClone = Clone32bppArgb(source);
            bitmap = ownedClone;
        }

        var rect = new Rectangle(0, 0, bitmap.Width, bitmap.Height);
        var data = bitmap.LockBits(rect, ImageLockMode.ReadOnly, DrawingPixelFormat.Format32bppArgb);
        try
        {
            var src = BitmapSource.Create(
                bitmap.Width,
                bitmap.Height,
                96,
                96,
                PixelFormats.Bgra32,
                null,
                data.Scan0,
                data.Stride * bitmap.Height,
                data.Stride);
            src.Freeze();
            return src;
        }
        finally
        {
            bitmap.UnlockBits(data);
            ownedClone?.Dispose();
        }
    }

    /// <summary>
    /// For showing a picture much smaller than it is. Whole blocks of pixels become their average, which is still
    /// at least <paramref name="shown"/> in the direction that fills it.
    /// </summary>
    public static unsafe BitmapSource ToReducedBitmapSource(Bitmap source, Size shown)
    {
        int times = Math.Max(source.Width / shown.Width, source.Height / shown.Height);
        if (times < 2)
            return ToBitmapSource(source);

        // Halved again and again, like WPF does itself, or it would look different. Up to 256 the sums below fit in 32 bits.
        int block = Math.Min(256, (int)System.Numerics.BitOperations.RoundUpToPowerOf2((uint)times + 1) / 2);

        int width = (source.Width + block - 1) / block, height = (source.Height + block - 1) / block;
        var pixels = new byte[width * height * 4];
        var sums = new uint[width * 4];
        // Another format is converted while reading: a part at a time, never the whole picture. A multiple of every block size.
        int part = source.PixelFormat == DrawingPixelFormat.Format32bppArgb ? source.Height : 256;
        for (int top = 0; top < source.Height; top += part)
        {
            int bottom = Math.Min(source.Height, top + part);
            var data = source.LockBits(new Rectangle(0, top, source.Width, bottom - top), ImageLockMode.ReadOnly, DrawingPixelFormat.Format32bppArgb);
            try
            {
                for (int first = top; first < bottom; first += block)
                {
                    int rows = Math.Min(block, bottom - first);
                    Array.Clear(sums);
                    for (int row = first; row < first + rows; row++)
                        AddRow((byte*)data.Scan0 + (long)(row - top) * data.Stride, source.Width, block, sums);
                    WriteAverages(sums, source.Width, block, rows, pixels.AsSpan(first / block * width * 4, width * 4));
                }
            }
            finally
            {
                source.UnlockBits(data);
            }
        }

        var reduced = BitmapSource.Create(width, height, 96, 96, PixelFormats.Bgra32, null, pixels, width * 4);
        reduced.Freeze();
        return reduced;
    }

    // Runs once per capture: without this it would still be the slow, not yet optimized version.
    [System.Runtime.CompilerServices.MethodImpl(System.Runtime.CompilerServices.MethodImplOptions.AggressiveOptimization)]
    private static unsafe void AddRow(byte* from, int sourceWidth, int block, uint[] sums)
    {
        for (int x = 0, to = 0; x < sourceWidth; x += block, to += 4)
        {
            uint blue = 0, green = 0, red = 0, alpha = 0;
            for (byte* end = from + Math.Min(block, sourceWidth - x) * 4; from < end; from += 4)
            {
                // See-through pixels count for less, or their hidden color would show at the edges.
                uint a = from[3];
                blue += from[0] * a;
                green += from[1] * a;
                red += from[2] * a;
                alpha += a;
            }

            sums[to] += blue;
            sums[to + 1] += green;
            sums[to + 2] += red;
            sums[to + 3] += alpha;
        }
    }

    private static void WriteAverages(uint[] sums, int sourceWidth, int block, int rows, Span<byte> pixels)
    {
        for (int x = 0, to = 0; x < sourceWidth; x += block, to += 4)
        {
            uint alpha = sums[to + 3];
            if (alpha == 0)
                continue;

            uint count = (uint)(rows * Math.Min(block, sourceWidth - x));
            for (int channel = 0; channel < 3; channel++)
                pixels[to + channel] = (byte)(((ulong)sums[to + channel] + alpha / 2) / alpha);
            pixels[to + 3] = (byte)((alpha + count / 2) / count);
        }
    }
}
