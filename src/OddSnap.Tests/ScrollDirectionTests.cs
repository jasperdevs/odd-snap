using System.Drawing;
using System.Drawing.Imaging;
using OddSnap.Capture;
using Xunit;
using Result = OddSnap.Capture.ScrollStitcher.Result;

namespace OddSnap.Tests;

/// <summary>
/// Scrolls through made-up pages in every direction, and in the ways that used to lose the place or join pictures
/// wrongly. How long the result is tells whether every picture went to the right place.
/// </summary>
public sealed class ScrollDirectionTests : IDisposable
{
    private const int Width = 640, View = 400, Long = 3_000;
    private readonly List<Bitmap> _pages = [];

    [Theory]
    [InlineData(false)]
    [InlineData(true)]
    public void StartingInTheMiddleItGrowsAtBothEnds(bool sideways)
    {
        var page = sideways ? Timeline() : Text();
        int most = Long - (sideways ? Width : View);
        using var stitcher = new ScrollStitcher(Shot(page, 1_200, sideways));
        for (int at = 1_200; at > 0;)
            Assert.NotEqual(Result.NoMatch, stitcher.Add(Shot(page, at = Math.Max(0, at - 130), sideways)));
        for (int at = 0; at < most;)
            Assert.NotEqual(Result.NoMatch, stitcher.Add(Shot(page, at = Math.Min(most, at + 170), sideways)));
        using var result = stitcher.Finish();
        AssertSame(page, result);
    }

    [Fact]
    public void ScrollingBackALittleLosesNothing()
    {
        var page = Text();
        using var stitcher = new ScrollStitcher(Shot(page, 0));
        Assert.Equal(Result.Added, stitcher.Add(Shot(page, 200)));
        Assert.Equal(Result.Known, stitcher.Add(Shot(page, 120)));
        Assert.Equal(Result.Known, stitcher.Add(Shot(page, 0)));
        Assert.Equal(Result.Added, stitcher.Add(Shot(page, 240)));
        Assert.Equal(View + 240, stitcher.Length);
    }

    [Fact]
    public void ALostPlaceIsFoundAgainAnywhereOnThePage()
    {
        var page = Text();
        using var stitcher = new ScrollStitcher(Shot(page, 0));
        for (int at = 150; at <= 1_500; at += 150)
            stitcher.Add(Shot(page, at));
        Assert.Equal(Result.NoMatch, stitcher.Add(Shot(page, 2_300)));
        Assert.Equal(Result.NoMatch, stitcher.Add(Shot(page, 2_100)));
        Assert.Equal(View + 1_500, stitcher.Length); // what was there is kept
        Assert.Equal(Result.Known, stitcher.Add(Shot(page, 400))); // far from the last picture that fit
        for (int at = 600; at <= 2_600; at += 200)
            Assert.NotEqual(Result.NoMatch, stitcher.Add(Shot(page, at)));
        using var result = stitcher.Finish();
        AssertSame(page, result);
    }

    [Theory]
    [InlineData(140)] // the words are the same again every five rows
    [InlineData(84)]
    [InlineData(280)]
    public void RowsThatLookAlikeAreNotMistakenForEachOther(int step)
    {
        var page = Table(numbered: true);
        using var stitcher = new ScrollStitcher(Shot(page, 0));
        int at = 0;
        for (; at + step <= Long - View; at += step)
            Assert.Equal(Result.Added, stitcher.Add(Shot(page, at + step)));
        Assert.Equal(View + at, stitcher.Length);
    }

    [Fact]
    public void WhereAnyPlaceWouldFitNothingIsAdded()
    {
        var alike = Table(numbered: false);
        using var stitcher = new ScrollStitcher(Shot(alike, 0));
        foreach (int at in new[] { 10, 50, 97, 710 })
            Assert.Equal(Result.NoMatch, stitcher.Add(Shot(alike, at)));

        var page = Table(numbered: true);
        using var numbered = new ScrollStitcher(Shot(page, 0));
        for (int at = View; at < Long - View; at += 28)
            Assert.Equal(Result.NoMatch, numbered.Add(Shot(page, at)));
    }

    [Fact]
    public void SideBarsAndWhatFloatsDoNotGetInTheWay()
    {
        var page = Text();
        using var stitcher = new ScrollStitcher(WithWindow(Shot(page, 0)));
        for (int at = 90; at <= 1_800; at += 90)
            Assert.Equal(Result.Added, stitcher.Add(WithWindow(Shot(page, at))));
        using var result = stitcher.Finish();
        Assert.Equal(View + 1_800, result.Height);
        // The button is on the page once, at the end, not in every picture.
        Assert.Equal(1_800 + View - 60, Enumerable.Range(0, result.Height).First(y => result.GetPixel(400, y).ToArgb() == Color.Crimson.ToArgb()));

        static Bitmap WithWindow(Bitmap shot)
        {
            using var g = Graphics.FromImage(shot);
            foreach (int x in new[] { 0, 480 })
            {
                g.FillRectangle(Brushes.LightSteelBlue, x, 0, 160, View);
                for (int y = 10; y < View; y += 30)
                    g.DrawString("# channel " + y, SystemFonts.DefaultFont, Brushes.Black, x + 20, y);
            }

            g.FillRectangle(Brushes.Crimson, 380, View - 60, 40, 40);
            return shot;
        }
    }

    [Fact]
    public void APictureThatLoadsLateIsOnThePage()
    {
        var page = Text();
        var picture = new Rectangle(60, 500, 420, 150);
        using (var g = Graphics.FromImage(page))
        {
            using var colors = new System.Drawing.Drawing2D.LinearGradientBrush(picture, Color.Coral, Color.Teal, 30);
            g.FillRectangle(colors, picture);
        }

        using var stitcher = new ScrollStitcher(Shot(page, 0));
        for (int at = 50; at <= Long - View; at += 50)
        {
            var shot = Shot(page, at);
            if (at < 250)
            {
                using var g = Graphics.FromImage(shot);
                g.FillRectangle(Brushes.WhiteSmoke, picture with { Y = picture.Y - at });
            }

            Assert.NotEqual(Result.NoMatch, stitcher.Add(shot));
        }

        using var result = stitcher.Finish();
        AssertSame(page, result);
    }

    [Fact]
    public void ALongWidePageStopsAtTheLongestLength()
    {
        Assert.Equal(ScrollStitcher.LongestPage, ScrollStitcher.MaxLengthFor(300, 1_000));
        Assert.True(ScrollStitcher.MaxLengthFor(1_080, 1_920) * 1_080L <= 100_000_000);
    }

    private Bitmap Shot(Bitmap page, int at, bool sideways = false)
    {
        var shot = new Bitmap(Width, View, PixelFormat.Format32bppArgb);
        using var g = Graphics.FromImage(shot);
        g.DrawImage(page, new Rectangle(0, 0, Width, View), sideways ? new Rectangle(at, 0, Width, View) : new Rectangle(0, at, Width, View), GraphicsUnit.Pixel);
        return shot;
    }

    private Bitmap Page(int width, int height, Action<Graphics, Random> draw)
    {
        var page = new Bitmap(width, height, PixelFormat.Format32bppArgb);
        _pages.Add(page);
        using var g = Graphics.FromImage(page);
        g.Clear(Color.White);
        draw(g, new Random(5));
        return page;
    }

    private Bitmap Text() => Page(Width, Long, (g, random) =>
    {
        var words = "the quick brown fox jumps over a lazy dog while seven bright purple zebras quietly juggle".Split(' ');
        for (int y = 8; y < Long - 20; y += random.Next(5) == 0 ? 60 : 22)
            g.DrawString(string.Join(' ', Enumerable.Range(0, 5 + random.Next(9)).Select(_ => words[random.Next(words.Length)])), SystemFonts.DefaultFont, Brushes.Black, 180 - random.Next(3) * 60, y);
    });

    private Bitmap Table(bool numbered) => Page(Width, Long, (g, _) =>
    {
        string[] names = ["Paper", "Ink", "Glue", "Tape", "Pens"];
        for (int y = 0, i = 1; y < Long; y += 28, i++)
        {
            g.DrawLine(Pens.Gainsboro, 0, y, Width, y);
            g.DrawString(numbered ? names[i % 5] : names[0], SystemFonts.DefaultFont, Brushes.Black, 160, y + 6);
            g.DrawString(numbered && i % 3 == 0 ? "Open" : "Paid", SystemFonts.DefaultFont, Brushes.Black, 380, y + 6);
            if (numbered)
                g.DrawString($"{i}", SystemFonts.DefaultFont, Brushes.Black, 60, y + 6);
        }
    });

    private Bitmap Timeline() => Page(Long, View, (g, random) =>
    {
        for (int x = 0, i = 0; x < Long; x += 60, i++)
            g.DrawString($"{i / 60:00}:{i % 60:00}", SystemFonts.DefaultFont, Brushes.Black, x, 20);
        for (int y = 50; y < View - 40; y += 60)
            for (int x = random.Next(90); x < Long; x += 70 + random.Next(200))
            {
                using var color = new SolidBrush(Color.FromArgb(random.Next(200), random.Next(200), random.Next(200)));
                g.FillRectangle(color, x, y, 40 + random.Next(120), 44);
            }
    });

    private static void AssertSame(Bitmap page, Bitmap result)
    {
        Assert.Equal(page.Size, result.Size);
        for (int y = 0; y < page.Height; y += 3)
            for (int x = 0; x < page.Width; x += 3)
                Assert.True(page.GetPixel(x, y) == result.GetPixel(x, y), $"Another pixel at {x}, {y}.");
    }

    public void Dispose() => _pages.ForEach(page => page.Dispose());
}
