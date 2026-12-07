using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using OddSnap.Capture;
using OddSnap.Models;
using Xunit;

namespace OddSnap.Tests;

public sealed class BlackoutTests
{
    [Theory]
    [InlineData(1f)]
    [InlineData(1.37f)]
    [InlineData(3.333f)]
    public void EveryTouchedPixelIsSolidBlack(float zoom)
    {
        using var bitmap = new Bitmap(400, 300, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(bitmap))
        {
            g.Clear(Color.Magenta);
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.PixelOffsetMode = PixelOffsetMode.HighQuality;
            g.ScaleTransform(zoom, zoom);
            RegionOverlayForm.PaintBlackout(g, new Rectangle(13, 17, 61, 23));
        }

        // Whatever the rounding, no mix of black and the secret may remain anywhere.
        int black = 0;
        for (int y = 0; y < bitmap.Height; y++)
        {
            for (int x = 0; x < bitmap.Width; x++)
            {
                int pixel = bitmap.GetPixel(x, y).ToArgb();
                Assert.True(pixel == Color.Black.ToArgb() || pixel == Color.Magenta.ToArgb());
                if (pixel == Color.Black.ToArgb())
                    black++;
            }
        }

        Assert.True(black >= (int)(61 * zoom) * (int)(23 * zoom));
    }

    [Fact]
    public void BlackoutDoesNotMoveTheDefaultKeysOfOtherTools()
    {
        var settings = new AppSettings();
        Assert.Equal((0u, 0u), settings.GetToolHotkey("blackout"));
        Assert.Equal((0u, 0x31u), settings.GetToolHotkey("select"));
        Assert.Equal((0u, 0x37u), settings.GetToolHotkey("step"));
    }
}
