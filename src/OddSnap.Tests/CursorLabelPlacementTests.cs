using System.Drawing;
using OddSnap.Capture;
using Xunit;

namespace OddSnap.Tests;

public sealed class CursorLabelPlacementTests
{
    private static readonly Rectangle Screen = new(0, 0, 1920, 1080);
    private static readonly Size Label = new(110, 40);
    private static readonly Size Lens = new(116, 116);

    private static Rectangle Between(Point a, Point b) =>
        Rectangle.FromLTRB(Math.Min(a.X, b.X), Math.Min(a.Y, b.Y), Math.Max(a.X, b.X), Math.Max(a.Y, b.Y));

    [Theory]
    [InlineData(300, 200)]
    [InlineData(-300, 200)]
    [InlineData(300, -200)]
    [InlineData(-300, -200)]
    public void LabelsStayOutsideTheSelection_InEveryDirection(int dx, int dy)
    {
        var start = new Point(960, 540);
        var cursor = start + new Size(dx, dy);
        var selection = Between(start, cursor);
        var label = CursorLabelPlacement.Place(cursor, selection, Label, Screen, 3);
        var lens = CursorLabelPlacement.Place(cursor, selection, Lens, Screen, 12, label);

        Assert.False(label.IntersectsWith(selection));
        Assert.False(lens.IntersectsWith(selection));
        Assert.False(lens.IntersectsWith(label));
        Assert.Equal(dx > 0, label.X > cursor.X);
        Assert.Equal(dy > 0, label.Y > cursor.Y);
        Assert.Equal(dx > 0, lens.X > cursor.X);
        Assert.Equal(dy > 0, lens.Y > cursor.Y);
    }

    [Fact]
    public void LabelsNeverCoverTheCursorOrEachOther_AnywhereOnTheScreen()
    {
        var start = new Point(960, 540);
        for (int x = 0; x < Screen.Width; x += 7)
            for (int y = 0; y < Screen.Height; y += 7)
            {
                var cursor = new Point(x, y);
                var selection = Between(start, cursor);
                var label = CursorLabelPlacement.Place(cursor, selection, Label, Screen, 3);
                var lens = CursorLabelPlacement.Place(cursor, selection, Lens, Screen, 12, label);
                var picker = CursorLabelPlacement.Place(cursor, Rectangle.Empty, new Size(116, 172), Screen, 12);

                Assert.False(label.Contains(cursor) || lens.Contains(cursor) || picker.Contains(cursor), $"covers {cursor}");
                Assert.False(lens.IntersectsWith(label), $"labels overlap at {cursor}");
                Assert.True(Screen.Contains(label) && Screen.Contains(lens) && Screen.Contains(picker), $"off the screen at {cursor}");
            }
    }

    [Fact]
    public void Magnifier_CoversNeitherTheRulerNorItsLabel_AtAnyAngle()
    {
        var from = new Point(960, 540);
        foreach (int length in new[] { 40, 90, 150, 230, 300, 380 })
            for (int degrees = 0; degrees < 360; degrees++)
            {
                float angle = degrees * MathF.PI / 180;
                var to = new Point(from.X + (int)(length * MathF.Cos(angle)), from.Y + (int)(length * MathF.Sin(angle)));
                var label = Rectangle.Round(CursorLabelPlacement.PlaceBesideLine(from, to, new SizeF(220, 28), Screen));
                var lens = CursorLabelPlacement.Place(to, Between(from, to), Lens, Screen, 12, opposite: label);
                Assert.False(lens.IntersectsWith(label), $"on the label at {degrees}, {length} long");
                for (float part = 0; part <= 1; part += 0.02f)
                    Assert.False(lens.Contains(from.X + (int)((to.X - from.X) * part), from.Y + (int)((to.Y - from.Y) * part)), $"on the line at {degrees}, {length} long");
            }
    }

    [Fact]
    public void RulerText_SaysOnlyWhatALineNeeds()
    {
        Assert.Equal(("300 px", ""), RegionOverlayForm.DescribeRuler(new(10, 10), new(310, 10), 1));
        Assert.Equal(("80 px", ""), RegionOverlayForm.DescribeRuler(new(10, 90), new(10, 10), 1));
        var (length, details) = RegionOverlayForm.DescribeRuler(new(0, 100), new(100, 0), 2);
        Assert.Equal("283 px", length);
        Assert.StartsWith("200 \u00d7 200", details);
        Assert.Equal(details, RegionOverlayForm.DescribeRuler(new(100, 0), new(0, 100), 2).Details);
        Assert.StartsWith("100 \u00d7 100   -45", RegionOverlayForm.DescribeRuler(new(0, 0), new(100, 100), 1).Details);
    }

    [Fact]
    public void RulerLabel_NeverTouchesTheLine_AndTurnsAlongWithoutJumping()
    {
        var from = new PointF(960, 540);
        var size = new SizeF(240, 30);
        RectangleF? before = null;
        for (int degrees = 0; degrees <= 720; degrees++)
        {
            float angle = degrees * MathF.PI / 180;
            var to = new PointF(from.X + 300 * MathF.Cos(angle), from.Y + 300 * MathF.Sin(angle));
            var label = CursorLabelPlacement.PlaceBesideLine(from, to, size, Screen);
            for (float part = 0; part <= 1; part += 0.02f)
                Assert.False(label.Contains(from.X + (to.X - from.X) * part, from.Y + (to.Y - from.Y) * part), $"on the line at {degrees}");
            if (before is { } old)
                Assert.True(Math.Abs(label.X - old.X) < 12 && Math.Abs(label.Y - old.Y) < 12, $"jumps at {degrees}");
            before = label;
        }
    }
}
