using System.Windows.Forms;
using Avalonia.Threading;
using OddSnap.Services;
using OddSnap.Toolkit;

namespace OddSnap.Capture;

/// <summary>The window that was in use when a capture or recording started, like a game.</summary>
internal sealed class WindowBehind
{
    private readonly IntPtr _handle = Desktop.Current.ActiveWindow;

    /// <summary>Only on Windows do games put themselves back on top.</summary>
    public void KeepBelow(IntPtr overlay) { }

    public void GiveFocusBack()
    {
        if (_handle != 0 && Form.FromHandle(_handle) is null)
            Desktop.Current.Activate(_handle);
    }
}

/// <summary>Keeps the windows of OddSnap out of pictures. Where the system can't do it, they are hidden for a moment.</summary>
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
        KeyValuePair<IntPtr, (bool Hide, Func<Rectangle>? Bounds)>[] windows;
        lock (Gate)
            windows = Windows.Where(window => window.Value.Hide).ToArray();
        if (windows.Length == 0)
            return capture();

        var hidden = Dispatcher.UIThread.Invoke(() => windows
            .Select(window => (Form: Form.FromHandle(window.Key), window.Value.Bounds))
            .Where(window => window.Form is { Visible: true } form && captureRegion.IntersectsWith(window.Bounds?.Invoke() ?? form.Bounds))
            .Select(window => window.Form!).ToArray());
        if (hidden.Length == 0)
            return capture();

        Dispatcher.UIThread.Invoke(() => Array.ForEach(hidden, form => form.Hide()));
        // The compositor needs a moment to draw what was behind them.
        Thread.Sleep(50);
        try
        {
            return capture();
        }
        finally
        {
            Dispatcher.UIThread.Invoke(() => Array.ForEach(hidden, form =>
            {
                if (!form.IsDisposed)
                    form.Show();
            }));
        }
    }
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
    public void Blit(Graphics g, Bitmap source, Rectangle rect)
    {
        if (rect.Width <= 0 || rect.Height <= 0)
            return;
        var mode = g.CompositingMode;
        g.CompositingMode = System.Drawing.Drawing2D.CompositingMode.SourceCopy;
        g.DrawImage(source, rect, rect, GraphicsUnit.Pixel);
        g.CompositingMode = mode;
    }

    public void Dispose() { }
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
