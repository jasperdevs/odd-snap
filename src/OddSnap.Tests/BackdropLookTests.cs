using System.Drawing;
using OddSnap.Models;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

public sealed class BackdropLookTests
{
    private static Bitmap CreateSloppy()
    {
        var picture = new Bitmap(900, 600);
        using var g = Graphics.FromImage(picture);
        g.Clear(Color.White);
        g.FillRectangle(Brushes.SteelBlue, 20, 60, 500, 300);
        return picture;
    }

    [Theory]
    // on before, asked for, was asked for -> on after, look replaced
    [InlineData(false, true, false, true, true)]
    [InlineData(true, false, true, false, true)]
    [InlineData(true, false, false, true, false)]
    [InlineData(false, false, false, false, true)]
    public void RememberBackdrop_OnlyReplacesTheLookOfEveryScreenshotWhenAsked(bool on, bool every, bool was, bool onAfter, bool replaced)
    {
        var usual = new BackdropStyle { Background = BackdropStyle.Night };
        var once = new BackdropStyle { Background = BackdropStyle.Sunset };
        var settings = new AppSettings { AddBackdrop = on, Backdrop = usual };

        settings.RememberBackdrop(once, every, was);

        Assert.Equal(onAfter, settings.AddBackdrop);
        Assert.Equal(replaced ? once : usual, settings.Backdrop);
    }

    [Theory]
    [InlineData(BackdropFrame.None)]
    [InlineData(BackdropFrame.Glass)]
    [InlineData(BackdropFrame.Window)]
    [InlineData(BackdropFrame.Dots)]
    [InlineData(BackdropFrame.Browser)]
    [InlineData(BackdropFrame.Photo)]
    [InlineData(BackdropFrame.Edge)]
    [InlineData(BackdropFrame.Stack)]
    public void Place_FindsTheScreenshotInTheResult(BackdropFrame frame)
    {
        // Drawings are moved along by this, so one pixel off would show.
        using var source = CreateSloppy();
        foreach (var placement in Enum.GetValues<BackdropPlacement>())
        {
            foreach (bool even in new[] { false, true })
            {
                var style = new BackdropStyle { Background = "black", Frame = frame, Placement = placement, EvenMargins = even, Shadow = 0 };
                using var result = BackdropRenderer.Render(source, style);
                var at = BackdropRenderer.Place(source, style);

                Assert.Equal(Color.SteelBlue.ToArgb(), result.GetPixel(at.X + 20, at.Y + 60).ToArgb());
                Assert.Equal(Color.White.ToArgb(), result.GetPixel(at.X + 19, at.Y + 59).ToArgb());
                Assert.Equal(Color.SteelBlue.ToArgb(), result.GetPixel(at.X + 519, at.Y + 359).ToArgb());
            }
        }
    }

    [Fact]
    public void EvenMargins_AreTheSameOnEverySide()
    {
        using var source = CreateSloppy();
        using var result = BackdropBalance.Apply(source, new BackdropStyle { EvenMargins = true });

        Assert.Equal(500 + 22 * 2, result!.Width);
        Assert.Equal(result.Width - 500, result.Height - 300);
    }

    [Fact]
    public void EvenMargins_LeavePicturesThatFillTheScreenshotAlone()
    {
        using var source = new Bitmap(60, 40);
        source.SetPixel(0, 20, Color.Red);

        Assert.Null(BackdropBalance.Apply(source, new BackdropStyle { EvenMargins = true }));
    }

    [Fact]
    public void Waves_FillTheWholePicture()
    {
        using var source = new Bitmap(40, 30);
        foreach (var (name, _) in BackdropWaves.All)
        {
            using var result = BackdropRenderer.RenderBackground(source, new BackdropStyle { Background = name }, new Size(90, 160));

            Assert.All(new[] { new Point(0, 0), new Point(89, 0), new Point(0, 159), new Point(89, 159) }, corner => Assert.Equal(255, result.GetPixel(corner.X, corner.Y).A));
        }
    }
}
