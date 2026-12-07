using System.Drawing;
using OddSnap.Models;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

public class BackdropRendererTests
{
    [Theory]
    [InlineData(BackdropShape.Square, 1)]
    [InlineData(BackdropShape.Widescreen16x9, 16d / 9)]
    [InlineData(BackdropShape.Portrait9x16, 9d / 16)]
    public void TheBackgroundGrowsToTheShapeAndTheScreenshotKeepsItsSize(BackdropShape shape, double ratio)
    {
        var (canvas, picture) = BackdropRenderer.Measure(new Size(800, 500), new BackdropStyle { Shape = shape, Padding = 5 });
        Assert.Equal(new Size(800, 500), picture.Size);
        Assert.Equal(ratio, (double)canvas.Width / canvas.Height, 2);
        Assert.True(picture.Left >= 40 && picture.Top >= 40);
        Assert.Equal(picture.Left, canvas.Width - picture.Right, 1.0);
    }

    [Fact]
    public void EveryScreenshotPixelSurvivesUntouched()
    {
        using var source = new Bitmap(60, 40);
        for (int y = 0; y < source.Height; y++)
            for (int x = 0; x < source.Width; x++)
                source.SetPixel(x, y, Color.FromArgb(x * 4, y * 6, (x ^ y) & 1) is var color ? Color.FromArgb(255, color) : default);

        foreach (double corners in new[] { 0d, 20 })
        {
            var style = new BackdropStyle { Corners = corners };
            using var result = BackdropRenderer.Render(source, style);
            var at = BackdropRenderer.Measure(source.Size, style).Picture;
            for (int y = 4; y < source.Height - 4; y++)
                for (int x = 4; x < source.Width - 4; x++)
                    Assert.Equal(source.GetPixel(x, y).ToArgb(), result.GetPixel(at.X + x, at.Y + y).ToArgb());
        }
    }

    [Fact]
    public void NoBackgroundStaysTransparent()
    {
        using var source = new Bitmap(60, 40);
        using var result = BackdropRenderer.Render(source, new BackdropStyle { Background = BackdropStyle.Transparent, Shadow = 0, Padding = 10 });
        Assert.Equal(0, result.GetPixel(1, 1).A);
    }

    [Theory]
    [InlineData("a look from a newer version")]
    [InlineData(BackdropStyle.OwnImage)] // the file is gone
    public void AnUnknownBackgroundFallsBackToAColor(string background)
    {
        using var source = new Bitmap(60, 40);
        using var result = BackdropRenderer.Render(source, new BackdropStyle { Background = background, ImagePath = @"C:\gone.png" });
        Assert.Equal(255, result.GetPixel(1, 1).A);
    }
}
