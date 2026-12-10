using System.Drawing;
using OddSnap.Models;
using Xunit;

namespace OddSnap.Tests;

public class DrawingTurnTests
{
    [Fact]
    public void Turn_IsClockwiseOnTheScreen()
    {
        var turned = DrawingTurn.Turn(new PointF(10, 0), PointF.Empty, 90);
        Assert.Equal(0, turned.X, 3);
        Assert.Equal(10, turned.Y, 3);
    }

    [Fact]
    public void BoundsOf_AQuarterTurnSwapsWidthAndHeight()
    {
        var bounds = DrawingTurn.BoundsOf(new Rectangle(0, 0, 100, 20), 90);
        Assert.Equal(new Rectangle(40, -40, 20, 100), bounds);
    }

    [Theory]
    [InlineData(0, -50, 0)]    // straight above: upright
    [InlineData(50, 0, 90)]
    [InlineData(1, -50, 0)]    // nearly upright snaps
    [InlineData(-50, 0, -90)]
    [InlineData(50, -50, 45)]
    public void Angle_FollowsTheHandle(int x, int y, float expected) =>
        Assert.Equal(expected, DrawingTurn.Angle(PointF.Empty, new PointF(x, y), inSteps: false), 3);

    [Fact]
    public void Angle_WithShiftGoesInStepsOfFifteen() =>
        Assert.Equal(30, DrawingTurn.Angle(PointF.Empty, new PointF(30, -45), inSteps: true), 3);

    [Theory]
    [InlineData(0f)]
    [InlineData(30f)]
    [InlineData(90f)]
    [InlineData(-135f)]
    public void Resize_KeepsTheOppositeCornerInPlace(float degrees)
    {
        var old = new Rectangle(100, 100, 200, 80);
        // Bottom right corner, dragged.
        var next = DrawingTurn.Resize(old, degrees, left: false, top: false, new Point(0, 0), new Point(37, 21), keepShape: false);

        var was = DrawingTurn.Turn(old.Location, DrawingTurn.Middle(old), degrees);
        var now = DrawingTurn.Turn(next.Location, DrawingTurn.Middle(next), degrees);
        Assert.InRange(Math.Abs(was.X - now.X), 0, 1);
        Assert.InRange(Math.Abs(was.Y - now.Y), 0, 1);
        Assert.NotEqual(old.Size, next.Size);
    }

    [Fact]
    public void Resize_ATurnedBoxGrowsAlongItsOwnSides()
    {
        // Turned a quarter, its width runs down the screen: dragging down makes it wider, not taller.
        var next = DrawingTurn.Resize(new Rectangle(0, 0, 100, 40), 90, left: false, top: false, new Point(0, 0), new Point(0, 30), keepShape: false);
        Assert.Equal(new Size(130, 40), next.Size);
    }

    [Fact]
    public void Mirroring_TurnsTheOtherWay()
    {
        var box = new RectShapeAnnotation(new Rectangle(10, 10, 50, 20), Color.Red) { Rotation = 30 };
        var flipped = DrawingTransform.Apply(box, p => new PointF(200 - p.X, p.Y), 1f, _ => box.Rect);
        Assert.Equal(-30, flipped!.Rotation);
    }

    [Fact]
    public void Select_IsFirstAndOnTheToolbar()
    {
        Assert.Equal("select", ToolDef.DefaultToolbarOrderIds()[0]);
        Assert.Contains("select", ToolDef.DefaultPinnedToolbarIds());
    }
}
