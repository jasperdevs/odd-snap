using System.Drawing;
using System.Drawing.Imaging;
using OddSnap.Capture;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

public sealed class WindowShapeTests
{
    [Fact]
    public void OnlyTheCornersBecomeSeeThrough()
    {
        using var picture = Solid(200, 120, Color.FromArgb(255, 40, 90, 200));
        // The window alone, as Windows hands it over: an empty edge around it, a missing corner pixel, one
        // that is half there, and a hole in the middle that means nothing.
        using var alone = Solid(204, 124, Color.Transparent);
        using (var g = Graphics.FromImage(alone))
            g.FillRectangle(Brushes.White, 2, 2, 200, 120);
        alone.SetPixel(2, 2, Color.FromArgb(0, 0, 0, 0));
        alone.SetPixel(3, 2, Color.FromArgb(128, 64, 32, 16)); // already multiplied: half of (128, 64, 32)
        alone.SetPixel(100, 60, Color.FromArgb(0, 0, 0, 0));

        Assert.True(WindowShape.ApplyCorners(picture, alone));

        Assert.Equal(0, picture.GetPixel(0, 0).A);
        var edge = picture.GetPixel(1, 0);
        Assert.Equal(128, edge.A);
        Assert.InRange(edge.R, 126, 128);
        Assert.InRange(edge.G, 62, 64);
        Assert.Equal(Color.FromArgb(255, 40, 90, 200).ToArgb(), picture.GetPixel(100, 60).ToArgb());
        Assert.Equal(Color.FromArgb(255, 40, 90, 200).ToArgb(), picture.GetPixel(5, 5).ToArgb());
    }

    [Fact]
    public void APictureOfAnotherSizeIsLeftAlone()
    {
        using var picture = Solid(200, 120, Color.Red);
        using var alone = Solid(180, 120, Color.White);
        alone.SetPixel(0, 0, Color.Transparent);

        Assert.False(WindowShape.ApplyCorners(picture, alone));
        Assert.Equal(255, picture.GetPixel(0, 0).A);
    }

    [Fact]
    public void WhatIsSeeThroughIsCopiedOnWhiteForProgramsThatShowItBlack()
    {
        using var window = Solid(60, 40, Color.Blue);
        Assert.False(ClipboardService.HasSeeThroughCorner(window));
        window.SetPixel(59, 39, Color.Transparent);
        Assert.True(ClipboardService.HasSeeThroughCorner(window));

        using var copied = ClipboardService.OnWhite(window);
        Assert.Equal(Color.White.ToArgb(), copied.GetPixel(59, 39).ToArgb());
        Assert.Equal(Color.Blue.ToArgb(), copied.GetPixel(10, 10).ToArgb());
    }

    private static Bitmap Solid(int width, int height, Color color)
    {
        var bitmap = new Bitmap(width, height, PixelFormat.Format32bppArgb);
        using var g = Graphics.FromImage(bitmap);
        g.Clear(color);
        return bitmap;
    }
}
