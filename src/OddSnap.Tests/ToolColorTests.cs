using System.Drawing;
using OddSnap.Capture;
using OddSnap.Models;
using Xunit;

namespace OddSnap.Tests;

public sealed class ToolColorTests
{
    private static AnnotationPreferences RoundTrip(AnnotationPreferences before)
    {
        // The editor shows pictures from the app (pack:// addresses), which WPF only understands once it is loaded.
        _ = System.IO.Packaging.PackUriHelper.UriSchemePack;
        AnnotationPreferences? after = null;
        Exception? error = null;
        var thread = new Thread(() =>
        {
            try
            {
                using var editor = RegionOverlayForm.CreateEditor(new Bitmap(320, 200), new Rectangle(0, 0, 1280, 720));
                editor.ApplyAnnotationPreferences(before);
                after = editor.GetAnnotationPreferences();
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
        return after!;
    }

    [Fact]
    public void TextAndShapesRememberTheirOwnColors()
    {
        var after = RoundTrip(new() { ToolColorArgb = Color.Lime.ToArgb(), TextColorArgb = Color.White.ToArgb(), LineWeight = 0.25f });
        Assert.Equal((Color.Lime.ToArgb(), Color.White.ToArgb(), 0.25f), (after.ToolColorArgb, after.TextColorArgb, after.LineWeight));
    }

    // Before, there was one color for both.
    [Fact]
    public void TextStartsWithTheColorItHadBefore()
    {
        Assert.Equal(Color.Blue.ToArgb(), RoundTrip(new() { ToolColorArgb = Color.Blue.ToArgb() }).TextColorArgb);
    }
}
