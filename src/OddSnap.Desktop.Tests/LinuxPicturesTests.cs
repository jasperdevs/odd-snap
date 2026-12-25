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
    public void ARecordingOverTwoMonitors_IsPutTogetherFromBoth()
    {
        var (left, right) = (new Rectangle(0, 0, 1600, 1000), new Rectangle(1600, 0, 1280, 800));
        var area = new Rectangle(1400, 100, 500, 300);
        PipeWireStream.Part[] parts = [new(41, left, Rectangle.Intersect(area, left)), new(42, right, Rectangle.Intersect(area, right))];

        string both = string.Join(' ', PipeWireStream.Steps(5, parts, area));
        Assert.Contains("compositor name=all background=transparent sink_0::xpos=0 sink_0::ypos=0 sink_1::xpos=200 sink_1::ypos=0 ! video/x-raw,format=BGRA,width=500,height=300", both);
        Assert.Contains("path=42", both);
        Assert.Contains("videocrop left=0 top=100 right=980 bottom=400", both);

        byte[] picture = [1, 2, 3, 255, 0, 0, 0, 0]; // the second monitor is not there yet
        Assert.False(PipeWireStream.HasAllMonitors(picture, [0, 4]));
        picture[7] = 255;
        Assert.True(PipeWireStream.HasAllMonitors(picture, [0, 4]));

        string one = string.Join(' ', PipeWireStream.Steps(5, parts[..1], parts[0].Visible));
        Assert.Matches("videoflip method=automatic ! videoscale ! .* ! videocrop ", one); // turned first, or it is cut in the wrong place
        Assert.DoesNotContain("compositor", one);
        Assert.Contains("videocrop left=1400 top=100 right=0 bottom=600", one);
    }

    [Fact]
    public void PicturesWithThreeBytesAPixel_AreReadAsSuch()
    {
        using var picture = new Bitmap(3, 2, System.Drawing.Imaging.PixelFormat.Format24bppRgb);
        for (int y = 0; y < 2; y++)
            for (int x = 0; x < 3; x++)
                picture.SetPixel(x, y, Color.FromArgb(10 + x, 20 + y, 30));

        var data = picture.LockBits(new Rectangle(0, 0, 3, 2), System.Drawing.Imaging.ImageLockMode.ReadOnly, System.Drawing.Imaging.PixelFormat.Format24bppRgb);
        var row = new byte[9];
        System.Runtime.InteropServices.Marshal.Copy(data.Scan0 + data.Stride, row, 0, 9);
        picture.UnlockBits(data);

        Assert.Equal([30, 21, 10, 30, 21, 11, 30, 21, 12], row);
    }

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
