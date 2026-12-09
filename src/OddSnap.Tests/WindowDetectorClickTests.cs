using System.Drawing;
using OddSnap.Capture;
using Xunit;

namespace OddSnap.Tests;

public sealed class WindowDetectorClickTests
{
    private static readonly Rectangle Outlined = new(803, 72, 1062, 778);

    [Fact]
    public void AClickTakesTheWindowThatWasOutlined()
        => Assert.Equal(Outlined, WindowDetector.ClickedWindow(Outlined, new Point(1000, 400)));

    [Fact]
    public void WithoutAnOutlineAClickTakesTheWholeScreen()
        => Assert.True(WindowDetector.ClickedWindow(Rectangle.Empty, new Point(1000, 400)).IsEmpty);

    [Fact]
    public void ReleasingOutsideTheOutlineTakesTheWholeScreen()
        => Assert.True(WindowDetector.ClickedWindow(Outlined, new Point(100, 900)).IsEmpty);
}
