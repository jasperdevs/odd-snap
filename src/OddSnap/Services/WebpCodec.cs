using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using SkiaSharp;

namespace OddSnap.Services;

/// <summary>
/// Reads and writes WebP pictures, which Windows' own drawing code can't. They are written without losing
/// anything, like a PNG, and come out smaller.
/// </summary>
internal static partial class WebpCodec
{
    /// <summary>The format has no room for longer pictures.</summary>
    public static bool CanHold(Size size) => Math.Max(size.Width, size.Height) <= 16_383;

    public static bool IsWebp(string path) => Path.GetExtension(path).Equals(".webp", StringComparison.OrdinalIgnoreCase);

    public static void Write(Bitmap bitmap, Stream output)
    {
        NativePart.PictureLibrary.Ensure();
        var data = bitmap.LockBits(new Rectangle(0, 0, bitmap.Width, bitmap.Height), ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
        try
        {
            using var pixels = new SKPixmap(Describe(bitmap.Width, bitmap.Height), data.Scan0, data.Stride);
            // The number is how hard it tries to make the file small, not how much it gives up.
            using var file = pixels.Encode(new SKWebpEncoderOptions(SKWebpEncoderCompression.Lossless, 75f))
                ?? throw new InvalidOperationException("The picture could not be written as WebP.");
            file.SaveTo(output);
        }
        finally
        {
            bitmap.UnlockBits(data);
        }
    }

    public static Bitmap Read(Stream input)
    {
        if (!IsReady && ReadWithWindows(input) is { } read)
            return read;
        NativePart.PictureLibrary.Ensure();
        using var codec = SKCodec.Create(input) ?? throw new InvalidDataException("The file is not a picture OddSnap can read.");
        var bitmap = new Bitmap(codec.Info.Width, codec.Info.Height, PixelFormat.Format32bppArgb);
        try
        {
            var data = bitmap.LockBits(new Rectangle(0, 0, bitmap.Width, bitmap.Height), ImageLockMode.WriteOnly, PixelFormat.Format32bppArgb);
            try
            {
                var result = codec.GetPixels(Describe(bitmap.Width, bitmap.Height), data.Scan0);
                if (result is not (SKCodecResult.Success or SKCodecResult.IncompleteInput))
                    throw new InvalidDataException($"The picture could not be read ({result}).");
            }
            finally
            {
                bitmap.UnlockBits(data);
            }

            return bitmap;
        }
        catch
        {
            bitmap.Dispose();
            throw;
        }
    }

    /// <summary>The same pixels as a <see cref="Bitmap"/> has: blue first, and colors as they are under what is see-through.</summary>
    private static SKImageInfo Describe(int width, int height) => new(width, height, SKColorType.Bgra8888, SKAlphaType.Unpremul);
}
