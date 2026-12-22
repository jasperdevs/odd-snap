using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.ComTypes;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

/// <summary>What programs get when they paste a picture. These ask for it directly and leave the clipboard alone.</summary>
public sealed class ClipboardImageTests
{
    private const short CfDib = 8;

    [Theory]
    [InlineData(1)] // rows are padded to four bytes, by a different amount for each of these widths
    [InlineData(2)]
    [InlineData(3)]
    [InlineData(4)]
    [InlineData(61)]
    public void EveryPixelArrivesWhereItWas(int width)
    {
        using var picture = new Bitmap(width, 5, PixelFormat.Format32bppArgb);
        for (int y = 0; y < picture.Height; y++)
            for (int x = 0; x < width; x++)
                picture.SetPixel(x, y, Color.FromArgb(255, x * 4, y * 50, 13));

        using var pasted = Paste(picture);

        Assert.Equal(picture.Size, pasted.Size);
        for (int y = 0; y < picture.Height; y++)
            for (int x = 0; x < width; x++)
                Assert.Equal(picture.GetPixel(x, y).ToArgb(), pasted.GetPixel(x, y).ToArgb());
    }

    [Fact]
    public void WhatIsSeeThroughIsOnWhiteForProgramsThatShowItBlack()
    {
        using var window = new Bitmap(60, 40, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(window))
            g.Clear(Color.Blue);
        window.SetPixel(59, 39, Color.Transparent); // a rounded corner
        window.SetPixel(30, 20, Color.FromArgb(0, 0, 0, 0)); // a hole, with all corners there
        window.SetPixel(31, 20, Color.FromArgb(128, 0, 0, 0));

        using var pasted = Paste(window);

        Assert.Equal(Color.White.ToArgb(), pasted.GetPixel(59, 39).ToArgb());
        Assert.Equal(Color.White.ToArgb(), pasted.GetPixel(30, 20).ToArgb());
        Assert.Equal(Color.FromArgb(127, 127, 127).ToArgb(), pasted.GetPixel(31, 20).ToArgb());
        Assert.Equal(Color.Blue.ToArgb(), pasted.GetPixel(10, 10).ToArgb());
    }

    [Fact]
    public void CopyingLeavesNoBitmapBehind()
    {
        using var picture = new Bitmap(640, 480, PixelFormat.Format32bppArgb);
        var data = ClipboardService.CreateImageDataObject(ClipboardService.PrepareImageClipboardPayload(picture));

        // WinForms loses a whole bitmap every time a program is given this format.
        Assert.DoesNotContain(System.Windows.Forms.DataFormats.Bitmap, data.GetFormats(autoConvert: false));
        Assert.Contains(System.Windows.Forms.DataFormats.Dib, data.GetFormats(autoConvert: false));
        Assert.Contains("PNG", data.GetFormats(autoConvert: false));
    }

    /// <summary>The bytes Windows would hand to another program, read the way a .bmp file is.</summary>
    private static Bitmap Paste(Bitmap picture)
    {
        var data = ClipboardService.CreateImageDataObject(ClipboardService.PrepareImageClipboardPayload(picture));
        var format = new FORMATETC { cfFormat = CfDib, dwAspect = DVASPECT.DVASPECT_CONTENT, lindex = -1, tymed = TYMED.TYMED_HGLOBAL };
        ((System.Runtime.InteropServices.ComTypes.IDataObject)data).GetData(ref format, out var medium);
        try
        {
            var bytes = new byte[(int)GlobalSize(medium.unionmember)];
            Marshal.Copy(GlobalLock(medium.unionmember), bytes, 0, bytes.Length);
            GlobalUnlock(medium.unionmember);

            using var file = new MemoryStream();
            using var writer = new BinaryWriter(file);
            writer.Write((short)0x4D42); // "BM"
            writer.Write(14 + bytes.Length);
            writer.Write(0);
            writer.Write(14 + 40);
            writer.Write(bytes);
            file.Position = 0;
            using var loaded = new Bitmap(file);
            return new Bitmap(loaded);
        }
        finally
        {
            ReleaseStgMedium(ref medium);
        }
    }

    [DllImport("kernel32.dll")] private static extern nuint GlobalSize(IntPtr memory);
    [DllImport("kernel32.dll")] private static extern IntPtr GlobalLock(IntPtr memory);
    [DllImport("kernel32.dll")] private static extern bool GlobalUnlock(IntPtr memory);
    [DllImport("ole32.dll")] private static extern void ReleaseStgMedium(ref STGMEDIUM medium);
}
