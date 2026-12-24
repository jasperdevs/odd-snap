using System.Drawing;
using OddSnap.Platform.Linux;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Desktop.Tests;

public sealed class LinuxPicturesTests
{
    [Theory]
    [InlineData(4, new byte[] { 30, 20, 10, 0 })] // blue first, and nothing for how see-through it is
    [InlineData(6, new byte[] { 30, 20, 10, 255 })]
    [InlineData(18, new byte[] { 10, 20, 30, 255 })] // red first
    public void KdePictures_HaveTheRightColors(uint format, byte[] pixel)
    {
        // Two rows, with four bytes after each that don't belong to the picture.
        byte[] pixels = [.. pixel, .. pixel, 9, 9, 9, 9, .. pixel, .. pixel, 9, 9, 9, 9];
        using var picture = KdePictures.Read(pixels, 2, 2, 12, format);

        Assert.NotNull(picture);
        foreach (var (x, y) in new[] { (0, 0), (1, 0), (0, 1), (1, 1) })
            Assert.Equal(Color.FromArgb(255, 10, 20, 30).ToArgb(), picture.GetPixel(x, y).ToArgb());
    }

    [Fact]
    public void KdePictures_InAnotherFormat_AreLeftToThePortal() => Assert.Null(KdePictures.Read(new byte[8], 1, 1, 8, 26));

    [Fact]
    public void DimmedPane_HasARoundHoleForTheBar()
    {
        var pane = new Rectangle(100, 50, 200, 100);
        var bar = new Rectangle(150, 70, 80, 40);
        var parts = LinuxDesktop.Around(bar, 10, pane).ToList();

        bool IsCovered(int x, int y) => parts.Exists(part => part.Contains(x - pane.X, y - pane.Y));
        Assert.True(IsCovered(pane.Left, pane.Top));
        Assert.True(IsCovered(pane.Right - 1, pane.Bottom - 1));
        Assert.True(IsCovered(bar.Left, bar.Top)); // outside of the round corner
        Assert.False(IsCovered(bar.Left + 10, bar.Top));
        Assert.False(IsCovered(bar.Left, bar.Top + 20));
        Assert.False(IsCovered(bar.Right - 1, bar.Top + 20));
        Assert.True(IsCovered(bar.Right, bar.Top + 20));
        // Nothing twice, and nothing left out.
        int hole = Enumerable.Range(pane.Top, pane.Height).Sum(y => Enumerable.Range(pane.Left, pane.Width).Count(x => !IsCovered(x, y)));
        Assert.Equal(pane.Width * pane.Height - hole, parts.Sum(part => part.Width * part.Height));
    }
}
