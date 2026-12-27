using System.Drawing;
using System.Windows.Forms;
using OddSnap.Capture;
using OddSnap.Models;
using Xunit;

namespace OddSnap.Tests;

/// <summary>From the shortcut to the capture screen.</summary>
[Collection(nameof(LargeCaptureTests))] // alone: there is one overlay at a time
public sealed class OpenCaptureTests
{
    private static readonly Size Small = new(640, 480);

    // The first shortcut after the start once did nothing: the overlay that only warms things up took it.
    [Fact]
    public void OnlyAnOverlayThatWillBeShownTakesTheShortcuts() => LargeCaptureTests.OnWindowThread(() =>
    {
        using var overlay = new RegionOverlayForm(LargeCaptureTests.Picture(Small), new Rectangle(Point.Empty, Small));
        _ = overlay.Handle;
        Assert.False(RegionOverlayForm.TrySwitchCurrentOverlayMode(CaptureMode.Ocr));

        overlay.TakeShortcuts();
        Assert.True(RegionOverlayForm.TrySwitchCurrentOverlayMode(CaptureMode.Ocr));
        Assert.Equal(CaptureMode.Ocr, overlay.CurrentMode);

        overlay.Dispose();
        Assert.False(RegionOverlayForm.TrySwitchCurrentOverlayMode(CaptureMode.Ocr));
    });

    [Theory]
    [InlineData(true)]
    [InlineData(false)]
    public void EscapeWhileItOpensClosesItBeforeAnythingIsSeen(bool pressed) => LargeCaptureTests.OnWindowThread(() =>
    {
        int cancelled = 0, closed = 0;
        using var overlay = new RegionOverlayForm(LargeCaptureTests.Picture(Small), new Rectangle(Point.Empty, Small)) { EscapePressed = () => pressed };
        overlay.SelectionCancelled += () => cancelled++;
        overlay.FormClosed += (_, _) => closed++;
        overlay.Show();
        Application.DoEvents();
        Application.DoEvents();

        Assert.Equal(pressed ? (1, 1) : (0, 0), (cancelled, closed));
        Assert.Equal(!pressed, overlay.Visible);
        Assert.Equal(pressed ? 0 : 1, overlay.OwnedForms.Length); // the toolbar
    });

    [Fact]
    public void TheWholeScreenIsPaintedOnceWhileItOpens() => LargeCaptureTests.OnWindowThread(() =>
    {
        using var picture = LargeCaptureTests.Picture(Small);
        using var overlay = new RegionOverlayForm(picture, new Rectangle(Point.Empty, Small), CaptureMode.Rectangle, WindowDetectionMode.Off, CenterSelectionAspectRatio.Free) { EscapePressed = () => false };
        int whole = 0;
        overlay.Invalidated += (_, e) => whole += e.InvalidRect.Size == overlay.ClientSize ? 1 : 0;
        overlay.Shown += (_, _) => whole = 0; // the picture has just been painted
        overlay.Show();
        Application.DoEvents();
        Assert.Single(overlay.OwnedForms);
        Assert.Equal(0, whole);
    });
}
