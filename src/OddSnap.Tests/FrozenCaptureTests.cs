using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using OddSnap.Capture;
using Xunit;

namespace OddSnap.Tests;

public sealed class FrozenCaptureTests
{
    [Fact]
    public void FrozenMonitorReplacesOnlyItsPartOfTheDesktop()
    {
        using var desktop = new Bitmap(8, 4);
        using var frozen = new Bitmap(4, 4);
        using (var g = Graphics.FromImage(desktop)) g.Clear(Color.Blue);
        using (var g = Graphics.FromImage(frozen)) g.Clear(Color.Red);
        ScreenCapture.RestoreFrozenMonitor(desktop, new Rectangle(-4, -2, 8, 4), frozen, new Rectangle(0, -2, 4, 4));
        Assert.Equal(Color.Blue.ToArgb(), desktop.GetPixel(3, 0).ToArgb());
        Assert.Equal(Color.Red.ToArgb(), desktop.GetPixel(4, 0).ToArgb());
        Assert.Equal(Color.Red.ToArgb(), desktop.GetPixel(7, 3).ToArgb());
    }

    [Fact]
    public void SelectionOwnsItsPixelsAfterTheOverlayCloses()
    {
        _ = System.IO.Packaging.PackUriHelper.UriSchemePack;
        Exception? error = null;
        var thread = new Thread(() =>
        {
            try
            {
                Bitmap crop;
                using (var source = new Bitmap(640, 480))
                using (var overlay = new RegionOverlayForm(source, new Rectangle(-640, 0, 640, 480)))
                {
                    source.SetPixel(32, 40, Color.Lime);
                    crop = overlay.RenderSelection(new Rectangle(32, 40, 20, 16));
                    source.SetPixel(32, 40, Color.Blue);
                }
                using (crop)
                {
                    Assert.Equal(new Size(20, 16), crop.Size);
                    Assert.Equal(Color.Lime.ToArgb(), crop.GetPixel(0, 0).ToArgb());
                }
            }
            catch (Exception ex) { error = ex; }
        });
        thread.SetApartmentState(ApartmentState.STA);
        thread.Start();
        thread.Join();
        Assert.Null(error);
    }

    [Fact]
    public void RecordingCopyMakesAnOddWidthEncoderBufferOpaque()
    {
        const int width = 37, height = 9;
        using var reader = new GdiScreenReader(new Size(width, height));
        using (var g = Graphics.FromHdc(reader.Dc)) g.Clear(Color.Coral);
        var pixels = GC.AllocateArray<int>(width * height, pinned: true);
        using (var frame = new Bitmap(width, height, width * 4, PixelFormat.Format32bppArgb,
            Marshal.UnsafeAddrOfPinnedArrayElement(pixels, 0)))
            reader.CopyTo(frame, keepOpaque: false);
        Assert.All(pixels, pixel => Assert.Equal(Color.Coral.ToArgb(), pixel));
        GC.KeepAlive(pixels);
    }
}
