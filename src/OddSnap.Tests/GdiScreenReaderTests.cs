using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using OddSnap.Capture;
using OddSnap.Native;
using Xunit;

namespace OddSnap.Tests;

public class GdiScreenReaderTests
{
    private const int Side = 4096; // 4096 x 4096 is every color there is, once
    private const int SrcCopy = 0x00CC0020;

    // GDI+ marks pixels nobody drew on with #0D0B0C, so a screen pixel of that color used to come back see-through (#101).
    [Theory]
    [InlineData(0)]
    [InlineData(255)]
    public void EveryColorComesBackAsItWasAndOpaque(int alphaOnScreen)
    {
        using var screen = new GdiScreenReader(new Size(Side, Side));
        var colors = new int[Side * Side];
        for (int i = 0; i < colors.Length; i++)
            colors[i] = (alphaOnScreen << 24) | i;
        using (var all = new Bitmap(Side, Side, PixelFormat.Format32bppArgb))
        {
            Write(all, colors);
            var data = all.LockBits(new Rectangle(0, 0, Side, Side), ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
            try
            {
                var header = new Gdi32.BITMAPINFOHEADER { biSize = Marshal.SizeOf<Gdi32.BITMAPINFOHEADER>(), biWidth = Side, biHeight = -Side, biPlanes = 1, biBitCount = 32 };
                Assert.NotEqual(0, SetDIBitsToDevice(screen.Dc, 0, 0, Side, Side, 0, 0, 0, Side, data.Scan0, ref header, 0));
            }
            finally { all.UnlockBits(data); }
        }

        using var reader = new GdiScreenReader(new Size(Side, Side));
        reader.Read(screen.Dc, Point.Empty, SrcCopy);
        using var result = new Bitmap(Side, Side, PixelFormat.Format32bppArgb);
        reader.CopyTo(result);

        var read = Read(result);
        for (int i = 0; i < read.Length; i++)
        {
            if (read[i] != (unchecked((int)0xFF000000) | i))
                Assert.Fail($"#{i:X6} came back as #{read[i]:X8}");
        }
    }

    private static void Write(Bitmap bitmap, int[] pixels)
    {
        var data = bitmap.LockBits(new Rectangle(Point.Empty, bitmap.Size), ImageLockMode.WriteOnly, PixelFormat.Format32bppArgb);
        Marshal.Copy(pixels, 0, data.Scan0, pixels.Length);
        bitmap.UnlockBits(data);
    }

    private static int[] Read(Bitmap bitmap)
    {
        var pixels = new int[bitmap.Width * bitmap.Height];
        var data = bitmap.LockBits(new Rectangle(Point.Empty, bitmap.Size), ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
        Marshal.Copy(data.Scan0, pixels, 0, pixels.Length);
        bitmap.UnlockBits(data);
        return pixels;
    }

    [DllImport("gdi32.dll")]
    private static extern int SetDIBitsToDevice(IntPtr hdc, int x, int y, int width, int height, int srcX, int srcY, int startScan, int scanLines,
        IntPtr bits, ref Gdi32.BITMAPINFOHEADER header, uint usage);
}
