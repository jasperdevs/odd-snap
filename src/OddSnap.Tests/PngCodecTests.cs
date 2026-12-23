using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using System.Text;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

public class PngCodecTests
{
    [Theory]
    [InlineData(1, 1, false, false)]
    [InlineData(301, 97, false, false)]
    [InlineData(301, 97, true, false)]
    [InlineData(301, 97, false, true)]
    [InlineData(301, 97, true, true)]
    [InlineData(97, 1201, true, true)] // packed in parts
    [InlineData(97, 1201, false, false)]
    public void Write_KeepsEveryPixel(int width, int height, bool noisy, bool seeThrough)
    {
        using var picture = new Bitmap(width, height, PixelFormat.Format32bppArgb);
        var random = new Random(7);
        for (int y = 0; y < height; y++)
            for (int x = 0; x < width; x++)
                picture.SetPixel(x, y, Color.FromArgb(
                    seeThrough && x > width / 2 ? random.Next(256) : 255,
                    noisy ? random.Next(256) : (40 + y) % 256, noisy ? random.Next(256) : 90, noisy ? random.Next(256) : 200));

        using var file = new MemoryStream();
        CaptureOutputService.WritePng(picture, file);

        file.Position = 0;
        using var read = new Bitmap(file);
        Assert.Equal(picture.Size, read.Size);
        Assert.Equal(seeThrough, Image.IsAlphaPixelFormat(read.PixelFormat));
        // Programs that go by the inches in the file have to paste it at the usual size.
        Assert.Equal(96f, read.HorizontalResolution, 0.1f);
        for (int y = 0; y < height; y++)
            for (int x = 0; x < width; x++)
                if (picture.GetPixel(x, y) is { A: > 0 } expected)
                    Assert.Equal(expected.ToArgb(), read.GetPixel(x, y).ToArgb());
    }

    [Fact]
    public void Write_ProducesPartsOtherProgramsAccept()
    {
        using var picture = new Bitmap(20, 10, PixelFormat.Format24bppRgb);
        using var file = new MemoryStream();
        PngCodec.Write(picture, file);

        file.Position = 8;
        using var reader = new BinaryReader(file);
        var names = new List<string>();
        while (file.Position < file.Length)
        {
            int length = System.Buffers.Binary.BinaryPrimitives.ReadInt32BigEndian(reader.ReadBytes(4));
            names.Add(Encoding.ASCII.GetString(reader.ReadBytes(4)));
            file.Position += length + 4;
        }

        Assert.Equal(["IHDR", "sRGB", "gAMA", "pHYs"], names.Take(4));
        Assert.Equal("IEND", names[^1]);
    }
}
