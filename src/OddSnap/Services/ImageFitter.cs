using System.Drawing;
using System.Drawing.Imaging;
using System.IO;

namespace OddSnap.Services;

/// <summary>Makes a picture small enough for a limit, giving up as little as possible.</summary>
internal static class ImageFitter
{
    private static readonly int[] Qualities = [92, 85, 78, 70];

    /// <summary>First as it is, then as a JPEG, then with fewer pixels.</summary>
    /// <returns>The file and its extension.</returns>
    public static (byte[] File, string Extension) Fit(Bitmap picture, long maxBytes)
    {
        using var png = new MemoryStream();
        CaptureOutputService.WritePng(picture, png);
        if (png.Length <= maxBytes)
            return (png.ToArray(), ".png");

        using var solid = OnWhite(picture);
        for (double scale = 1; ; scale *= 0.8)
        {
            using var smaller = scale == 1 ? null : CaptureOutputService.PrepareBitmap(solid, Math.Max(1, (int)Math.Round(Math.Max(solid.Width, solid.Height) * scale)));
            foreach (int quality in Qualities)
            {
                byte[] file = ToJpeg(smaller ?? solid, quality);
                if (file.Length <= maxBytes || Math.Max(solid.Width, solid.Height) * scale < 32)
                    return (file, ".jpg");
            }
        }
    }

    /// <summary>JPEG can't be see-through.</summary>
    private static Bitmap OnWhite(Bitmap picture)
    {
        var solid = new Bitmap(picture.Width, picture.Height, PixelFormat.Format24bppRgb);
        using var g = Graphics.FromImage(solid);
        g.Clear(Color.White);
        g.DrawImage(picture, new Rectangle(Point.Empty, picture.Size));
        return solid;
    }

    private static byte[] ToJpeg(Bitmap picture, int quality)
    {
        using var stream = new MemoryStream();
        using var parameters = new EncoderParameters(1);
        parameters.Param[0] = new EncoderParameter(Encoder.Quality, (long)quality);
        picture.Save(stream, ImageCodecInfo.GetImageEncoders().First(encoder => encoder.MimeType == "image/jpeg"), parameters);
        return stream.ToArray();
    }
}
