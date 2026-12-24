using System.Drawing;
using System.Windows.Media;
using OddSnap.Toolkit;
using SkiaSharp;
using Xunit;
using Color = System.Windows.Media.Color;

namespace OddSnap.Desktop.Tests;

public class GlassTests
{
    [Theory]
    [InlineData(GlassKind.Blurred, false)]
    [InlineData(GlassKind.Liquid, true)]
    public void LeavesAHoleForTheGlassOfTheSystem(GlassKind kind, bool hasVeil) => AppThread.Run(() =>
    {
        var desktop = (QuietDesktop)Toolkit.Desktop.Current;
        desktop.Glass = kind;
        try
        {
            using var picture = new SKBitmap(100, 60);
            using var canvas = new SKCanvas(picture);
            canvas.Clear(SKColors.Red);
            var found = Glass.Collect(() => Glass.Draw(canvas, new GlassBrush(Color.FromRgb(40, 40, 40), GlassUse.Sidebar), new SKRoundRect(new SKRect(10, 10, 90, 50), 8), 8));
            canvas.Flush();

            Assert.Equal(new RectangleF(10, 10, 80, 40), Assert.Single(found).Bounds);
            Assert.Equal(hasVeil ? 150 : 0, picture.GetPixel(50, 30).Alpha);
            Assert.Equal(SKColors.Red, picture.GetPixel(2, 2));
        }
        finally
        {
            desktop.Glass = GlassKind.None;
        }
    });
}
