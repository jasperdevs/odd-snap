using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.IO;
using OddSnap.Models;

namespace OddSnap.Services;

public static class CaptureOutputService
{
    internal static readonly ImageCodecInfo JpegEncoder =
        ImageCodecInfo.GetImageEncoders().First(e => e.MimeType == "image/jpeg");

    public static Bitmap PrepareBitmap(Bitmap source, int maxLongEdge)
    {
        if (maxLongEdge <= 0)
            return new Bitmap(source);

        int longest = Math.Max(source.Width, source.Height);
        if (longest <= maxLongEdge)
            return new Bitmap(source);

        double scale = maxLongEdge / (double)longest;
        int width = Math.Max(1, (int)Math.Round(source.Width * scale));
        int height = Math.Max(1, (int)Math.Round(source.Height * scale));
        var resized = new Bitmap(width, height, PixelFormat.Format32bppArgb);

        using var graphics = Graphics.FromImage(resized);
        graphics.CompositingMode = CompositingMode.SourceCopy;
        graphics.CompositingQuality = CompositingQuality.HighQuality;
        graphics.InterpolationMode = InterpolationMode.HighQualityBicubic;
        graphics.PixelOffsetMode = PixelOffsetMode.HighQuality;
        graphics.SmoothingMode = SmoothingMode.HighQuality;
        graphics.DrawImage(source, new Rectangle(0, 0, width, height));
        return resized;
    }

    public static string GetExtension(CaptureImageFormat format) => format switch
    {
        CaptureImageFormat.Jpeg => "jpg",
        CaptureImageFormat.Bmp => "bmp",
        CaptureImageFormat.Webp => "webp",
        _ => "png"
    };

    /// <summary>
    /// What a new capture is saved as. WebP needs a part that is downloaded when it is chosen. Until that is there, and
    /// without internet, captures are saved as PNG, so that none is lost.
    /// </summary>
    public static CaptureImageFormat ForNewCapture(CaptureImageFormat chosen)
    {
        if (chosen != CaptureImageFormat.Webp || WebpCodec.IsReady)
            return chosen;
        NativePart.PictureLibrary.Prepare();
        return CaptureImageFormat.Png;
    }

    /// <summary>The same for a picture of this size: a long scrolling capture does not fit in a WebP file.</summary>
    public static CaptureImageFormat ForNewCapture(CaptureImageFormat chosen, Size size)
    {
        chosen = ForNewCapture(chosen);
        return chosen == CaptureImageFormat.Webp && !WebpCodec.CanHold(size) ? CaptureImageFormat.Png : chosen;
    }

    /// <summary>Whether a file can be written again in its own format.</summary>
    public static bool CanReplace(string path) => FormatOf(path) is not null;

    public static CaptureImageFormat? FormatOf(string path) => Path.GetExtension(path).ToLowerInvariant() switch
    {
        ".png" => CaptureImageFormat.Png,
        ".jpg" or ".jpeg" => CaptureImageFormat.Jpeg,
        ".bmp" => CaptureImageFormat.Bmp,
        ".webp" => CaptureImageFormat.Webp,
        _ => null
    };

    /// <summary>The file types that can be opened as a picture.</summary>
    public static readonly string[] PictureExtensions = [".png", ".jpg", ".jpeg", ".bmp", ".webp", ".gif"];

    public static bool IsPicture(string path) => PictureExtensions.Contains(Path.GetExtension(path), StringComparer.OrdinalIgnoreCase);

    /// <summary>The file types a picture can be saved as, for a save window. <see cref="FormatOf"/> tells which was chosen.</summary>
    public const string SaveFilter = "PNG|*.png|JPEG|*.jpg;*.jpeg|WebP|*.webp|BMP|*.bmp";

    public static void SaveBitmap(Bitmap bitmap, string filePath, CaptureImageFormat format, int jpegQuality)
    {
        var dir = Path.GetDirectoryName(filePath);
        if (!string.IsNullOrEmpty(dir))
            Directory.CreateDirectory(dir);

        switch (format)
        {
            case CaptureImageFormat.Jpeg:
                {
                    using var parameters = new EncoderParameters(1);
                    parameters.Param[0] = new EncoderParameter(Encoder.Quality, (long)Math.Clamp(jpegQuality, 1, 100));
                    SaveWithAtomicWrite(bitmap, filePath, (bmp, path) => bmp.Save(path, JpegEncoder, parameters));
                    break;
                }
            case CaptureImageFormat.Bmp:
                SaveWithAtomicWrite(bitmap, filePath, (bmp, path) => bmp.Save(path, ImageFormat.Bmp));
                break;
            case CaptureImageFormat.Webp:
                SaveWithAtomicWrite(bitmap, filePath, (bmp, path) =>
                {
                    using var file = new FileStream(path, FileMode.Create, FileAccess.Write);
                    WebpCodec.Write(bmp, file);
                });
                break;
            default:
                SaveWithAtomicWrite(bitmap, filePath, SavePngCore);
                break;
        }
    }

    public static void WritePng(Bitmap bitmap, Stream stream) => PngCodec.Write(bitmap, stream);

    /// <summary>Saves <paramref name="bitmap"/> as a PNG file and returns its bytes, so the clipboard needs no second one.</summary>
    public static ArraySegment<byte> SavePng(Bitmap bitmap, string filePath)
    {
        var dir = Path.GetDirectoryName(filePath);
        if (!string.IsNullOrEmpty(dir))
            Directory.CreateDirectory(dir);

        using var stream = new MemoryStream();
        PngCodec.Write(bitmap, stream);
        var png = stream.TryGetBuffer(out var buffer) ? buffer : new ArraySegment<byte>(stream.ToArray());
        SaveWithAtomicWrite(bitmap, filePath, (_, path) =>
        {
            using var file = new FileStream(path, FileMode.Create, FileAccess.Write, FileShare.None, 1 << 16);
            file.Write(png);
        });
        return png;
    }

    public static string SaveBitmapToTempPng(Bitmap bitmap, string fileNamePrefix)
    {
        var tempPath = Path.Combine(Path.GetTempPath(), $"{fileNamePrefix}_{Guid.NewGuid():N}.png");
        try
        {
            SavePngCore(bitmap, tempPath);
            return tempPath;
        }
        catch
        {
            TryDeleteTemporaryFile(tempPath, "failed temp PNG save");
            throw;
        }
    }

    /// <summary>JPEG and BMP show see-through pixels as black, so they become white first.</summary>
    public static void FillSeeThrough(Bitmap bitmap)
    {
        using var copy = new Bitmap(bitmap);
        using var g = Graphics.FromImage(bitmap);
        g.Clear(Color.White);
        g.DrawImage(copy, new Rectangle(0, 0, bitmap.Width, bitmap.Height));
    }

    private static void SaveWithAtomicWrite(Bitmap bitmap, string filePath, Action<Bitmap, string> saveAction)
    {
        var tmpPath = filePath + ".tmp";
        try
        {
            saveAction(bitmap, tmpPath);
            File.Move(tmpPath, filePath, overwrite: true);
        }
        catch (Exception) when (File.Exists(tmpPath))
        {
            TryDeleteTemporaryFile(tmpPath, "atomic write");
            // Writing over a file and failing again would leave neither the old picture nor the new one.
            if (File.Exists(filePath))
                throw;
            saveAction(bitmap, filePath);
        }
    }

    private static void TryDeleteTemporaryFile(string path, string context)
    {
        try
        {
            if (File.Exists(path))
                File.Delete(path);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning(
                "capture.output.cleanup",
                $"Failed to delete {context} temporary file {Path.GetFileName(path)}: {ex.Message}",
                ex);
        }
    }

    private static void SavePngCore(Bitmap bitmap, string filePath)
    {
        using var file = new FileStream(filePath, FileMode.Create, FileAccess.Write, FileShare.None, 1 << 16);
        PngCodec.Write(bitmap, file);
    }
}
