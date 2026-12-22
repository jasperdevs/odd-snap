using System.Drawing;
using OddSnap.Capture;
using OddSnap.Native;
using Xunit;

namespace OddSnap.Tests;

public sealed class EditorWindowTests
{
    [Theory]
    [InlineData(400, 300, 2f)] // twice the room
    [InlineData(100, 300, 0.5f)] // the narrow side decides
    [InlineData(4000, 3000, 4f)] // never larger than the picture is
    [InlineData(201, 150, 1f)] // not blurred for a single pixel
    public void GetFitZoom_ShowsTheWholePicture(int width, int height, float expected) =>
        Assert.Equal(expected, RegionOverlayForm.GetFitZoom(new Rectangle(10, 10, 200, 150), new Size(800, 600), new SizeF(width, height)), 0.01f);

    [Theory]
    [InlineData(0, 0, 13)]
    [InlineData(799, 0, 14)]
    [InlineData(0, 599, 16)]
    [InlineData(799, 599, 17)]
    [InlineData(0, 300, 10)]
    [InlineData(799, 300, 11)]
    [InlineData(400, 0, 12)]
    [InlineData(400, 599, 15)]
    [InlineData(400, 20, 2)]
    [InlineData(400, 300, 1)]
    public void HitTestFrame_KnowsTheEdges(int x, int y, int expected) =>
        Assert.Equal(expected, RegionOverlayForm.HitTestFrame(new Point(x, y), new Size(800, 600), grip: 6, titleHeight: 32));

    [Theory]
    [InlineData(32, 32, 32, 1)]
    [InlineData(48, 32, 32, 1.5)] // made larger in Windows
    [InlineData(32, 64, 32, 2)] // on a monitor with a larger scale than the main one
    [InlineData(48, 64, 64, 1.5)]
    [InlineData(0, 32, 32, 1)]
    public void Pointer_IsDrawnAsLargeAsOnTheScreen(int chosen, int normal, int handed, double expected) =>
        Assert.Equal(expected, ScreenPointer.GetScale(chosen, normal, handed), 3);
}
