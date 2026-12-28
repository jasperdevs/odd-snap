using System.Drawing;
using System.IO;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

public class StickerDocumentTests
{
    /// <summary>A green picture of which only the left half, in red, was cut out.</summary>
    private static StickerDocument Create(Size? cutoutSize = null)
    {
        using var picture = new Bitmap(100, 60);
        using (var g = Graphics.FromImage(picture))
            g.Clear(Color.Green);
        var size = cutoutSize ?? picture.Size;
        using var cutout = new Bitmap(size.Width, size.Height);
        using (var g = Graphics.FromImage(cutout))
            g.FillRectangle(Brushes.Red, 0, 0, size.Width / 2, size.Height);
        return StickerDocument.Create(picture, cutout, outline: false, shadow: false)!;
    }

    [Fact]
    public void BringingBackUsesThePictureAndKeepsTheCutout()
    {
        var sticker = Create();
        Assert.Equal(0, sticker[75, 30]);

        sticker.Stroke(new PointF(20, 30), new PointF(75, 30), 10, bringBack: true);

        using var result = sticker.Render();
        Assert.Equal(Color.Green.ToArgb(), result.GetPixel(75, 30).ToArgb());
        Assert.Equal(Color.Red.ToArgb(), result.GetPixel(20, 30).ToArgb());
        Assert.Equal(0, result.GetPixel(75, 5).A);
    }

    [Fact]
    public void ErasingStaysInsideTheBrushAndThePicture()
    {
        var sticker = Create();
        var changed = sticker.Dab(new PointF(2, 2), 8, bringBack: false);
        Assert.Equal(0, sticker[2, 2]);
        Assert.Equal(255, sticker[30, 30]);
        Assert.Equal(Point.Empty, changed.Location);
        Assert.True(sticker.Dab(new PointF(-500, -500), 8, bringBack: false).IsEmpty);
    }

    [Fact]
    public void WithoutThePictureOnlyWhatWasThereComesBack()
    {
        using var rendered = Create().Render();
        var sticker = StickerDocument.FromSticker(rendered);
        sticker.Dab(new PointF(20, 30), 10, bringBack: false);
        sticker.Stroke(new PointF(20, 30), new PointF(80, 30), 10, bringBack: true);
        Assert.False(sticker.HasSource);
        Assert.Equal(255, sticker[20, 30]);
        Assert.Equal(0, sticker[80, 30]);
    }

    [Fact]
    public void SavingKeepsEverything()
    {
        var sticker = Create();
        sticker.Outline = true;
        sticker.Dab(new PointF(80, 30), 6, bringBack: true);
        using var stream = new MemoryStream();
        sticker.Write(stream, "a.png");
        stream.Position = 0;

        var read = StickerDocument.Read(stream);
        Assert.Equal(sticker.CopyMask(), read.CopyMask());
        Assert.Equal(sticker.Source, read.Source);
        Assert.True(read is { Outline: true, Shadow: false, HasSource: true });
    }

    [Theory]
    [InlineData(false)]
    [InlineData(true)]
    public void PicturesKeepEveryPixel(bool writtenBefore)
    {
        using var picture = DrawingTests.Noise(41, 150);
        using var cutout = DrawingTests.Noise(41, 150);
        cutout.RotateFlip(RotateFlipType.RotateNoneFlipX);
        var sticker = StickerDocument.Create(picture, cutout, outline: false, shadow: false)!;
        using var stream = new MemoryStream();
        sticker.Write(stream, null);
        foreach (var (name, stored) in new[] { ("source.png", picture), ("cutout.png", cutout) })
        {
            stream.Position = 0;
            if (writtenBefore)
                DrawingTests.StoreLikeBefore(stream, name, stored);
            else
                DrawingTests.AssertStoredFast(stream, name, stored, keepInches: false);
        }

        stream.Position = 0;
        var read = StickerDocument.Read(stream);
        var all = new Rectangle(0, 0, 41, 150);
        Assert.Equal(sticker.Source, read.Source);
        Assert.Equal(sticker.ReadResult(all, premultiplied: false), read.ReadResult(all, premultiplied: false));
    }

    [Fact]
    public void CutoutsOfAnotherSizeAreScaledAndOtherShapesRefused()
    {
        Assert.Equal((100, 60), (Create(new Size(50, 30)).Width, Create(new Size(50, 30)).Height));
        Assert.Null(Create(new Size(60, 60)));
    }
}
