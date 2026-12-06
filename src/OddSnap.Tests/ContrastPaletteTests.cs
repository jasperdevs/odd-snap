using OddSnap.Presentation;
using Xunit;
using Color = System.Windows.Media.Color;
using ColorConverter = System.Windows.Media.ColorConverter;

namespace OddSnap.Tests;

public sealed class ContrastPaletteTests
{
    [Theory]
    [InlineData("#000000", true)]  // Night sky
    [InlineData("#202020", true)]  // Aquatic
    [InlineData("#2D3236", true)]  // Dusk
    [InlineData("#FFFAEF", false)] // Desert
    public void LightOrDarkFollowsTheWindowColor(string window, bool dark)
    {
        var color = (Color)ColorConverter.ConvertFromString(window);
        var palette = new ContrastPalette(color, default, default, default, default, default, default, default);

        Assert.Equal(dark, palette.IsDark);
    }
}
