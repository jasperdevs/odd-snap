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

    public static bool HasPicture()
    {
        using var picture = ReadPicture();
        return picture is not null;
    }

    public static Bitmap? ReadPicture()
    {
        try
        {
            return Clipboards.Wait(async () =>
            {
                if ((await Clipboards.GetFiles()).FirstOrDefault(CaptureOutputService.IsPicture) is { } path && File.Exists(path))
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
}
