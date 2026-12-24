using System.Drawing.Imaging;

namespace ZXing.Windows.Compatibility;

/// <summary>Hands a picture to the barcode reader.</summary>
internal sealed class BitmapLuminanceSource(Bitmap picture) : RGBLuminanceSource(Read(picture), picture.Width, picture.Height, BitmapFormat.BGRA32)
{
    private static unsafe byte[] Read(Bitmap picture)
    {
        var pixels = new byte[picture.Width * picture.Height * 4];
        var data = picture.LockBits(new Rectangle(Point.Empty, picture.Size), ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
        for (int y = 0; y < data.Height; y++)
            new ReadOnlySpan<byte>((byte*)data.Scan0 + (long)y * data.Stride, data.Width * 4).CopyTo(pixels.AsSpan(y * data.Width * 4));
        picture.UnlockBits(data);
        return pixels;
    }
}

internal sealed class BarcodeWriter : BarcodeWriterGeneric
{
    public Bitmap Write(string text)
    {
        var code = Encode(text);
        var picture = new Bitmap(code.Width, code.Height, PixelFormat.Format32bppArgb);
        for (int y = 0; y < code.Height; y++)
            for (int x = 0; x < code.Width; x++)
                picture.SetPixel(x, y, code[x, y] ? Color.Black : Color.White);
        return picture;
    }
}
