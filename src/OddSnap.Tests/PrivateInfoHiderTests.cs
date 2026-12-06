using System.Drawing;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

public sealed class PrivateInfoHiderTests
{
    private static int[] HiddenWords(string line, string keywords)
    {
        var words = line.Split(' ').Select((text, index) => new PrivateInfoHider.Word(text, new RectangleF(index * 100, 0, 60, 20))).ToArray();
        var covers = PrivateInfoHider.FindCovers([words], PrivateInfoHider.ParseKeywords(keywords));
        return Enumerable.Range(0, words.Length).Where(i => covers.Any(cover => cover.Contains(i * 100 + 30, 10))).ToArray();
    }

    [Theory]
    [InlineData("Signed in as Jane Doe today", "jane doe", new[] { 3, 4 })]
    [InlineData("Mail jane.doe@gmail.com now", "*@gmail.com", new[] { 1 })]
    [InlineData("Mail jane.doe @ gmail.com now", "*@gmail.com", new[] { 1, 2, 3 })] // recognition split it
    [InlineData("key sk-Ab12xyz used", "sk-*", new[] { 1 })]
    [InlineData("Call 555-0134 soon", "555-0134", new[] { 1 })]
    [InlineData("Call 555-O134 soon", "555-0134", new[] { 1 })] // letter O read instead of zero
    [InlineData("user jasperdevs, online", "jasper", new[] { 1 })]
    [InlineData("the passvord is here", "password", new[] { 1 })] // one letter read wrong
    [InlineData("a banana split", "an", new int[0])]
    [InlineData("nothing to see", "secret, other", new int[0])]
    [InlineData("one two three", "one; three", new[] { 0, 2 })]
    public void HidesTheWordsThatMatch(string line, string keywords, int[] expected)
        => Assert.Equal(expected, HiddenWords(line, keywords));

    [Fact]
    public void CoversEveryPieceOfASplitWord()
    {
        PrivateInfoHider.Word[] line = [new("sk-demo-9fK2mQx71", new(336, 0, 277.5f, 26)), new("LpZ", new(620.5f, 0, 46.5f, 29)), new("used", new(677, 0, 60, 22))];

        var cover = Assert.Single(PrivateInfoHider.FindCovers([line], ["sk-*"]));

        Assert.InRange(cover.Right, 667, 676);
    }

    [Theory]
    [InlineData(null)]
    [InlineData(" , ,")]
    [InlineData("*")] // would hide everything
    public void IgnoresEmptyKeywords(string? keywords) => Assert.Empty(PrivateInfoHider.ParseKeywords(keywords));
}
