using System.Drawing;
using System.IO;
using OddSnap.Helpers;
using OddSnap.Services;
using OddSnap.UI;

namespace OddSnap;

/// <summary>Captures that float above other windows.</summary>
public partial class App
{
    internal void PinCapture(string path)
    {
        try
        {
            PinCapture(BitmapPerf.LoadDetached(path), path);
        }
        catch (Exception ex)
        {
            ToastWindow.ShowError("Pin failed", $"OddSnap could not open this image.\n{ex.Message}");
        }
    }

    /// <summary>Takes ownership of <paramref name="image"/>.</summary>
    internal void PinCapture(Bitmap image, string? path = null)
    {
        var window = new PinnedCaptureWindow(image, path);
        window.Show();
        window.Activate();
    }

    private void PinLastCapture()
    {
        if (EnsureHistoryService().ImageEntries.FirstOrDefault(entry => File.Exists(entry.FilePath)) is { } last)
            PinCapture(last.FilePath);
        else
            ToastWindow.ShowActionable("Nothing to pin yet", "Take a screenshot first, then use this shortcut again.", "Start Region Capture", OnHotkeyPressed, warning: true);
    }
}
