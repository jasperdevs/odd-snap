using System.Drawing;
using System.Drawing.Imaging;
using OddSnap.Models;
using OddSnap.Services;

namespace OddSnap.Capture;

internal static class CaptureOverlayHotPathWarmup
{
    private static int _warmed;

    public static void Warm(AppSettings settings)
    {
        if (Interlocked.Exchange(ref _warmed, 1) != 0)
            return;

        try
        {
            using var bitmap = new Bitmap(16, 16, PixelFormat.Format32bppArgb);
            using var overlay = new RegionOverlayForm(
                bitmap,
                System.Windows.Forms.Screen.PrimaryScreen?.Bounds ?? new Rectangle(0, 0, 1920, 1080),
                CaptureMode.Rectangle,
                WindowDetectionMode.Off,
                CenterSelectionAspectRatio.Free)
            {
                ShowCrosshairGuides = true,
                ShowCaptureMagnifier = true,
                DetectWindows = false,
                CaptureDockSide = settings.CaptureDockSide,
                UiScale = settings.UiScale
            };
            overlay.SetEnabledTools(settings.EnabledTools);
            overlay.SetToolbarLayout(settings.ToolbarToolOrderIds, settings.ToolbarPinnedToolIds);

            _ = overlay.Handle;
            overlay.PrepareFirstMoveChrome();
            overlay.PrepareToolbar();
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError("startup.capture-overlay-hot-path-warmup", ex);
        }
    }
}
