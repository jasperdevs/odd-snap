using System.Drawing;
using OddSnap.Helpers;
using Xunit;

namespace OddSnap.Tests;

public sealed class IconSharpnessTests
{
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
