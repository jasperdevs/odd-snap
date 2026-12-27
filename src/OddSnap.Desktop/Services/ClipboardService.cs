using System.IO;
using OddSnap.Helpers;
using OddSnap.Toolkit;

namespace OddSnap.Services;

public static class ClipboardService
{
    /// <summary>A copy of the picture, so that the original can be changed or closed meanwhile.</summary>
    public sealed class ImageClipboardPayload(Bitmap picture, string? filePath)
    {
        internal Bitmap Picture { get; } = picture;
        public string? FilePath { get; } = filePath;
    }

    public static void CopyToClipboard(Bitmap bitmap, string? filePath = null) => CopyPreparedImageToClipboard(PrepareImageClipboardPayload(bitmap, filePath));

    public static ImageClipboardPayload PrepareImageClipboardPayload(Bitmap bitmap, string? filePath = null, ArraySegment<byte>? png = null)
        => new(new Bitmap(bitmap), !string.IsNullOrWhiteSpace(filePath) && File.Exists(filePath) ? filePath : null);

    public static void CopyPreparedImageToClipboard(ImageClipboardPayload payload)
        => Set(() => Clipboards.Set(payload.Picture, null, payload.FilePath is { } path ? [path] : []));

    public static void CopyTextToClipboard(string text) => Set(() => Clipboards.SetText(text));

    public static void CopyFilesToClipboard(params string[] filePaths) => CopyFilesToClipboard((IEnumerable<string>)filePaths);

    public static void CopyFilesToClipboard(IEnumerable<string> filePaths)
    {
        var files = filePaths.Where(path => !string.IsNullOrWhiteSpace(path)).ToArray();
        if (files.FirstOrDefault(path => !File.Exists(path)) is { } missing)
            throw new FileNotFoundException("The file is no longer on disk.", missing);
        if (files.Length == 0)
            throw new InvalidOperationException("No files are available to copy.");
        Set(() => Clipboards.Set(null, null, files));
    }

    private static void Set(Func<Task> copy)
    {
        try
        {
            Clipboards.Wait(async () =>
            {
                await copy();
                return true;
            });
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("clipboard.set", "Failed to write to the clipboard.", ex);
            throw new InvalidOperationException("The clipboard is busy or unavailable. Try again in a moment.", ex);
        }
    }

    /// <summary>Whether <see cref="ReadPicture"/> has something to read, without reading it.</summary>
    public static bool HasPicture()
    {
        try
        {
            var (files, hasPicture) = Clipboards.Wait(Clipboards.GetOffer);
            if (CopiedPictureFile(files) is not { } path)
                return hasPicture;
            // Only its first bytes: the name alone doesn't make it a picture.
            using var picture = SkiaSharp.SKCodec.Create(path);
            return picture is not null;
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("clipboard.has-picture", ex.Message, ex);
            return false;
        }
    }

    public static Bitmap? ReadPicture()
    {
        try
        {
            return Clipboards.Wait(async () =>
            {
                if (CopiedPictureFile(await Clipboards.GetFiles()) is { } path)
                    return BitmapPerf.LoadDetached(path);
                return await Clipboards.GetPicture();
            });
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("clipboard.read-picture", ex.Message, ex);
            return null;
        }
    }

    private static string? CopiedPictureFile(string[] files)
        => files.FirstOrDefault(CaptureOutputService.IsPicture) is { } path && File.Exists(path) ? path : null;
}
