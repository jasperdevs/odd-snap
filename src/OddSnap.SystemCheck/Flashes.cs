using System.Diagnostics;
using System.Drawing;
using System.Runtime.InteropServices;
using OddSnap.Capture;
using OddSnap.Platform.Linux;
using OddSnap.Platform.Mac;

namespace OddSnap.SystemCheck;

/// <summary>The white flash of a screenshot, over a red window. The main thread stands still meanwhile, as it does in the app.</summary>
internal static class Flashes
{
    private static readonly TimeSpan Long = TimeSpan.FromSeconds(3);

    /// <param name="area">Where the red window is.</param>
    public static void Try(Rectangle area, Action<int> pump, Action<bool, string> require, Action<Bitmap, string> save)
    {
        var part = Rectangle.Inflate(area, -30, -20);
        Point inside = new(20, 20), outside = new(part.Width - 20, part.Height - 20);
        Color At(Bitmap picture, Point at) => picture.GetPixel(part.X - area.X + at.X, part.Y - area.Y + at.Y);
        Bitmap Shoot() => Toolkit.Desktop.Current.Capture(area).Picture;
        int before = Find(null).Count;

        if (!Toolkit.Desktop.Current.BlendsWindows)
        {
            CaptureFlash.Show(part);
            for (int i = 0; i < 20; i++, Thread.Sleep(5))
                require(Find(part).Count == 0, "it would be all white here");
            throw new Program.NotHere("nothing puts windows together here, so there is none");
        }

        using var plain = Shoot();

        // The Macs of GitHub have animations turned off. The app shows none there, so the system is asked for the same one.
        bool still = Toolkit.Desktop.Current.ReducesMotion;
        IDisposable? asked = null;
        void Show()
        {
            if (still)
                asked = Toolkit.Desktop.Current.Flash(part, null, false, CaptureFlash.Length, time => CaptureFlash.LevelAt(time));
            else
                CaptureFlash.Show(part);
        }

        if (still)
        {
            CaptureFlash.Show(part);
            Thread.Sleep(50);
            require(Find(part).Count == 0, "there is one although animations are turned off");
            Console.WriteLine("     animations are turned off here");
        }

        // As it is in the app
        var watch = Stopwatch.StartNew();
        Show();
        double took = watch.Elapsed.TotalMilliseconds;
        while (Find(part).Count == 0 && watch.ElapsedMilliseconds < 100)
            Thread.Sleep(1);
        Console.WriteLine($"     showing it took {took:0.0} ms, there after {watch.Elapsed.TotalMilliseconds:0.0} ms");
        require(Find(part).Count == 1, $"not over {part}, but there is {string.Join(", ", Find(null))}");
        pump(800);
        require(Find(part).Count == 0 && Find(null).Count == before, "it did not go away");

        // The next capture
        Show();
        Thread.Sleep(20);
        asked?.Dispose(); // the app does this by itself with its own
        using (var next = ScreenCapture.CaptureRegion(area))
        {
            save(next, "flash-next");
            require(At(next, inside) == At(plain, inside), $"it is in the next picture: {At(next, inside)} instead of {At(plain, inside)}");
        }

        pump(500);

        // Slowly, and always as strong, to look at it: the upper left half
        var shown = Toolkit.Desktop.Current.Flash(part, [new(0, 0), new(part.Width, 0), new(0, part.Height)], false, Long, _ => 0.18);
        Thread.Sleep(500);
        var flash = Find(part).Single();
        require(LetsClicksThrough(flash, new Point(part.X + inside.X, part.Y + inside.Y)), "it takes the clicks");
        if (OperatingSystem.IsMacOS())
        {
            using (var without = Shoot())
                require(At(without, inside) == At(plain, inside), "it is in the picture");
            ObjC.Send(flash, "setSharingType:", 1);
            pump(200); // only then does macOS put it into pictures
        }

        using (var with = OperatingSystem.IsMacOS() ? MacScreen.CaptureOwnWindows(area) : Shoot())
        {
            save(with, "flash");
            Color white = At(with, inside), red = At(with, outside);
            Console.WriteLine($"     {red} below, {white} in the flash");
            require(white.G - red.G is > 20 and < 60 && white.B - red.B is > 20 and < 60, $"{red} becomes {white}");
        }

        shown?.Dispose();
        pump((int)Long.TotalMilliseconds);
        require(Find(null).Count == before, "it did not go away after a long time");

        for (int i = 0; i < 20; i++)
        {
            Show();
            pump(30);
        }

        pump(800);
        require(Find(null).Count == before, $"{Find(null).Count - before} are left of many");
    }

    /// <summary>The windows of flashes: all that there are, or those exactly over an area.</summary>
    private static List<nint> Find(Rectangle? area) => OperatingSystem.IsMacOS() ? FindOnMac(area) : FindOnLinux(area);

    private static List<nint> FindOnMac(Rectangle? area) => ObjC.Pool(() =>
    {
        double top = ObjC.Bounds(ObjC.Send(ObjC.Send(ObjC.Class("NSScreen", "AppKit"), "screens"), "firstObject"), "frame").Height, factor = MacScreen.Factor;
        const nint level = 1000;
        return ObjC.Items(ObjC.Send(ObjC.Send(ObjC.Class("NSApplication", "AppKit"), "sharedApplication"), "windows")).Where(window =>
        {
            if (ObjC.Send(window, "level") != level || !ObjC.Is(window, "isVisible"))
                return false;
            var frame = ObjC.Bounds(window, "frame");
            return area is not { } wanted || Math.Abs(frame.X * factor - wanted.X) < 2 && Math.Abs((top - frame.Y - frame.Height) * factor - wanted.Y) < 2
                && Math.Abs(frame.Width * factor - wanted.Width) < 2 && Math.Abs(frame.Height * factor - wanted.Height) < 2;
        }).ToList();
    });

    private static readonly Lazy<X11> X = new(() => X11.Open()!);

    /// <summary>Those that are there and that a window manager leaves alone, with colors that can be see-through.</summary>
    private static List<nint> FindOnLinux(Rectangle? area) => X.Value.Use(() =>
    {
        var x = X.Value;
        var found = new List<nint>();
        if (X11.XQueryTree(x.Display, x.Root, out _, out _, out nint children, out uint count) == 0)
            return found;
        for (int i = 0; i < count; i++)
        {
            nint window = Marshal.ReadIntPtr(children, i * nint.Size);
            if (X11.XGetWindowAttributes(x.Display, window, out var attributes) != 0 && attributes.MapState == 2
                && X11.XGetGeometry(x.Display, window, out _, out int left, out int top, out uint width, out uint height, out _, out uint depth) != 0 && depth == 32
                && (area is null || area == new Rectangle(left, top, (int)width, (int)height)))
                found.Add(window);
        }

        if (children != 0)
            X11.XFree(children);
        return found;
    });

    private static bool LetsClicksThrough(nint flash, Point at)
    {
        if (OperatingSystem.IsMacOS())
        {
            double height = ObjC.Bounds(ObjC.Send(ObjC.Send(ObjC.Class("NSScreen", "AppKit"), "screens"), "firstObject"), "frame").Height, factor = MacScreen.Factor;
            nint clicked = WindowAt(ObjC.Class("NSWindow", "AppKit"), ObjC.Selector("windowNumberAtPoint:belowWindowWithWindowNumber:"), new ObjC.PointD(at.X / factor, height - at.Y / factor), 0);
            return clicked != 0 && clicked != ObjC.Send(flash, "windowNumber");
        }

        return X.Value.Use(() =>
        {
            const int input = 2;
            nint areas = XShapeGetRectangles(X.Value.Display, flash, input, out int count, out _);
            if (areas != 0)
                X11.XFree(areas);
            // The window that the server itself says is below the mouse.
            X11.XWarpPointer(X.Value.Display, 0, X.Value.Root, 0, 0, 0, 0, at.X, at.Y);
            X11.XQueryPointer(X.Value.Display, X.Value.Root, out _, out nint below, out _, out _, out _, out _, out _);
            return count == 0 && below != 0 && below != flash;
        });
    }

    [DllImport("/usr/lib/libobjc.A.dylib", EntryPoint = "objc_msgSend")] private static extern nint WindowAt(nint type, nint selector, ObjC.PointD at, nint below);
    [DllImport("libXext.so.6")] private static extern nint XShapeGetRectangles(nint display, nint window, int kind, out int count, out int order);
}
