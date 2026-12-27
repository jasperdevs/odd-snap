using System.Drawing;
using OddSnap.Capture;
using OddSnap.UI;
using Xunit;

namespace OddSnap.Desktop.Tests;

/// <summary>When there is a flash, and what the system is asked for. OddSnap.SystemCheck looks at real ones.</summary>
public class CaptureFlashTests
{
    private static readonly Rectangle Area = new(120, 80, 300, 200);

    private static void WithMotion(Action<QuietDesktop> test) => AppThread.Run(() =>
    {
        AppThread.UseLook(mac: false, dark: true);
        var quiet = AppThread.Quiet;
        quiet.ReducesMotion = Motion.Disabled = false;
        quiet.Flashes.Clear();
        try
        {
            test(quiet);
        }
        finally
        {
            CaptureFlash.End();
            quiet.OnFlash = null;
            quiet.ReducesMotion = true;
        }
    });

    [Fact]
    public void TheSystemGetsTheSameFlashAsOnWindows() => WithMotion(quiet =>
    {
        CaptureFlash.Show(Area, isWindow: true);
        var flash = Assert.Single(quiet.Flashes);
        Assert.Equal((Area, null, true, CaptureFlash.Length), (flash.Area, flash.Outline, flash.IsWindow, flash.Length));
        Assert.Equal(0.18, flash.Level(TimeSpan.Zero), 3);
        Assert.InRange(flash.Level(flash.Length / 2), 0.05, 0.07);
        Assert.Equal(0, flash.Level(flash.Length));
    });

    [Fact]
    public void AFreehandSelectionGivesItsShape() => WithMotion(quiet =>
    {
        Point[] outline = [new(0, 0), new(300, 0), new(0, 200)];
        CaptureFlash.Show(Area, outline);
        CaptureFlash.Show(Area, outline[..2]); // no shape yet
        Assert.Equal([outline, null], quiet.Flashes.Select(flash => flash.Outline));
    });

    [Fact]
    public void AWholeScreenAndReducedAnimationsDoNotFlash() => WithMotion(quiet =>
    {
        CaptureFlash.Show(quiet.Monitors[0].Bounds);
        quiet.ReducesMotion = true;
        CaptureFlash.Show(Area);
        quiet.ReducesMotion = false;
        Motion.Disabled = true;
        CaptureFlash.Show(Area);
        Motion.Disabled = false;
        Assert.Empty(quiet.Flashes);
    });

    [Fact]
    public void ItEndsBeforeTheNextPicture() => WithMotion(quiet =>
    {
        CaptureFlash.Show(Area);
        var flash = Assert.Single(quiet.Flashes);
        Assert.False(flash.HasEnded);
        ScreenCapture.CaptureRegion(new Rectangle(0, 0, 50, 50)).Dispose();
        Assert.True(flash.HasEnded);
    });

    [Fact]
    public void AProblemWithItDoesNotStopTheScreenshot() => WithMotion(quiet =>
    {
        quiet.OnFlash = () => throw new InvalidOperationException("no window");
        CaptureFlash.Show(Area);
        Assert.Empty(quiet.Flashes);
    });
}
