using System.Diagnostics;
using OddSnap.Services;
using static OddSnap.Platform.Linux.X11;

namespace OddSnap.Platform.Linux;

/// <summary>
/// The white flash of a screenshot, with a thread and a connection of its own. X can't leave a window out of pictures, so
/// it has to end before the next one.
/// </summary>
internal sealed unsafe class LinuxFlash : IDisposable
{
    private static readonly TimeSpan Step = TimeSpan.FromMilliseconds(8);

    private readonly ManualResetEventSlim _end = new();
    private readonly Thread _thread;

    public LinuxFlash(Rectangle area, Point[]? outline, TimeSpan length, Func<TimeSpan, double> level)
    {
        _thread = new Thread(() =>
        {
            try
            {
                Run(area, outline, length, level);
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogWarning("capture.flash", ex.Message, ex);
            }
        })
        { IsBackground = true, Name = "OddSnap capture flash" };
        _thread.Start();
    }

    private void Run(Rectangle area, Point[]? outline, TimeSpan length, Func<TimeSpan, double> level)
    {
        // The window goes away together with the connection, whatever happens.
        using var x = Open();
        if (x is null)
            return;
        nint window = x.Use(() => Create(x, area, outline, level(TimeSpan.Zero)), out bool failed);
        if (window == 0 || failed || _end.IsSet)
            return;

        x.Use(() => XMapWindow(x.Display, window));
        var clock = Stopwatch.StartNew();
        while (!_end.Wait(Step) && clock.Elapsed is var time && time < length)
            x.Use(() =>
            {
                XSetWindowBackground(x.Display, window, White(level(time)));
                XClearWindow(x.Display, window);
            });
    }

    /// <summary>Its colors are multiplied by how see-through they are, so all four parts are the same.</summary>
    private static nuint White(double level) => (uint)Math.Round(level * 255) * 0x01010101u;

    private static nint Create(X11 x, Rectangle area, Point[]? outline, double level)
    {
        const int trueColor = 4, bounding = 0, input = 2, set = 0, evenOdd = 0;
        const uint inputOutput = 1;
        const nuint background = 1 << 1, border = 1 << 3, overrideRedirect = 1 << 9, colormap = 1 << 13;

        // Without somebody who puts the windows together it would be all white. That can also have ended since the start.
        int screen = XDefaultScreen(x.Display);
        if (XGetSelectionOwner(x.Display, x.Atom("_NET_WM_CM_S" + screen)) == 0 || XMatchVisualInfo(x.Display, screen, 32, trueColor, out var visual) == 0)
            return 0;

        var about = new NewWindow { Background = White(level), IsFree = 1, Colors = XCreateColormap(x.Display, x.Root, visual.Visual, 0) };
        nint window = XCreateWindow(x.Display, x.Root, area.X, area.Y, (uint)area.Width, (uint)area.Height, 0, 32, inputOutput, visual.Visual, background | border | overrideRedirect | colormap, &about);
        // KDE fades other free windows in, which would take longer than all of this.
        x.SetNumbers(window, "_NET_WM_WINDOW_TYPE", "ATOM", x.Atom("_NET_WM_WINDOW_TYPE_UTILITY"));

        // On Wayland KDE does not let clicks through. Nobody clicks again this soon after letting go of the mouse.
        nint nothing = XFixesCreateRegion(x.Display, 0, 0);
        XFixesSetWindowShapeRegion(x.Display, window, input, 0, 0, nothing);
        XFixesDestroyRegion(x.Display, nothing);

        if (outline is not null)
        {
            short[] points = [.. outline.SelectMany(point => new[] { (short)point.X, (short)point.Y })];
            fixed (short* first = points)
            {
                nint shape = XPolygonRegion(first, outline.Length, evenOdd);
                XShapeCombineRegion(x.Display, window, bounding, 0, 0, shape, set);
                XDestroyRegion(shape);
            }
        }

        return window;
    }

    public void Dispose()
    {
        if (!_thread.IsAlive)
            return;
        _end.Set();
        _thread.Join(TimeSpan.FromSeconds(1));
        // What was behind it needs a moment to be drawn.
        Thread.Sleep(50);
    }
}
