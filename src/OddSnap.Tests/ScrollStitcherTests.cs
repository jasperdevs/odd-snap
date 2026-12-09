using System.Drawing;
using System.Drawing.Imaging;
using OddSnap.Capture;
using Xunit;

namespace OddSnap.Tests;

/// <summary>
/// Scrolls through a made-up page the way a browser shows it, with a fixed header and footer, a playing video
/// and a blinking caret, and checks that the result is the page.
/// </summary>
public sealed class ScrollStitcherTests : IDisposable
{
    private const int Width = 700, View = 420, Header = 50, Footer = 30;
    private static readonly Rectangle Video = new(420, 140, 160, 120); // stays on the screen while the page moves
    private static readonly Rectangle Caret = new(200, 300, 2, 18);
    private Bitmap _page = MakePage(5_000);
    private readonly Random _noise = new(7);

    [Fact]
    public void ADarkPageIsPutTogetherToo()
    {
        _page.Dispose();
        _page = MakePage(3_000, Color.FromArgb(24, 24, 27), Brushes.Gainsboro);
        var (result, _) = Stitch(Enumerable.Range(0, 150).Select(i => i * 14));
        using (result)
            AssertIsThePage(result, lastScroll: 149 * 14);
    }

    [Fact]
    public void AWidePageMayNotGetAsTallAsANarrowOne()
    {
        Assert.Equal(ScrollStitcher.LongestPage, ScrollStitcher.MaxHeightFor(800, 600));
        Assert.True(ScrollStitcher.MaxHeightFor(7_680, 1_000) < ScrollStitcher.LongestPage);
        // Never less than what is on the screen already.
        Assert.Equal(4_000, ScrollStitcher.MaxHeightFor(200_000, 4_000));
    }

    [Fact]
    public void ThePageIsAsTallAsWasCounted()
    {
        using var stitcher = new ScrollStitcher(Frame(0));
        var last = ScrollStitcher.Result.Added;
        for (int scroll = 12; scroll < 4_000 && last != ScrollStitcher.Result.Full && stitcher.Height < 2_000; scroll += 12)
            last = stitcher.Add(Frame(scroll));
        using var page = stitcher.Finish();
        Assert.Equal(stitcher.Height, page.Height);
        Assert.True(page.Height <= stitcher.MaxHeight);
    }

    [Fact]
    public void HoldingToScrollMakesThePage()
    {
        var (result, added) = Stitch(Enumerable.Range(0, 260).Select(i => i * 12));
        using (result)
        {
            Assert.True(added > 200);
            AssertIsThePage(result, lastScroll: 259 * 12);
        }
    }

    [Fact]
    public void ScrollingByHandInUnevenStepsMakesThePage()
    {
        var positions = new List<int> { 0 };
        // Up to about a third of the view at a time, like turning a mouse wheel a notch or two. The page has
        // empty stretches where a bigger jump leaves nothing in common to line up.
        var steps = new[] { 37, 90, 5, 110, 60, 1, 80, 64, 23 };
        for (int i = 0; positions[^1] < 4_000; i++)
            positions.Add(positions[^1] + steps[i % steps.Length]);

        var (result, _) = Stitch(positions);
        using (result)
            AssertIsThePage(result, positions[^1]);
    }

    [Fact]
    public void PicturesWhereNothingMovedAddNothing()
    {
        using var stitcher = new ScrollStitcher(Frame(0, caret: true));
        Assert.Equal(ScrollStitcher.Result.NoChange, stitcher.Add(Frame(0, caret: false)));
        Assert.Equal(ScrollStitcher.Result.NoChange, stitcher.Add(Frame(0, caret: true)));
        Assert.Equal(View, stitcher.Height);
    }

    [Fact]
    public void ScrollingTooFarIsRefusedInsteadOfGuessed()
    {
        using var stitcher = new ScrollStitcher(Frame(0));
        Assert.Equal(ScrollStitcher.Result.Added, stitcher.Add(Frame(100)));
        int height = stitcher.Height;
        Assert.Equal(ScrollStitcher.Result.NoMatch, stitcher.Add(Frame(900))); // more than a whole screen
        Assert.Equal(height, stitcher.Height);
        Assert.Equal(ScrollStitcher.Result.Added, stitcher.Add(Frame(250))); // back within reach
    }

    private (Bitmap Result, int Added) Stitch(IEnumerable<int> positions)
    {
        using var stitcher = new ScrollStitcher(Frame(0));
        foreach (int position in positions.Skip(1))
            stitcher.Add(Frame(position, caret: position % 3 == 0));
        return (stitcher.Finish(), stitcher.Added);
    }

    /// <summary>What the screen shows with the page scrolled down by <paramref name="scroll"/>.</summary>
    private Bitmap Frame(int scroll, bool caret = false)
    {
        var frame = new Bitmap(Width, View, PixelFormat.Format32bppArgb);
        using var g = Graphics.FromImage(frame);
        g.DrawImage(_page, new Rectangle(0, Header, Width, View - Header - Footer), new Rectangle(0, scroll, Width, View - Header - Footer), GraphicsUnit.Pixel);
        g.FillRectangle(Brushes.SteelBlue, 0, 0, Width, Header);
        g.DrawString("Site name     Home     News     About", SystemFonts.DefaultFont, Brushes.White, 12, 16);
        g.FillRectangle(Brushes.DimGray, 0, View - Footer, Width, Footer);
        g.DrawString("Cookie notice: this stays at the bottom", SystemFonts.DefaultFont, Brushes.White, 12, View - Footer + 8);
        // A video playing on the page, at the same place on the screen while it plays.
        for (int y = Video.Top; y < Video.Bottom; y += 4)
            for (int x = Video.Left; x < Video.Right; x += 4)
                g.FillRectangle(new SolidBrush(Color.FromArgb(_noise.Next(256), _noise.Next(256), _noise.Next(256))), x, y, 4, 4);
        if (caret)
            g.FillRectangle(Brushes.Black, Caret);
        return frame;
    }

    private static Bitmap MakePage(int height, Color? paper = null, Brush? ink = null)
    {
        var page = new Bitmap(Width, height, PixelFormat.Format32bppArgb);
        using var g = Graphics.FromImage(page);
        g.Clear(paper ?? Color.White);
        ink ??= Brushes.Black;
        var words = "the quick brown fox jumps over a lazy dog while seven bright purple zebras quietly juggle".Split(' ');
        var random = new Random(3);
        using var font = new Font("Segoe UI", 11);
        for (int y = 10; y < height - 30;)
        {
            int kind = random.Next(10);
            if (kind == 0)
            {
                // A picture: a smooth color change with some texture, like a photo.
                using var brush = new System.Drawing.Drawing2D.LinearGradientBrush(new Rectangle(20, y, 300, 160), Color.Coral, Color.Teal, 20 + random.Next(50));
                g.FillRectangle(brush, 20, y, 300, 160);
                for (int i = 0; i < 40; i++)
                {
                    using var spot = new SolidBrush(Color.FromArgb(60, random.Next(256), random.Next(256), random.Next(256)));
                    g.FillEllipse(spot, 20 + random.Next(280), y + random.Next(150), 6 + random.Next(30), 6 + random.Next(30));
                }
                y += 180;
            }
            else if (kind == 1)
            {
                y += 90; // empty space
            }
            else
            {
                string line = string.Join(" ", Enumerable.Range(0, 6 + random.Next(6)).Select(_ => words[random.Next(words.Length)]));
                g.DrawString($"{y}: {line}", font, ink, 20 + random.Next(30), y);
                y += 22;
            }
        }

        return page;
    }

    /// <summary>The header, the page down to where the last picture ended, and the footer, apart from the video.</summary>
    private void AssertIsThePage(Bitmap result, int lastScroll)
    {
        int content = View - Header - Footer;
        Assert.Equal(Header + lastScroll + content + Footer, result.Height);
        int wrongRows = 0;
        for (int y = 0; y < lastScroll + content; y++)
        {
            for (int x = 0; x < Width; x += 3)
            {
                // The video and the caret are on the screen, not the page, so they show up wherever a strip was taken.
                if ((x >= Video.Left && x < Video.Right) || (x >= Caret.Left && x < Caret.Right))
                    continue;
                if (result.GetPixel(x, Header + y) != _page.GetPixel(x, y))
                {
                    wrongRows++;
                    break;
                }
            }
        }

        Assert.Equal(0, wrongRows);
    }

    public void Dispose() => _page.Dispose();
}
