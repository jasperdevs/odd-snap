using System.Drawing;
using System.Runtime.InteropServices;
using OddSnap.Capture;
using OddSnap.Native;
using Xunit;

namespace OddSnap.Tests;

/// <summary>The windows here are made but never shown.</summary>
public sealed class CaptureFlashTests
{
    private static readonly Rectangle Area = new(120, 80, 300, 200);

    [Fact]
    public void ItStartsBrightButNotWhiteAndIsGoneSoon()
    {
        double last = CaptureFlash.LevelAt(TimeSpan.Zero);
        Assert.InRange(last, 0.55, 0.65);
        for (int ms = 10; ms <= 140; ms += 10)
        {
            double level = CaptureFlash.LevelAt(TimeSpan.FromMilliseconds(ms));
            Assert.True(level < last, $"{ms} ms");
            last = level;
        }
        Assert.Equal(0, last);
        Assert.Equal(0, CaptureFlash.LevelAt(TimeSpan.FromSeconds(5)));
    }

    [Fact]
    public void AWholeScreenDoesNotFlash()
    {
        Rectangle[] screens = [new(0, 0, 1920, 1080), new(1920, 0, 1280, 720)];
        Assert.True(CaptureFlash.IsWanted(Area, screens));
        Assert.True(CaptureFlash.IsWanted(new Rectangle(0, 0, 1920, 1040), screens)); // a maximized window
        Assert.True(CaptureFlash.IsWanted(new Rectangle(1800, 0, 400, 700), screens)); // across both
        Assert.False(CaptureFlash.IsWanted(screens[1], screens));
        Assert.False(CaptureFlash.IsWanted(new Rectangle(0, 0, 3200, 1080), screens));
        Assert.False(CaptureFlash.IsWanted(new Rectangle(5, 5, 0, 40), screens));
    }

    [Fact]
    public void ItIsLeftOutOfPicturesAndTakesNeitherMouseNorKeyboard()
    {
        using var pixels = new PerMonitorDpiScope();
        nint handle;
        using (var window = new CaptureFlash.FlashWindow(Area, null, rounded: false))
        {
            handle = window.Handle;
            Assert.True(window.IsLeftOutOfPictures);
            Assert.True(User32.GetWindowDisplayAffinity(handle, out uint affinity));
            Assert.Equal(User32.WDA_EXCLUDEFROMCAPTURE, affinity);
            Assert.True(User32.GetWindowRect(handle, out var rect));
            Assert.Equal(Area, rect.ToRectangle());
            Assert.False(User32.IsWindowVisible(handle));

            int style = User32.GetWindowLongA(handle, User32.GWL_EXSTYLE);
            foreach (int wanted in (int[])[User32.WS_EX_TRANSPARENT, User32.WS_EX_LAYERED, User32.WS_EX_NOACTIVATE, User32.WS_EX_TOOLWINDOW, User32.WS_EX_TOPMOST])
                Assert.NotEqual(0, style & wanted);
        }
        Assert.False(User32.IsWindow(handle));
    }

    [Fact]
    public void ItHasTheShapeOfTheSelection()
    {
        using var pixels = new PerMonitorDpiScope();
        using (var triangle = new CaptureFlash.FlashWindow(Area, [new(0, 0), new(300, 0), new(0, 200)], rounded: false))
        {
            Assert.True(Covers(triangle.Handle, 20, 20));
            Assert.False(Covers(triangle.Handle, 280, 180));
        }

        using var window = new CaptureFlash.FlashWindow(Area, null, rounded: true);
        Assert.True(Covers(window.Handle, 150, 0));
        Assert.True(Covers(window.Handle, 0, 100));
        Assert.True(Covers(window.Handle, 298, 100));
        foreach (var corner in (Point[])[new(0, 0), new(299, 0), new(0, 199), new(299, 199)])
            Assert.False(Covers(window.Handle, corner.X, corner.Y));
    }

    private static bool Covers(nint window, int x, int y)
    {
        nint region = CreateRectRgn(0, 0, 0, 0);
        try
        {
            Assert.NotEqual(0, GetWindowRgn(window, region));
            return PtInRegion(region, x, y);
        }
        finally
        {
            DeleteObject(region);
        }
    }

    [DllImport("gdi32.dll")]
    private static extern nint CreateRectRgn(int left, int top, int right, int bottom);

    [DllImport("gdi32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool PtInRegion(nint region, int x, int y);

    [DllImport("gdi32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool DeleteObject(nint handle);

    [DllImport("user32.dll")]
    private static extern int GetWindowRgn(nint window, nint region);
}
