using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using System.Windows.Media.Imaging;
using SkiaSharp;

namespace OddSnap.Services;

internal static partial class WebpCodec
{
    /// <summary>Whether a picture can be written right away, or the part that does it first has to be downloaded.</summary>
    public static bool IsReady => NativePart.PictureLibrary.IsReady;

    /// <summary>Most PCs can read WebP by now, but not all. Null when this one can't.</summary>
    private static Bitmap? ReadWithWindows(Stream input)
    {
        try
        {
            var picture = new FormatConvertedBitmap(
                BitmapDecoder.Create(input, BitmapCreateOptions.PreservePixelFormat | BitmapCreateOptions.IgnoreColorProfile, BitmapCacheOption.OnLoad).Frames[0],
                System.Windows.Media.PixelFormats.Bgra32, null, 0);
            var bitmap = new Bitmap(picture.PixelWidth, picture.PixelHeight, PixelFormat.Format32bppArgb);
            var data = bitmap.LockBits(new Rectangle(0, 0, bitmap.Width, bitmap.Height), ImageLockMode.WriteOnly, PixelFormat.Format32bppArgb);
            try { picture.CopyPixels(System.Windows.Int32Rect.Empty, data.Scan0, data.Stride * data.Height, data.Stride); }
            finally { bitmap.UnlockBits(data); }
            return bitmap;
        }
        catch (Exception ex) when (ex is NotSupportedException or IOException or ArgumentException or System.Runtime.InteropServices.COMException or OverflowException)
        {
            input.Position = 0;
            return null;
        }
    }
}
