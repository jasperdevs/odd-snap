using System.Drawing;
using System.IO;
using OddSnap.Helpers;
using OddSnap.Services;
using OddSnap.UI;

namespace OddSnap;

/// <summary>Pictures OddSnap did not take: a file, or what was copied in another app.</summary>
public partial class App
{
    /// <summary>
    /// Opens a picture in the editor, or asks which one. One that is not in the history stays as it is: saving makes a
    /// new capture, so OddSnap never writes over somebody's own file.
    /// </summary>
    private void OpenPicture(string? path)
    {
        path ??= AskForPicture();
        if (path is null)
            return;

        if (IsInHistory(path))
            OpenEditor(path);
        else if (LoadOwnPicture(path, "Edit failed") is { } picture)
            OpenImageEditor(picture);
    }

    private void PinPicture(string path)
    {
        if (IsInHistory(path))
            PinCapture(path);
        else if (LoadOwnPicture(path, "Pin failed") is { } picture)
            PinCapture(picture); // without its path, which editing the pin would write over
    }

    private void EditCopiedPicture()
    {
        if (ReadCopiedPicture() is { } picture)
            OpenImageEditor(picture);
    }

    private void PinCopiedPicture()
    {
        if (ReadCopiedPicture() is { } picture)
            PinCapture(picture);
    }

    private bool IsInHistory(string path)
        => EnsureHistoryService().Entries.Any(entry => entry.FilePath.Equals(path, StringComparison.OrdinalIgnoreCase));

    private static Bitmap? ReadCopiedPicture()
    {
        var picture = ClipboardService.ReadPicture();
        if (picture is null)
            ToastWindow.Show("No image copied", "Copy an image first, then try again.");
        return picture;
    }

    private static Bitmap? LoadOwnPicture(string path, string failed)
    {
        try
        {
            return BitmapPerf.LoadDetached(path);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("open-picture", ex.Message, ex);
            ToastWindow.ShowError(failed, $"OddSnap could not open this image.\n{ex.Message}");
            return null;
        }
    }

    private static string? AskForPicture()
    {
        var types = string.Join(';', CaptureOutputService.PictureExtensions.Select(extension => "*" + extension));
        var dialog = new Microsoft.Win32.OpenFileDialog { Filter = $"{LocalizationService.Translate("Images")}|{types}" };
        return dialog.ShowDialog() == true ? dialog.FileName : null;
    }
}
