using System.Drawing;
using OddSnap.Capture;
using Xunit;

namespace OddSnap.Tests;

public sealed class FullscreenAppTests
{
    [Theory]
    [InlineData(1920, 0, 2560, 1440, true)]
    [InlineData(1912, -8, 2576, 1456, true)] // a border just outside the monitor
    [InlineData(1920, 0, 2560, 1400, false)] // above the taskbar
    [InlineData(0, 0, 1920, 1080, false)] // fills the other monitor
    public void OnlyAWindowOverTheWholeMonitorIsFullscreen(int x, int y, int width, int height, bool expected) =>
        Assert.Equal(expected, FullscreenApp.Fills(new Rectangle(x, y, width, height), new Rectangle(1920, 0, 2560, 1440)));

    [Fact]
    public void ABlackGameIsNoticedNextToAMonitorThatIsNotBlack()
    {
        using var desktop = new Bitmap(200, 100);
        using (var g = Graphics.FromImage(desktop))
        {
            g.Clear(Color.White);
            g.FillRectangle(Brushes.Black, 100, 0, 100, 100);
        }

        Assert.True(ScreenCapture.IsLikelyInvalidCapture(desktop, new Rectangle(100, 0, 100, 100)));
        Assert.False(ScreenCapture.IsLikelyInvalidCapture(desktop, new Rectangle(0, 0, 100, 100)));
        Assert.False(ScreenCapture.IsLikelyInvalidCapture(desktop, new Rectangle(0, 0, 200, 100)));
    }
}
