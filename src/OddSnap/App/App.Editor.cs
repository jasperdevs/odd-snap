using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using OddSnap.Capture;
using OddSnap.Helpers;
using OddSnap.Models;
using OddSnap.Services;
using OddSnap.UI;

namespace OddSnap;

/// <summary>
/// Image editor: opens an existing image in the capture overlay so it can be marked up with
/// the same tools. Enter saves the result as a new capture; Esc cancels.
/// </summary>
public partial class App
{
    private static readonly Color EditorBackground = Color.FromArgb(32, 32, 32);

    /// <summary>Opens a saved capture in the editor.</summary>
    internal void OpenImageEditor(string path)
    {
        Bitmap image;
        try
        {
            image = BitmapPerf.LoadDetached(path);
        }
        catch (Exception ex)
        {
            ToastWindow.ShowError("Edit failed", $"OddSnap could not open this image.\n{ex.Message}");
            return;
        }

        OpenImageEditor(image);
    }

    /// <summary>Opens an image in the editor. Takes ownership of <paramref name="image"/>.</summary>
    internal void OpenImageEditor(Bitmap image)
    {
        if (Interlocked.CompareExchange(ref _isCapturing, 1, 0) != 0)
        {
            image.Dispose();
            return;
        }

        HideSettingsForCapture();
        var requestedAt = PerformanceTrace.Timestamp();
        try
        {
            CaptureOverlayThread.Post(() => RunOverlayCaptureSession(CaptureMode.Arrow, useAiRedirect: false, requestedAt, image));
        }
        catch (Exception ex)
        {
            image.Dispose();
            ResetCapturing();
            ShowCaptureProcessingFailed(
                "Edit failed",
                "OddSnap could not open the editor. Try again.",
                ex.Message);
        }
    }

    /// <summary>
    /// Places the image centered on the current screen over a plain background. Images larger
    /// than the screen are scaled down to fit.
    /// </summary>
    private static (Bitmap Canvas, Rectangle Bounds, Rectangle ImageRect) BuildEditorCanvas(Bitmap image)
    {
        System.Windows.Forms.Screen screen;
        try { screen = System.Windows.Forms.Screen.FromPoint(System.Windows.Forms.Cursor.Position); }
        catch { screen = System.Windows.Forms.Screen.PrimaryScreen ?? System.Windows.Forms.Screen.AllScreens[0]; }

        var bounds = screen.Bounds;
        double scale = Math.Min(1d, Math.Min(bounds.Width * 0.9 / image.Width, bounds.Height * 0.85 / image.Height));
        int width = Math.Max(1, (int)Math.Round(image.Width * scale));
        int height = Math.Max(1, (int)Math.Round(image.Height * scale));
        var imageRect = new Rectangle((bounds.Width - width) / 2, (bounds.Height - height) / 2, width, height);

        var canvas = new Bitmap(bounds.Width, bounds.Height, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(canvas))
        {
            g.Clear(EditorBackground);
            g.InterpolationMode = scale < 1 ? InterpolationMode.HighQualityBicubic : InterpolationMode.NearestNeighbor;
            g.PixelOffsetMode = PixelOffsetMode.Half;
            g.DrawImage(image, imageRect);
        }

        return (canvas, bounds, imageRect);
    }
}
