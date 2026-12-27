using System.Runtime.InteropServices;
using Avalonia.Threading;
using static OddSnap.Platform.Mac.ObjC;

namespace OddSnap.Platform.Mac;

/// <summary>
/// The white flash of a screenshot. macOS gets all of the animation at once and runs it by itself, so it stays smooth while
/// the app is busy with the picture. It ends see-through, however late the app comes to close the window.
/// </summary>
internal static class MacFlash
{
    public static void Show(Rectangle area, Point[]? outline, bool isWindow, TimeSpan length, Func<TimeSpan, double> level) => Pool(() =>
    {
        // Above everything. From this level on, windows are also not taken for something to capture.
        const nint borderless = 0, buffered = 2, aboveEverything = 1000, onAllSpaces = 1, stationary = 1 << 4, notInCycle = 1 << 6, overFullScreen = 1 << 8, noAnimation = 2;
        double factor = MacScreen.Factor, width = area.Width / factor, height = area.Height / factor;
        // AppKit counts from the bottom of the first screen.
        double bottom = Bounds(Send(Send(Class("NSScreen", "AppKit"), "screens"), "firstObject"), "frame").Height - area.Bottom / factor;

        var window = GetObject(Send(Class("NSWindow", "AppKit"), "alloc"), "initWithContentRect:styleMask:backing:defer:", new Area(area.X / factor, bottom, width, height), borderless, buffered, 0);
        if (window == 0)
            throw new InvalidOperationException("macOS gave no window for the flash.");
        uint number = (uint)Send(window, "windowNumber");
        try
        {
            Send(window, "setReleasedWhenClosed:", false);
            Send(window, "setIgnoresMouseEvents:", true);
            Send(window, "setOpaque:", false);
            Send(window, "setHasShadow:", false);
            Send(window, "setBackgroundColor:", Send(Class("NSColor", "AppKit"), "clearColor"));
            Send(window, "setLevel:", aboveEverything);
            Send(window, "setCollectionBehavior:", onAllSpaces | stationary | notInCycle | overFullScreen);
            Send(window, "setAnimationBehavior:", noAnimation);
            Send(window, "setSharingType:", (nint)0);
            MacScreen.Exclude(number, true);

            var transaction = Class("CATransaction", "QuartzCore");
            Send(transaction, "begin");
            Send(transaction, "setDisableActions:", true);
            var view = Send(window, "contentView");
            Send(view, "setWantsLayer:", true);
            var white = MakeWhite(outline, isWindow, new Area(0, 0, width, height), factor);
            Send(white, "setValue:forKey:", ToNumber(0), Text("opacity"));
            Send(Send(view, "layer"), "addSublayer:", white);
            Send(window, "orderFrontRegardless");

            const int steps = 11;
            var fade = Send(Class("CAKeyframeAnimation", "QuartzCore"), "animationWithKeyPath:", Text("opacity"));
            Send(fade, "setValues:", List([.. Enumerable.Range(0, steps + 1).Select(step => ToNumber(level(length * step / steps)))]));
            Send(fade, "setDuration:", length.TotalSeconds);
            Send(white, "addAnimation:forKey:", fade, Text("flash"));
            Send(transaction, "commit");
            Send(transaction, "flush"); // or it would only begin once the app has nothing left to do
            DispatcherTimer.RunOnce(() => Close(window, number), length + TimeSpan.FromMilliseconds(50));
        }
        catch
        {
            Close(window, number);
            throw;
        }
    });

    private static nint ToNumber(double value) => GetObject(Class("NSNumber", "Foundation"), "numberWithDouble:", value);

    private static nint MakeWhite(Point[]? outline, bool isWindow, Area area, double factor)
    {
        var color = Send(Send(Class("NSColor", "AppKit"), "whiteColor"), "CGColor");
        if (outline is null)
        {
            var layer = Send(Class("CALayer", "QuartzCore"), "layer");
            Send(layer, "setFrame:", area);
            Send(layer, "setBackgroundColor:", color);
            if (isWindow)
                Send(layer, "setCornerRadius:", (double)Look.SurfaceRadius);
            return layer;
        }

        var shape = Send(Class("CAShapeLayer", "QuartzCore"), "layer");
        Send(shape, "setFrame:", area);
        Send(shape, "setFillColor:", color);
        Send(shape, "setFillRule:", Text("even-odd"));
        var path = CGPathCreateMutable();
        CGPathMoveToPoint(path, 0, outline[0].X / factor, area.Height - outline[0].Y / factor);
        foreach (var point in outline.Skip(1))
            CGPathAddLineToPoint(path, 0, point.X / factor, area.Height - point.Y / factor);
        CGPathCloseSubpath(path);
        Send(shape, "setPath:", path);
        Release(path);
        return shape;
    }

    private static void Close(nint window, uint number) => Pool(() =>
    {
        MacScreen.Exclude(number, false);
        Send(window, "close");
        Release(window);
    });

    private const string Quartz = "/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics";
    [DllImport(Quartz)] private static extern nint CGPathCreateMutable();
    [DllImport(Quartz)] private static extern void CGPathMoveToPoint(nint path, nint transform, double x, double y);
    [DllImport(Quartz)] private static extern void CGPathAddLineToPoint(nint path, nint transform, double x, double y);
    [DllImport(Quartz)] private static extern void CGPathCloseSubpath(nint path);
}
