using System.Drawing;
using System.Drawing.Imaging;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

public sealed class StickerModelTests
{
    [Fact]
    public void TheSurestPixelIsWhiteAndTheLeastSureBlack()
    {
        using var mask = StickerModel.ToMask([-2f, 0f, 2f, 6f], 2, 2, squash: false);
        Assert.Equal(0, mask.GetPixel(0, 0).R);
        Assert.Equal(63, mask.GetPixel(1, 0).R);
        Assert.Equal(127, mask.GetPixel(0, 1).R);
        Assert.Equal(255, mask.GetPixel(1, 1).R);
    }

    [Fact]
    public void AnAnswerThatStillHasToBeSquashedIsBroughtBetweenNothingAndAll()
    {
        // Far below zero is no, far above is yes, zero is undecided.
        using var mask = StickerModel.ToMask([-20f, 0f, 20f, 20f], 2, 2, squash: true);
        Assert.Equal(0, mask.GetPixel(0, 0).R);
        Assert.InRange(mask.GetPixel(1, 0).R, 126, 128);
        Assert.Equal(255, mask.GetPixel(0, 1).R);
    }

    [Fact]
    public void AnAnswerThatIsTheSameEverywhereCutsNothingOut()
    {
        using var mask = StickerModel.ToMask([0.5f, 0.5f, 0.5f, 0.5f], 2, 2, squash: false);
        Assert.Equal(0, mask.GetPixel(1, 1).R);
    }

    [Fact]
    public void ThePictureIsAsSeeThroughAsTheMaskIsDark()
    {
        using var picture = new Bitmap(40, 20, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(picture))
            g.Clear(Color.FromArgb(255, 200, 100, 50));
        // The left half is the subject.
        using var mask = new Bitmap(40, 20, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(mask))
        {
            g.Clear(Color.Black);
            g.FillRectangle(Brushes.White, 0, 0, 20, 20);
        }

        using var cut = StickerModel.Cut(picture, mask);
        Assert.Equal(Color.FromArgb(255, 200, 100, 50).ToArgb(), cut.GetPixel(5, 10).ToArgb());
        // Nothing of the background is left, not even its color.
        Assert.Equal(0, cut.GetPixel(35, 10).ToArgb());
        Assert.Equal(picture.Size, cut.Size);
    }

    [Fact]
    public void OnlyTheGraphicsCardOptionStillNeedsPython()
    {
        Assert.False(RembgRuntimeService.RunsInside(StickerExecutionProvider.Gpu));
        Assert.Equal(StickerModel.IsSupported, RembgRuntimeService.RunsInside(StickerExecutionProvider.Cpu));
        if (StickerModel.IsSupported)
        {
            Assert.True(RembgRuntimeService.TryGetCachedStatus(StickerExecutionProvider.Cpu, out bool ready, out _));
            Assert.True(ready);
        }
    }
}
