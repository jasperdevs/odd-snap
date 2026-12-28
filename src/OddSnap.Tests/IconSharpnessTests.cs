using System.Drawing;
using OddSnap.Helpers;
using Xunit;

namespace OddSnap.Tests;

public sealed class IconSharpnessTests
{
    // The capture screen draws them without WPF, which is much faster the first time. Nobody may see that.
    [Theory]
    [InlineData(20)] // the toolbar at 100, 125, 150 and 200%
    [InlineData(25)]
    [InlineData(30)]
    [InlineData(40)]
    public void IconsDrawnWithoutWpfLookLikeThoseOfWpf(int size)
    {
        double difference = 0;
        int pixels = 0, clear = 0;
        foreach (var id in FluentIconData.Icons.Keys)
        {
            foreach (bool active in new[] { false, true })
            {
                if (FluentIcons.RenderWpf(id, Color.White, size, active) is not { } wpf)
                    continue;
                var expected = new byte[size * size * 4];
                wpf.CopyPixels(expected, size * 4, 0);
                using var icon = FluentIcons.RenderBitmap(id, Color.White, size, active)!;
                Assert.Equal(new Size(size, size), icon.Size);
                double inIcon = 0;
                for (int i = 0; i < size * size; i++)
                {
                    int off = Math.Abs(icon.GetPixel(i % size, i / size).A - expected[i * 4 + 3]);
                    inIcon += off;
                    clear += off > 16 ? 1 : 0;
                }
                Assert.True(inIcon / (size * size) < 4, $"{id} {active}: {inIcon / (size * size):F2}");
                difference += inIcon;
                pixels += size * size;
            }
        }
        // Of 255, on average, and less than one pixel in a hundred by an amount one could see up close.
        Assert.InRange(difference / pixels, 0, 0.7);
        Assert.InRange((double)clear / pixels, 0, 0.01);
    }

    [Theory]
    [InlineData(0f, 0f)]
    [InlineData(0.5f, 0.25f)]
    public void IconsAreNotResampledWhenTheyAreDrawn(float x, float y)
    {
        Exception? error = null;
        var thread = new Thread(() =>
        {
            try
            {
                using var icon = FluentIcons.RenderBitmap("copy", Color.White, 20)!;
                using var drawn = new Bitmap(36, 36);
                using (var g = Graphics.FromImage(drawn))
                {
                    g.Clear(Color.Black);
                    FluentIcons.DrawIcon(g, "copy", new RectangleF(x, y, 36, 36), Color.White, 8f);
                }

                for (int row = 0; row < 20; row++)
                {
                    for (int column = 0; column < 20; column++)
                        Assert.InRange(drawn.GetPixel(column + 8, row + 8).R - icon.GetPixel(column, row).A, -2, 2);
                }
            }
            catch (Exception ex)
            {
                error = ex;
            }
        });
        thread.SetApartmentState(ApartmentState.STA);
        thread.Start();
        thread.Join();
        Assert.Null(error);
    }
}
