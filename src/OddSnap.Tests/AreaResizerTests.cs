using System.Drawing;
using System.Windows.Forms;
using OddSnap.Capture;
using Xunit;

namespace OddSnap.Tests;

public sealed class AreaResizerTests
{
    private static readonly Rectangle Screen = new(0, 0, 1920, 1080);

    private static Rectangle Drag(Rectangle area, Point from, Point to)
    {
        var resizer = new AreaResizer(area, Screen);
        Assert.True(resizer.Begin(from));
        resizer.DragTo(to);
        resizer.End();
        Assert.False(resizer.IsDragging);
        return resizer.Area;
    }

    [Fact]
    public void CornersEdgesAndTheInsideDoWhatTheyLookLike()
    {
        var area = new Rectangle(100, 100, 400, 300);
        Assert.Equal(Rectangle.FromLTRB(60, 80, 500, 400), Drag(area, new(100, 100), new(60, 80)));
        Assert.Equal(Rectangle.FromLTRB(100, 100, 550, 430), Drag(area, new(500, 400), new(550, 430)));
        Assert.Equal(Rectangle.FromLTRB(100, 100, 450, 400), Drag(area, new(498, 250), new(448, 700)));
        Assert.Equal(Rectangle.FromLTRB(100, 150, 500, 400), Drag(area, new(300, 100), new(10, 150)));
        Assert.Equal(new Rectangle(130, 90, 400, 300), Drag(area, new(300, 250), new(330, 240)));
    }

    [Fact]
    public void ItStaysOnTheScreenAndNeverTurnsInsideOut()
    {
        var area = new Rectangle(100, 100, 400, 300);
        Assert.Equal(new Rectangle(1520, 780, 400, 300), Drag(area, new(300, 250), new(9000, 9000)));
        Assert.Equal(Rectangle.FromLTRB(0, 0, 500, 400), Drag(area, new(100, 100), new(-50, -50)));
        Assert.Equal(new Rectangle(484, 384, 16, 16), Drag(area, new(100, 100), new(900, 900)));
        Assert.Equal(new Rectangle(0, 0, 1920, 1080), new AreaResizer(new(-8, -8, 1936, 1096), Screen).Area);
        // Smaller than usual, because it was chosen that way.
        Assert.Equal(new Rectangle(100, 100, 12, 11), Drag(new(100, 100, 12, 11), new(111, 110), new(90, 90)));
    }

    [Fact]
    public void AnythingElseIsOutside()
    {
        var resizer = new AreaResizer(new(100, 100, 400, 300), Screen);
        Assert.False(resizer.Begin(new(700, 700)));
        Assert.False(resizer.IsDragging);
        // Even a small area can be moved by its middle.
        Assert.Equal(AreaResizer.Grip.Inside, new AreaResizer(new(100, 100, 20, 20), Screen).GripAt(new(110, 110)));
    }

    [Fact]
    public void ArrowKeysMoveOrResizeByOnePixel()
    {
        var resizer = new AreaResizer(new(100, 100, 400, 300), Screen);
        var left = AreaResizer.StepFor(Keys.Left)!.Value;
        resizer.Nudge(left.X, left.Y, resize: false);
        Assert.Equal(new Rectangle(99, 100, 400, 300), resizer.Area);
        resizer.Nudge(left.X, left.Y, resize: true);
        Assert.Equal(new Rectangle(99, 100, 399, 300), resizer.Area);
        Assert.Null(AreaResizer.StepFor(Keys.A));
    }

    [Fact]
    public void TheBarStaysOnTheScreenItIsDraggedTo()
    {
        var second = new Rectangle(1920, 0, 1280, 720);
        Assert.Equal(new Rectangle(2900, 680, 300, 40), CaptureControlBar.KeepInside(new(3100, 900, 300, 40), second));
        Assert.Equal(new Rectangle(2000, 50, 300, 40), CaptureControlBar.KeepInside(new(2000, 50, 300, 40), second));
    }
}
