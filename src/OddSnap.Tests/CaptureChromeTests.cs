using System.Drawing;
using OddSnap.Capture;
using OddSnap.Models;
using OddSnap.Presentation;
using OddSnap.UI;
using OddSnap.UI.Controls;
using Xunit;
using MediaColor = System.Windows.Media.Color;

namespace OddSnap.Tests;

public sealed class CaptureChromeTests
{
    private static readonly Size Bar = new(360, 48);

    [Fact]
    public void ControlBar_SitsAboveTheRegionWhenThereIsRoom()
    {
        var region = new Rectangle(400, 300, 600, 400);
        var bar = CaptureControlBar.GetPlacement(region, new Rectangle(0, 0, 1920, 1080), Bar, gap: 14, edge: 12);

        Assert.Equal(new Rectangle(520, 238, 360, 48), bar);
    }

    [Theory]
    [InlineData(0, 0, 900, 500)]
    [InlineData(1400, 0, 520, 1080)]
    [InlineData(0, 0, 1920, 1000)]
    public void ControlBar_AvoidsTheRegionAndStaysOnScreen(int x, int y, int width, int height)
    {
        var screen = new Rectangle(0, 0, 1920, 1080);
        var region = new Rectangle(x, y, width, height);
        var bar = CaptureControlBar.GetPlacement(region, screen, Bar, gap: 14, edge: 12);

        Assert.True(screen.Contains(bar));
        Assert.False(bar.IntersectsWith(region));
    }

    [Fact]
    public void ControlBar_UsesTheMonitorOfTheRegionEvenLeftOfThePrimary()
    {
        var screen = new Rectangle(-1920, -200, 1920, 1080);
        var bar = CaptureControlBar.GetPlacement(new Rectangle(-1900, -200, 700, 500), screen, Bar, gap: 14, edge: 12);

        Assert.True(screen.Contains(bar));
    }

    [Theory]
    [InlineData(0x59, 0x59, 0x59, true)]
    [InlineData(0xFF, 0xD7, 0x00, false)]
    public void UnreadableAccent_IsShiftedUntilButtonTextIsLegible(byte r, byte g, byte b, bool dark)
    {
        var text = dark ? MediaColor.FromRgb(0, 0, 0) : MediaColor.FromRgb(255, 255, 255);
        var accent = Theme.EnsureReadableAccent(MediaColor.FromRgb(r, g, b), dark);

        Assert.True(Theme.ContrastRatio(accent, text) >= 5);
    }

    [Theory]
    [InlineData(0x4C, 0xC2, 0xFF, true)]
    [InlineData(0x00, 0x67, 0xC0, false)]
    public void WindowsBlueAccent_IsUnchanged(byte r, byte g, byte b, bool dark)
    {
        var accent = MediaColor.FromRgb(r, g, b);
        Assert.Equal(accent, Theme.EnsureReadableAccent(accent, dark));
    }

    [Fact]
    public void TutorialStills_BelongToTheirStep()
    {
        for (int step = 0; step < CaptureDemo.StepCount; step++)
        {
            Assert.Equal(step, CaptureDemo.GetStep(CaptureDemo.StepStarts[step]));
            Assert.Equal(step, CaptureDemo.GetStep(CaptureDemo.GetStillTime(step)));
        }
    }

    [Fact]
    public void ToolEnabledState_FollowsDefaultsAndSettings()
    {
        var settings = new AppSettings { EnabledTools = null };
        Assert.True(ToolListBuilder.IsToolEnabled(settings, "draw"));

        settings.EnabledTools = ["rect"];
        Assert.True(ToolListBuilder.IsToolEnabled(settings, "rect"));
        Assert.False(ToolListBuilder.IsToolEnabled(settings, "draw"));
    }
}
