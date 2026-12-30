using System.Drawing;
using OddSnap.Helpers;
using OddSnap.Models;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

public sealed class WebpCodecTests
{
    [Fact]
    public void APictureSavedAsWebpComesBackExactly()
    {
        using var picture = new Bitmap(120, 80);
        using (var g = Graphics.FromImage(picture))
        {
            g.Clear(Color.Transparent);
            using var blend = new System.Drawing.Drawing2D.LinearGradientBrush(new Rectangle(0, 0, 120, 40), Color.Coral, Color.Teal, 20f);
            g.FillRectangle(blend, 0, 0, 120, 40);
            g.DrawString("WebP 123", SystemFonts.DefaultFont, Brushes.Black, 4, 50);
        }
        picture.SetPixel(3, 70, Color.FromArgb(128, 10, 200, 30)); // half see-through

        string path = Path.Combine(Path.GetTempPath(), $"oddsnap_test_{Guid.NewGuid():N}.webp");
        try
        {
            CaptureOutputService.SaveBitmap(picture, path, CaptureImageFormat.Webp, jpegQuality: 85);
            Assert.Equal(CaptureImageFormat.Webp, CaptureOutputService.FormatOf(path));
            Assert.True(CaptureOutputService.CanReplace(path));

            using var back = BitmapPerf.LoadDetached(path);
            Assert.Equal(picture.Size, back.Size);
            for (int y = 0; y < picture.Height; y++)
                for (int x = 0; x < picture.Width; x++)
                {
                    var expected = picture.GetPixel(x, y);
                    // What is fully see-through has no color to keep.
                    if (expected.A == 0)
                        Assert.Equal(0, back.GetPixel(x, y).A);
                    else
                        Assert.Equal(expected.ToArgb(), back.GetPixel(x, y).ToArgb());
                }
        }
        finally
        {
            File.Delete(path);
        }
    }

    [Theory]
    [InlineData(800, 16_383, CaptureImageFormat.Webp)]
    [InlineData(800, 16_384, CaptureImageFormat.Png)]
    [InlineData(40_000, 600, CaptureImageFormat.Png)]
    public void ACaptureTooLongForWebpIsKeptAsPng(int width, int height, CaptureImageFormat expected)
    {
        NativePart.PictureLibrary.Ensure();
        Assert.Equal(expected, CaptureOutputService.ForNewCapture(CaptureImageFormat.Webp, new Size(width, height)));
        Assert.Equal(CaptureImageFormat.Jpeg, CaptureOutputService.ForNewCapture(CaptureImageFormat.Jpeg, new Size(width, height)));
    }

    [Fact]
    public void EveryFormatHasItsExtension()
    {
        foreach (var format in Enum.GetValues<CaptureImageFormat>())
            Assert.Equal(format, CaptureOutputService.FormatOf("shot." + CaptureOutputService.GetExtension(format)));
    }
}
