using System.Drawing;
using OddSnap.Capture;
using Xunit;

namespace OddSnap.Tests;

public class ArrowShadowTests
{
    [Fact]
    public void CurvedArrow_LooksTheSameAfterALongerOne()
    {
        List<Point> small = [new(40, 40), new(80, 140), new(150, 100), new(210, 160), new(260, 90)];
        using var first = Draw(small);
        using var longer = Draw(Enumerable.Range(0, 60).Select(i => new Point(10 + i * 4, 100 + (int)(80 * Math.Sin(i / 4d)))).ToList());
        using var again = Draw(small);

        for (int y = 0; y < first.Height; y++)
        {
            for (int x = 0; x < first.Width; x++)
                Assert.Equal(first.GetPixel(x, y), again.GetPixel(x, y));
        }
    }

    private static Bitmap Draw(List<Point> points)
    {
        var bitmap = new Bitmap(300, 200);
        using var g = Graphics.FromImage(bitmap);
        g.Clear(Color.White);
        SketchRenderer.DrawCurvedArrow(g, points, Color.Red, 1, strokeShadow: true);
        return bitmap;
    }
}
