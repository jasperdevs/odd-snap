using System.Drawing;
using System.Drawing.Imaging;
using OddSnap.Models;
using OddSnap.Services;

namespace OddSnap.Capture;

/// <summary>
/// Makes the capture screen once without showing it, because the first time takes much longer. It runs on the thread of
/// the real one, which shares its fonts, but in steps: a shortcut comes in between them and ends it.
/// </summary>
internal static class CaptureOverlayHotPathWarmup
{
    private static int _started;
    // Only used on the overlay thread.
    private static Queue<Action>? _steps;
    private static bool _notNeeded;
    private static Bitmap? _picture;
    private static RegionOverlayForm? _overlay;

    internal static bool IsRunning => _steps is not null;

    public static void Start(AppSettings settings)
    {
        if (Interlocked.Exchange(ref _started, 1) != 0)
            return;

        CaptureOverlayThread.Post(() => Begin(settings, CaptureOverlayThread.Post));
    }

    /// <param name="post">Runs the next step after what is already waiting.</param>
    internal static void Begin(AppSettings settings, Action<Action> post)
    {
        if (_notNeeded)
            return;

        _steps = new Queue<Action>(
        [
            () => Make(settings),
            () => _ = _overlay!.Handle,
            () => _overlay!.PrepareFirstMoveChrome(),
            () => _overlay!.PrepareToolbar()
        ]);
        post(() => RunNext(post));
    }

    /// <summary>A real capture begins. What was not done yet, it does itself.</summary>
    public static void Stop()
    {
        _notNeeded = true;
        _steps = null;
        _overlay?.Dispose();
        _overlay = null;
        _picture?.Dispose();
        _picture = null;
    }

    private static void RunNext(Action<Action> post)
    {
        if (_steps is null)
            return;

        try
        {
            if (_steps.TryDequeue(out var step))
            {
                step();
                post(() => RunNext(post));
                return;
            }
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError("startup.capture-overlay-hot-path-warmup", ex);
        }

        Stop();
    }

    private static void Make(AppSettings settings)
    {
        _picture = new Bitmap(16, 16, PixelFormat.Format32bppArgb);
        _overlay = new RegionOverlayForm(
            _picture,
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
        _overlay.SetEnabledTools(settings.EnabledTools);
        _overlay.SetToolbarLayout(settings.ToolbarToolOrderIds, settings.ToolbarPinnedToolIds);
    }

    internal static void ResetForTests()
    {
        Stop();
        _notNeeded = false;
    }
}
