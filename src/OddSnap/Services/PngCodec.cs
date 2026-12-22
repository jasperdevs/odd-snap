using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using SkiaSharp;

namespace OddSnap.Services;

/// <summary>
/// Writes PNG pictures two to three times as fast as Windows' own drawing code, which every copy and preview of a
/// screenshot waits for. Nothing is lost: it is the same picture, only packed differently.
/// </summary>
internal static class PngCodec
{
    private const int SignatureAndHeaderLength = 8 + 25;

    /// <summary>What Windows writes too: ordinary screen colors (sRGB, gAMA), and 96 pixels to the inch (pHYs), so
    /// that a program that goes by it pastes the picture at the same size as before.</summary>
    private static readonly byte[] ColorAndSize = Convert.FromHexString(
        "0000000173524742" + "00AECE1CE9" +
        "0000000467414D41" + "0000B18F0BFC6105" +
        "0000000970485973" + "00000EC400000EC401952B0E1B");

    public static void Write(Bitmap bitmap, Stream output)
    {
        var data = bitmap.LockBits(new Rectangle(0, 0, bitmap.Width, bitmap.Height), ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
        try
        {
            var (seeThrough, flat) = Inspect(data);
            var info = new SKImageInfo(data.Width, data.Height, SKColorType.Bgra8888, seeThrough ? SKAlphaType.Unpremul : SKAlphaType.Opaque);
            // Windows and text pack best as they are; for photos, video and games, the difference between
            // neighboring pixels packs to half the size, in half the time.
            var options = flat
                ? new SKPngEncoderOptions(SKPngEncoderFilterFlags.None, 3)
                : new SKPngEncoderOptions(SKPngEncoderFilterFlags.Sub, 1);
            using var pixels = new SKPixmap(info, data.Scan0, data.Stride);
            using var file = pixels.Encode(options)
                ?? throw new InvalidOperationException("The picture could not be written as PNG.");

            var png = file.AsSpan();
            output.Write(png[..SignatureAndHeaderLength]);
            output.Write(ColorAndSize);
            output.Write(png[SignatureAndHeaderLength..]);
        }
        finally
        {
            bitmap.UnlockBits(data);
        }
    }

    /// <summary>Whether any pixel is see-through, and whether most pixels are the same as the one next to them.</summary>
    private static unsafe (bool SeeThrough, bool Flat) Inspect(BitmapData data)
    {
        const uint opaque = 0xFF000000;
        bool seeThrough = false;
        long same = 0, compared = 0;
        for (int y = 0; y < data.Height; y++)
        {
            var row = new ReadOnlySpan<uint>((byte*)data.Scan0 + (long)y * data.Stride, data.Width);
            if (!seeThrough)
            {
                uint all = opaque;
                foreach (var pixel in row)
                    all &= pixel;
                seeThrough = all != opaque;
            }

            if (y % 16 != 0)
                continue;
            for (int x = 1; x < row.Length; x++)
                if (row[x] == row[x - 1])
                    same++;
            compared += row.Length - 1;
        }

        return (seeThrough, same * 2 >= compared);
    }
}
