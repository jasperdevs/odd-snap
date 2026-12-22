using System.Buffers.Binary;
using System.Collections.Specialized;
using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using OddSnap.Helpers;

namespace OddSnap.Services;

public static class ClipboardService
{
    private const long MaxPngClipboardPixels = 12_000_000;

    public sealed class ImageClipboardPayload
    {
        public ImageClipboardPayload(byte[] dibBytes, ArraySegment<byte>? pngBytes, string? filePath)
        {
            DibBytes = dibBytes;
            PngBytes = pngBytes;
            FilePath = filePath;
        }

        public byte[] DibBytes { get; }
        public ArraySegment<byte>? PngBytes { get; }
        public string? FilePath { get; }
    }

    public static void CopyToClipboard(Bitmap bitmap, string? filePath = null)
        => CopyPreparedImageToClipboard(PrepareImageClipboardPayload(bitmap, filePath));

    /// <param name="png">The picture already as a PNG, when there is one, so it is not made twice.</param>
    public static ImageClipboardPayload PrepareImageClipboardPayload(Bitmap bitmap, string? filePath = null, ArraySegment<byte>? png = null)
    {
        ArraySegment<byte>? pngBytes = null;
        if (ShouldIncludePngClipboardPayload(bitmap) && png is not null)
        {
            pngBytes = png;
        }
        else if (ShouldIncludePngClipboardPayload(bitmap))
        {
            using var pngStream = new MemoryStream();
            CaptureOutputService.WritePng(bitmap, pngStream);
            pngBytes = pngStream.TryGetBuffer(out var pngBuffer)
                ? pngBuffer
                : new ArraySegment<byte>(pngStream.ToArray());
        }

        var existingFilePath = !string.IsNullOrWhiteSpace(filePath) && File.Exists(filePath)
            ? filePath
            : null;

        return new ImageClipboardPayload(CreateDib(bitmap), pngBytes, existingFilePath);
    }

    public static void CopyPreparedImageToClipboard(ImageClipboardPayload payload)
        => SetClipboardWithRetry(CreateImageDataObject(payload));

    internal static System.Windows.Forms.DataObject CreateImageDataObject(ImageClipboardPayload payload)
    {
        var dataObject = new System.Windows.Forms.DataObject();

        // Not as DataFormats.Bitmap: for that, WinForms makes a second bitmap of the whole picture and never
        // frees it, so every copied screenshot stayed in memory until OddSnap was closed. Windows makes the other
        // bitmap formats from this one when a program asks for them.
        dataObject.SetData(System.Windows.Forms.DataFormats.Dib, false, new MemoryStream(payload.DibBytes, writable: false));

        if (payload.PngBytes is { } pngBytes && pngBytes.Array is not null && pngBytes.Count > 0)
        {
            dataObject.SetData(
                "PNG",
                false,
                new MemoryStream(pngBytes.Array, pngBytes.Offset, pngBytes.Count, writable: false, publiclyVisible: true));
        }

        if (!string.IsNullOrWhiteSpace(payload.FilePath) && File.Exists(payload.FilePath))
        {
            dataObject.SetFileDropList(new StringCollection { payload.FilePath });
        }

        return dataObject;
    }

    /// <summary>
    /// The picture as a device-independent bitmap: a header, then the rows from the bottom up, without transparency.
    /// Programs that take the plain bitmap show what is see-through as black. On white, a sticker or a window with
    /// rounded corners looks right on a page. The PNG next to it keeps what is see-through.
    /// </summary>
    internal static unsafe byte[] CreateDib(Bitmap bitmap)
    {
        const int headerSize = 40;
        int width = bitmap.Width, height = bitmap.Height;
        int stride = checked((width * 3 + 3) & ~3);
        int imageSize = checked(stride * height);
        var dib = new byte[checked(headerSize + imageSize)];

        var header = dib.AsSpan(0, headerSize); // BITMAPINFOHEADER; what is not set stays 0
        BinaryPrimitives.WriteInt32LittleEndian(header, headerSize);
        BinaryPrimitives.WriteInt32LittleEndian(header[4..], width);
        BinaryPrimitives.WriteInt32LittleEndian(header[8..], height);
        BinaryPrimitives.WriteInt16LittleEndian(header[12..], 1); // planes
        BinaryPrimitives.WriteInt16LittleEndian(header[14..], 24); // bits per pixel
        BinaryPrimitives.WriteInt32LittleEndian(header[20..], imageSize);

        var data = bitmap.LockBits(new Rectangle(0, 0, width, height), ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
        try
        {
            fixed (byte* pixels = dib)
            {
                for (int y = 0; y < height; y++)
                {
                    byte* from = (byte*)data.Scan0 + (long)y * data.Stride;
                    byte* to = pixels + headerSize + (long)(height - 1 - y) * stride;
                    for (int x = 0; x < width; x++, from += 4, to += 3)
                    {
                        int alpha = from[3];
                        if (alpha == 255)
                        {
                            to[0] = from[0];
                            to[1] = from[1];
                            to[2] = from[2];
                            continue;
                        }

                        int white = 255 * (255 - alpha) + 127;
                        to[0] = (byte)((from[0] * alpha + white) / 255);
                        to[1] = (byte)((from[1] * alpha + white) / 255);
                        to[2] = (byte)((from[2] * alpha + white) / 255);
                    }
                }
            }
        }
        finally
        {
            bitmap.UnlockBits(data);
        }

        return dib;
    }

    public static void CopyTextToClipboard(string text)
    {
        var dataObject = new System.Windows.Forms.DataObject();
        dataObject.SetData(System.Windows.Forms.DataFormats.UnicodeText, false, text);
        dataObject.SetData(System.Windows.Forms.DataFormats.Text, false, text);

        SetClipboardWithRetry(dataObject);
    }

    private static bool ShouldIncludePngClipboardPayload(Bitmap bitmap) =>
        (long)bitmap.Width * bitmap.Height <= MaxPngClipboardPixels;

    public static void CopyFilesToClipboard(params string[] filePaths)
        => CopyFilesToClipboard((IEnumerable<string>)filePaths);

    public static void CopyFilesToClipboard(IEnumerable<string> filePaths)
    {
        var files = new StringCollection();
        foreach (var filePath in filePaths)
        {
            if (string.IsNullOrWhiteSpace(filePath))
                continue;

            if (!File.Exists(filePath))
                throw new FileNotFoundException("The file is no longer on disk.", filePath);

            files.Add(filePath);
        }

        if (files.Count == 0)
            throw new InvalidOperationException("No files are available to copy.");

        var dataObject = new System.Windows.Forms.DataObject();
        dataObject.SetFileDropList(files);
        SetClipboardWithRetry(dataObject);
    }

    private static void SetClipboardWithRetry(System.Windows.Forms.DataObject dataObject, int maxRetries = 3)
    {
        Exception? lastError = null;
        for (int i = 0; i < maxRetries; i++)
        {
            try
            {
                System.Windows.Forms.Clipboard.SetDataObject(dataObject, true);
                return;
            }
            catch (Exception ex) when (i < maxRetries - 1)
            {
                lastError = ex;
                System.Threading.Thread.Sleep(50 * (i + 1));
            }
            catch (Exception ex)
            {
                lastError = ex;
            }
        }

        if (lastError is not null)
        {
            AppDiagnostics.LogWarning("clipboard.set", "Failed to write to clipboard after retries.", lastError);
            throw new InvalidOperationException("Windows clipboard is busy or unavailable. Try again in a moment.", lastError);
        }
    }

    /// <summary>Whether <see cref="ReadPicture"/> has something to read, without reading it.</summary>
    public static bool HasPicture()
    {
        try
        {
            return Clipboard.ContainsData("PNG") || Clipboard.ContainsImage() || CopiedPictureFile() is not null;
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("clipboard.has-picture", ex.Message, ex);
            return false;
        }
    }

    /// <summary>The copied picture or picture file. Null when there is none. Needs a thread that may use the clipboard.</summary>
    public static Bitmap? ReadPicture()
    {
        try
        {
            // As a PNG first: it is the only one that keeps see-through parts.
            if (Clipboard.GetData("PNG") is Stream png)
            {
                using (png)
                using (var loaded = new Bitmap(png))
                    return new Bitmap(loaded);
            }

            if (CopiedPictureFile() is { } path)
                return BitmapPerf.LoadDetached(path);
            if (Clipboard.GetImage() is { } image)
            {
                using (image)
                    return new Bitmap(image);
            }
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("clipboard.read-picture", ex.Message, ex);
        }

        return null;
    }

    private static string? CopiedPictureFile()
        => Clipboard.ContainsFileDropList()
            ? Clipboard.GetFileDropList().Cast<string>().FirstOrDefault(CaptureOutputService.IsPicture)
            : null;
}
