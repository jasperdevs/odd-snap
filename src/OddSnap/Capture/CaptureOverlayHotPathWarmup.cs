using System.Drawing;
using System.Drawing.Imaging;
using OddSnap.Helpers;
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
    private static double _dpiScale;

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

        _dpiScale = UiChrome.DpiScale;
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
        var (overlay, picture) = (_overlay, _picture);
        (_overlay, _picture) = (null, null);
        try
        {
            overlay?.Dispose();
            picture?.Dispose();
        }
        catch (Exception ex)
        {
            // The real capture goes on without it.
            AppDiagnostics.LogError("startup.capture-overlay-hot-path-warmup-stop", ex);
        }
    }

    private static void RunNext(Action<Action> post)
    {
        if (_steps is null)
            return;

        try
        {
            if (_steps.TryDequeue(out var step))
            {
                RunAtOwnScale(step);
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

    /// <summary>An editor that is open runs on this thread too, and can be on a screen with another scale.</summary>
    private static void RunAtOwnScale(Action step)
    {
        double editorScale = UiChrome.DpiScale;
        UiChrome.SetDpiScale(_dpiScale);
        try
        {
            step();
            _dpiScale = UiChrome.DpiScale;
        }
        finally
        {
            UiChrome.SetDpiScale(editorScale);
        }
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
