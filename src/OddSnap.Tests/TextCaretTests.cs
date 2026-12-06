using System.Drawing;
using System.Drawing.Text;
using OddSnap.Capture;
using Xunit;

namespace OddSnap.Tests;

public sealed class TextCaretTests
{
    [Theory]
    [InlineData("Any font, any color", 68f, FontStyle.Bold)]
    [InlineData("iiiiiiiiiiiiiiiiiiii", 24f, FontStyle.Regular)]
    [InlineData("W", 40f, FontStyle.Regular)]
    public void CaretAtTheEndSitsRightAfterTheDrawnText(string text, float size, FontStyle style)
    {
        using var font = new Font("Segoe UI", size, style, GraphicsUnit.Pixel);
        using var bitmap = new Bitmap(1600, 200);
        using (var g = Graphics.FromImage(bitmap))
        {
            g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;
            g.DrawString(text, font, Brushes.Black, 0, 0);
        }

        int inkRight = Enumerable.Range(0, bitmap.Width)
            .Last(x => Enumerable.Range(0, bitmap.Height).Any(y => bitmap.GetPixel(x, y).A > 60));
        float caret = RegionOverlayForm.MeasureTextPrefixWidth(text, text.Length, font);

        Assert.InRange(caret, inkRight - 2, inkRight + size * 0.2f);
    }

    [Fact]
    public void CaretMovesForwardWithEveryCharacterIncludingSpaces()
    {
        using var font = new Font("Segoe UI", 32f, GraphicsUnit.Pixel);
        const string text = "a b  c ";
        var positions = Enumerable.Range(0, text.Length + 1)
            .Select(length => RegionOverlayForm.MeasureTextPrefixWidth(text, length, font))
            .ToArray();

        Assert.All(positions.Zip(positions.Skip(1)), pair => Assert.True(pair.Second > pair.First));
    }
}
