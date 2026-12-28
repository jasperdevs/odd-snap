using System.Drawing;
using OddSnap.Capture;
using OddSnap.Models;
using OddSnap.Tests;
using Xunit;

namespace OddSnap.Desktop.Tests;

/// <summary>The same as on Windows, but drawn by Skia.</summary>
public class CommittedPictureTests
{
    [Theory]
    [InlineData(1)]
    [InlineData(2)]
    [InlineData(3)]
    [InlineData(4)]
    [InlineData(5)]
    [InlineData(6)]
    public void AnyChangesLookAsIfEverythingWasDrawnAgain(int seed) => AppThread.Run(() =>
    {
        using var picture = new Bitmap(560, 420);
        using (var g = Graphics.FromImage(picture))
        {
            g.Clear(Color.SteelBlue);
            g.FillEllipse(Brushes.Red, 100, 60, 300, 300);
        }

        using var overlay = new RegionOverlayForm(picture, new Rectangle(0, 0, 560, 420), CaptureMode.Arrow);
        var edits = new RandomEdits(overlay, seed);
        for (int step = 0; step < 100; step++)
        {
            string what = edits.Step();
            using var all = edits.DrawnAtOnce();
            var difference = RandomEdits.Difference(RandomEdits.Read(all), RandomEdits.Read(edits.Kept()), all.Width);
            Assert.True(difference is null, $"step {step}, {what}: {difference}");
        }
    });
}
