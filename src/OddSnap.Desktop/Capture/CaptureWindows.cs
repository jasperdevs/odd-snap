using System.Windows.Forms;
using Avalonia.Threading;
using OddSnap.Platform;
using OddSnap.Services;
using OddSnap.Toolkit;

namespace OddSnap.Capture;

/// <summary>The window that was in use when a capture or recording started, like a game.</summary>
internal sealed class WindowBehind
{
    private readonly IntPtr _handle = Desktop.Current.ActiveWindow;

    /// <summary>Only on Windows do games put themselves back on top.</summary>
    public void KeepBelow(IntPtr overlay) { }

    /// <summary>There is nothing left to see in the overlay by then, but it would still take every click.</summary>
    public void GiveMouseBack(Form overlay)
    {
        // The Mac takes the bar away together with the window it belongs to. KDE knows no windows that let the mouse through.
        if (OperatingSystem.IsMacOS())
            Desktop.Current.SetClickThrough(overlay.Handle, true);
        else
            overlay.Hide();
    }

    public void GiveFocusBack()
    {
        if (_handle != 0 && Form.FromHandle(_handle) is null)
            Desktop.Current.Activate(_handle);
    }
}

/// <summary>Keeps the windows of OddSnap out of pictures. Where the system can't do it, they are invisible for a moment.</summary>
internal static class CaptureWindowExclusion
{
    private static readonly object Gate = new();
    private static readonly Dictionary<IntPtr, (bool Hide, Func<Rectangle>? Bounds)> Windows = [];

    public static void Apply(Form form)
    {
        if (!form.IsDisposed && form.IsHandleCreated)
            Apply(form.Handle);
    }

    public static void Apply(IntPtr handle)
    {
        if (handle == 0)
            return;
        bool excluded = Desktop.Current.SetExcludedFromCapture(handle, true);
        lock (Gate)
            Windows[handle] = (!excluded, Windows.GetValueOrDefault(handle).Bounds);
    }

    public static void SetExcluded(IntPtr handle, bool excluded)
    {
        if (excluded)
        {
            Apply(handle);
            return;
        }

        if (handle != 0)
            Desktop.Current.SetExcludedFromCapture(handle, false);
        Unregister(handle);
    }

    public static void SetLogicalBounds(IntPtr handle, Func<Rectangle>? boundsProvider)
    {
        lock (Gate)
            Windows[handle] = (!Windows.TryGetValue(handle, out var known) || known.Hide, boundsProvider);
    }

    public static void Unregister(IntPtr handle)
    {
        lock (Gate)
            Windows.Remove(handle);
    }

    public static void RunWithoutIntersectingWindows(Rectangle captureRegion, Action capture)
        => RunWithoutIntersectingWindows(captureRegion, () => { capture(); return true; });

    public static T RunWithoutIntersectingWindows<T>(Rectangle captureRegion, Func<T> capture)
    {
        CaptureFlash.End();
        KeyValuePair<IntPtr, (bool Hide, Func<Rectangle>? Bounds)>[] windows;
        lock (Gate)
            windows = Windows.Where(window => window.Value.Hide).ToArray();
        if (windows.Length == 0)
            return capture();

        nint[] hidden = Dispatcher.UIThread.Invoke(() => windows
            .Where(window => OwnWindows.IsVisible(window.Key) && captureRegion.IntersectsWith(window.Value.Bounds?.Invoke() ?? OwnWindows.BoundsOf(window.Key) ?? default))
            .Select(window => (nint)window.Key).ToArray());
        if (hidden.Length == 0)
            return capture();

        using var invisible = Desktop.Current.MakeInvisible(hidden);
        // What was behind them needs a moment to be drawn.
        Thread.Sleep(50);
        return capture();
    }
}

/// <summary>
/// A short white flash over what a screenshot was taken of, like that of a camera. The main thread is busy with the picture
/// just then, so every system shows it in a way that does not need that thread.
/// </summary>
internal static partial class CaptureFlash
{
    private static IDisposable? _shown;

    /// <summary>Only Windows takes long to make the window.</summary>
    public static void Prepare(Form overlay) { }

    /// <param name="area">In pixels of the screen.</param>
    /// <param name="outline">Of a freehand selection, from the corner of the area.</param>
    public static void Show(Rectangle area, Point[]? outline = null, bool isWindow = false)
    {
        try
        {
            if (!IsWanted(area))
                return;
            End();
            _shown = Desktop.Current.Flash(area, outline is { Length: > 2 } ? outline : null, isWindow, Length, time => LevelAt(time));
        }
        catch (Exception ex)
        {
            // The screenshot matters, not this.
            AppDiagnostics.LogWarning("capture.flash", ex.Message, ex);
        }
    }

    /// <summary>Before a picture of the screen, for systems that can't leave the flash out of it.</summary>
    public static void End() => Interlocked.Exchange(ref _shown, null)?.Dispose();
}

/// <summary>Windows can only be used on the main thread here, so there is no other one for the capture screen.</summary>
internal static class CaptureOverlayThread
{
    public static void Start() { }
    public static void StartWindow(ThreadStart run) => Dispatcher.UIThread.Post(() => run());
    public static void Stop() { }

    public static void Post(Action action) => Dispatcher.UIThread.Post(() =>
    {
        try
        {
            action();
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError("capture.overlay-thread.action", ex);
        }
    });
}

/// <summary>Escape cancels a capture also while another program has the keyboard.</summary>
internal sealed class CaptureEscapeKeyHook : IDisposable
{
    private readonly IDisposable _hotkey;

    private CaptureEscapeKeyHook(IDisposable hotkey) => _hotkey = hotkey;

    public static CaptureEscapeKeyHook? Install(Control target, Action onEscape)
    {
        if (target.IsDisposed || !target.IsHandleCreated)
            return null;
        var hotkey = Desktop.Current.RegisterHotkey(0, Native.User32.VK_ESCAPE, () => target.BeginInvoke(() =>
        {
            if (!target.IsDisposed)
                onEscape();
        }));
        return hotkey is null ? null : new CaptureEscapeKeyHook(hotkey);
    }

    public void Dispose() => _hotkey.Dispose();

    /// <summary>Only Windows remembers a key that was already let go of. Here it counts while it is held down.</summary>
    public static bool WasPressed() => Native.User32.GetAsyncKeyState((int)Native.User32.VK_ESCAPE) != 0;

    /// <summary>
    /// Keys that work whatever has the keyboard. Null where the capture bar takes it instead. On some Linux desktops a page
    /// gets the keyboard when it is scrolled, and a bar with the keyboard goes below the windows that darken the screen.
    /// </summary>
    public static IDisposable? InstallKeys(Control target, Keys[] keys, Action<Keys> pressed)
    {
        if (!OperatingSystem.IsLinux())
            return null;
        var hotkeys = keys.Select(key => Desktop.Current.RegisterHotkey(0, (uint)key, () => target.BeginInvoke(() =>
        {
            if (!target.IsDisposed)
                pressed(key);
        }))).ToArray();
        var release = new Undo(() => Array.ForEach(hotkeys, hotkey => hotkey?.Dispose()));
        if (!hotkeys.Contains(null))
            return release;
        release.Dispose();
        return null;
    }
}

internal static class FullscreenApp
{
    /// <summary>Whether a program in use fills a monitor, like a game or a film.</summary>
    public static bool OwnsTheScreen()
        => Desktop.Current.GetWindows().FirstOrDefault(window => window.Handle == Desktop.Current.ActiveWindow) is { } active
            && Desktop.Current.Monitors.Any(monitor => active.Bounds.Contains(monitor.Bounds));
}

internal static class LayeredWindowSurface
{
    public static void Update(IntPtr windowHandle, Bitmap surface, Rectangle screenBounds)
    {
        Form.FromHandle(windowHandle)?.ShowPicture(surface, screenBounds);
        if (Desktop.Current.Glass == GlassKind.None || surface.Glass is not { } glass)
            return;
        double scale = Screen.FromRectangle(screenBounds).Monitor.Scale;
        Desktop.Current.SetGlass(windowHandle, [.. glass.Select(area => area with
        {
            Bounds = new RectangleF((float)(area.Bounds.X / scale), (float)(area.Bounds.Y / scale), (float)(area.Bounds.Width / scale), (float)(area.Bounds.Height / scale)),
            Radius = area.Radius / scale
        })], System.Windows.SystemLook.IsDark);
    }
}

/// <summary>Copies the picture of the screen behind the overlay.</summary>
internal sealed class GdiBlitSource : IDisposable
{
    private Bitmap? _drawn;

    public void Blit(Graphics g, Bitmap source, Rectangle rect)
    {
        if (rect.Width <= 0 || rect.Height <= 0)
            return;
        var mode = g.CompositingMode;
        g.CompositingMode = System.Drawing.Drawing2D.CompositingMode.SourceCopy;
        g.DrawImage(source, rect, rect, GraphicsUnit.Pixel);
        g.CompositingMode = mode;
    }

    /// <summary>For a picture that is drawn here instead of copied. It starts as whatever was there.</summary>
    public Graphics Draw(Size size)
    {
        if (_drawn?.Size != size)
        {
            Dispose();
            _drawn = new Bitmap(size.Width, size.Height, System.Drawing.Imaging.PixelFormat.Format32bppPArgb);
        }

        return Graphics.FromImage(_drawn);
    }

    public void Blit(Graphics g, Rectangle rect) => Blit(g, _drawn!, rect);

    public void Dispose()
    {
        _drawn?.Dispose();
        _drawn = null;
    }
}

/// <summary>A picture that is drawn on and shown.</summary>
internal sealed class GdiPicture(Size size) : IDisposable
{
    /// <summary>Skia smooths the edges of a shape slightly differently when only a part of it is drawn.</summary>
    public const bool CutsShapes = false;

    private readonly GdiBlitSource _blit = new();

    public Bitmap Bitmap { get; } = new(size.Width, size.Height, System.Drawing.Imaging.PixelFormat.Format32bppPArgb);

    public void Blit(Graphics g, Rectangle rect) => _blit.Blit(g, Bitmap, rect);

    public void Dispose() => Bitmap.Dispose();
}

internal static partial class WindowParts
{
    public static List<Rectangle> Around(IntPtr window, Point point, Rectangle windowBounds)
        => Simplify([.. Desktop.Current.GetWindowParts(window, point)], windowBounds);
}

/// <summary>For the shape of a window. Whether there is one is up to the system.</summary>
internal static class MonitorFrameStream
{
    public static bool CanHideBorder => true;
}

internal static class DxgiScreenCapture
{
    public static void ResetCache() { }
    public static void WarmUp() { }
    public static Bitmap? ReadWindow(IntPtr window, TimeSpan timeout) => Desktop.Current.CaptureWindow(window);
}

internal static class GdiScreenReader
{
    /// <summary>Pictures are always complete here.</summary>
    public static bool TryTake(Bitmap picture, [System.Diagnostics.CodeAnalysis.NotNullWhen(true)] out IDisposable? reader)
    {
        reader = null;
        return false;
    }
}
