using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

/// <summary>The outline and shadow are worked out pixel by pixel. Here they are drawn mask by mask, which is what they must look like.</summary>
/// <remarks>Also part of the tests for Linux and macOS, where Skia draws and rounds a little differently.</remarks>
public class StickerEffectsTests
{
    public static TheoryData<string, int, int, bool, bool> Pictures()
    {
        var pictures = new TheoryData<string, int, int, bool, bool>();
        foreach (var (kind, width, height) in new[] { ("round", 300, 200), ("full", 90, 70), ("noise", 130, 90), ("hair", 300, 200), ("ramp", 256 * 9, 9), ("full", 1, 1), ("noise", 1, 1), ("noise", 3, 2000), ("round", 2000, 5), ("empty", 60, 40) })
        {
            pictures.Add(kind, width, height, true, false);
            pictures.Add(kind, width, height, false, true);
            pictures.Add(kind, width, height, true, true);
        }

        return pictures;
    }

    [Theory]
    [MemberData(nameof(Pictures))]
    public void LooksLikeDrawingEveryMask(string kind, int width, int height, bool outline, bool shadow)
    {
        using var source = Create(kind, width, height);
        using var expected = DrawEveryMask(source, outline, shadow);
        using var actual = LocalStickerEngineService.ApplyPresentationEffects(source, outline, shadow);
        Assert.Equal(expected.Size, actual.Size);
        var (stored, seen) = LargestDifference(expected, actual);
#if WINDOWS
        Assert.Equal(0, stored);
#endif
        Assert.True(seen <= 4, $"{stored} in the file, {seen} on a background");
    }

    /// <summary>
    /// The largest difference in a stored number, and in what is seen on a black or white background: the color of a
    /// pixel that hardly shows can be far off without a difference that anyone sees.
    /// </summary>
    private static (int Stored, double Seen) LargestDifference(Bitmap one, Bitmap other)
    {
        int stored = 0;
        double seen = 0;
        for (int y = 0; y < one.Height; y++)
        {
            for (int x = 0; x < one.Width; x++)
            {
                Color a = one.GetPixel(x, y), b = other.GetPixel(x, y);
                stored = Math.Max(stored, Math.Abs(a.A - b.A));
                foreach (var (from, to) in new[] { (a.R, b.R), (a.G, b.G), (a.B, b.B) })
                {
                    double onBlack = (from * a.A - to * b.A) / 255d;
                    stored = Math.Max(stored, Math.Abs(from - to));
                    seen = Math.Max(seen, Math.Max(Math.Abs(onBlack), Math.Abs(onBlack - (a.A - b.A))));
                }
            }
        }

        return (stored, seen);
    }

    private static Bitmap Create(string kind, int width, int height)
    {
        var picture = new Bitmap(width, height, PixelFormat.Format32bppArgb);
        var random = new Random(5);
        using var g = Graphics.FromImage(picture);
        g.SmoothingMode = SmoothingMode.AntiAlias;
        switch (kind)
        {
            case "round":
                using (var red = new SolidBrush(Color.Tomato))
                    g.FillEllipse(red, width * 0.2f, 0, width * 0.7f, height * 0.9f);
                break;
            case "full":
                g.Clear(Color.Navy);
                break;
            case "hair":
                using (var pen = new Pen(Color.SaddleBrown, 0.7f))
                {
                    for (int i = 0; i < 40; i++)
                        g.DrawLine(pen, random.Next(width), random.Next(height), random.Next(width), random.Next(height));
                }

                break;
            case "noise":
                for (int y = 0; y < height; y++)
                {
                    for (int x = 0; x < width; x++)
                        picture.SetPixel(x, y, Color.FromArgb(random.Next(256), random.Next(256), random.Next(256), random.Next(256)));
                }

                break;
            case "ramp":
                for (int alpha = 0; alpha < 256; alpha++)
                    picture.SetPixel(alpha * 9 + 4, 4, Color.FromArgb(alpha, 10, 20, 30));
                break;
        }

        return picture;
    }

    private static Bitmap DrawEveryMask(Bitmap source, bool outline, bool shadow)
    {
        int padding = (shadow ? 18 : 0) + (outline ? 4 : 0);
        var canvas = new Bitmap(source.Width + padding * 2, source.Height + padding * 2, PixelFormat.Format32bppArgb);
        using var g = Graphics.FromImage(canvas);
        g.InterpolationMode = InterpolationMode.HighQualityBicubic;
        g.SmoothingMode = SmoothingMode.HighQuality;
        g.PixelOffsetMode = PixelOffsetMode.HighQuality;
        using var white = Tint(source, 1);
        using var black = Tint(source, 0);
        if (shadow)
        {
            Draw(black, 7, 8, 0.12f);
            Draw(black, 5, 6, 0.09f);
            Draw(black, 3, 4, 0.06f);
        }

        for (int y = -3; y <= 3 && outline; y++)
        {
            for (int x = -3; x <= 3; x++)
            {
                if ((x, y) != (0, 0) && x * x + y * y <= 9)
                    Draw(white, x, y, 0.95f);
            }
        }

        g.DrawImage(source, padding, padding, source.Width, source.Height);
        return canvas;

        void Draw(Bitmap mask, int x, int y, float opacity)
        {
            using var attributes = new ImageAttributes();
            attributes.SetColorMatrix(new ColorMatrix { Matrix33 = opacity }, ColorMatrixFlag.Default, ColorAdjustType.Bitmap);
            g.DrawImage(mask, new Rectangle(padding + x, padding + y, mask.Width, mask.Height), 0, 0, mask.Width, mask.Height, GraphicsUnit.Pixel, attributes);
        }
    }

    private static Bitmap Tint(Bitmap source, float gray)
    {
        var result = new Bitmap(source.Width, source.Height, PixelFormat.Format32bppArgb);
        using var g = Graphics.FromImage(result);
        using var attributes = new ImageAttributes();
        attributes.SetColorMatrix(new ColorMatrix(new[] { new float[5], new float[5], new float[5], new[] { 0f, 0f, 0f, 1f, 0f }, new[] { gray, gray, gray, 0f, 1f } }), ColorMatrixFlag.Default, ColorAdjustType.Bitmap);
        g.DrawImage(source, new Rectangle(0, 0, source.Width, source.Height), 0, 0, source.Width, source.Height, GraphicsUnit.Pixel, attributes);
        return result;
    }
}
