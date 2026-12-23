using System.Drawing;
using OddSnap.Capture;
using Xunit;

namespace OddSnap.Tests;

public sealed class SelectionDimTests
{
    private static readonly Rectangle Screen = new(0, 0, 60, 40);

    [Theory]
    [InlineData(10, 10, 20, 15)]
    [InlineData(0, 0, 30, 40)]
    [InlineData(-5, -5, 20, 20)]
    [InlineData(0, 0, 60, 40)]
    [InlineData(0, 0, 0, 0)]
    public void OnlyTheSelectionStaysAsItIs(int x, int y, int width, int height)
    {
        var selection = new Rectangle(x, y, width, height);
        using var picture = new Bitmap(Screen.Width, Screen.Height);
        using (var g = Graphics.FromImage(picture))
        {
            g.Clear(Color.White);
            SelectionFrameRenderer.DimAround(g, selection, Screen);
        }

        int dark = 255 - SelectionFrameRenderer.DimAlpha;
        for (int py = 0; py < Screen.Height; py++)
            for (int px = 0; px < Screen.Width; px++)
                Assert.InRange(picture.GetPixel(px, py).R - (selection.Contains(px, py) ? 255 : dark), -1, 1);
    }

    [Fact]
    public void TheFrameCoversNothingThatIsCaptured()
    {
        var selection = new Rectangle(10, 10, 20, 15);
        using var picture = new Bitmap(Screen.Width, Screen.Height);
        using (var g = Graphics.FromImage(picture))
        {
            g.Clear(Color.White);
            SelectionFrameRenderer.DrawFrame(g, selection, Screen);
        }

        for (int py = selection.Top; py < selection.Bottom; py++)
            for (int px = selection.Left; px < selection.Right; px++)
                Assert.Equal(Color.White.ToArgb(), picture.GetPixel(px, py).ToArgb());
        // The line is white, so on white its dark edge is what shows.
        Assert.Contains(Enumerable.Range(0, selection.Left), px => picture.GetPixel(px, selection.Top).ToArgb() != Color.White.ToArgb());
    }

    [Fact]
    public void AFrameAlongTheScreenEdgeCanStillBeSeen()
    {
        using var picture = new Bitmap(Screen.Width, Screen.Height);
        using (var g = Graphics.FromImage(picture))
        {
            g.Clear(Color.White);
            SelectionFrameRenderer.DrawFrame(g, Screen, Screen);
        }

        Assert.NotEqual(Color.White.ToArgb(), picture.GetPixel(0, 20).ToArgb());
        Assert.NotEqual(Color.White.ToArgb(), picture.GetPixel(Screen.Width - 1, 20).ToArgb());
    }

    [Fact]
    public void NothingLiesOverARecordingAndOtherMonitorsStayBright()
    {
        var left = new Rectangle(0, 0, 1920, 1080);
        var right = new Rectangle(1920, 0, 1280, 1024);
        var area = new Rectangle(300, 200, 800, 600);

        var panes = RecordingSurroundings.PanesAround(area, [left, right]).ToArray();

        Assert.All(panes, pane => Assert.False(pane.IntersectsWith(area)));
        Assert.All(panes, pane => Assert.False(pane.IntersectsWith(right)));
        Assert.Equal((long)left.Width * left.Height - area.Width * area.Height, panes.Sum(pane => (long)pane.Width * pane.Height));
        Assert.Empty(RecordingSurroundings.PanesAround(left, [left, right]));
    }
}
