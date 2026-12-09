using System.Drawing;
using System.Text;
using System.Text.RegularExpressions;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

public sealed class PdfWriterTests
{
    [Fact]
    public void APictureIsOnePageOfItsOwnSize()
    {
        string pdf = Write(800, 600);
        Assert.Single(Regex.Matches(pdf, "/Type /Page /"));
        Assert.Contains("/MediaBox [0 0 600 450]", pdf); // 800 x 600 pixels at 100% are 600 x 450 points
        Assert.Contains("/Width 800 /Height 600", pdf);
    }

    [Fact]
    public void ALongScrollingCaptureIsSplitIntoPages()
    {
        string pdf = Write(1000, 45_000);
        Assert.Equal(3, Regex.Matches(pdf, "/Type /Page /").Count);
        Assert.Contains("/Count 3", pdf);
        Assert.Contains("/MediaBox [0 0 750 14400]", pdf);
        Assert.Contains("/MediaBox [0 0 750 4950]", pdf); // what is left: 45000 - 2 x 19200 rows
    }

    [Fact]
    public void EveryObjectIsWhereTheTableSays()
    {
        string pdf = Write(300, 30_000);
        int table = int.Parse(Regex.Match(pdf, @"startxref\n(\d+)").Groups[1].Value);
        Assert.StartsWith("xref", pdf[table..]);
        var offsets = Regex.Matches(pdf[table..], @"(\d{10}) 00000 n").Select(match => int.Parse(match.Groups[1].Value)).ToArray();
        for (int index = 0; index < offsets.Length; index++)
            Assert.StartsWith($"{index + 1} 0 obj", pdf[offsets[index]..]);
    }

    [Fact]
    public void ThePictureComesBackExactly()
    {
        using var picture = new Bitmap(97, 61);
        var random = new Random(5);
        using (var g = Graphics.FromImage(picture))
        {
            g.Clear(Color.White);
            g.DrawString("Some text 123", SystemFonts.DefaultFont, Brushes.Black, 3, 3);
            using var blend = new System.Drawing.Drawing2D.LinearGradientBrush(new Rectangle(0, 25, 97, 20), Color.Coral, Color.Teal, 30f);
            g.FillRectangle(blend, 0, 25, 97, 20);
        }
        for (int i = 0; i < 300; i++)
            picture.SetPixel(random.Next(97), 45 + random.Next(16), Color.FromArgb(random.Next(256), random.Next(256), random.Next(256)));

        using var file = new MemoryStream();
        PdfWriter.Write(picture, file);
        var bytes = file.ToArray();
        string pdf = Encoding.Latin1.GetString(bytes);

        // The picture is the last thing on its page.
        var header = Regex.Matches(pdf, @"/Columns 97 >> /Length (\d+) >>\nstream\n")[^1];
        var packed = bytes.AsSpan(header.Index + header.Length, int.Parse(header.Groups[1].Value)).ToArray();
        using var rows = new MemoryStream();
        using (var zlib = new System.IO.Compression.ZLibStream(new MemoryStream(packed), System.IO.Compression.CompressionMode.Decompress))
            zlib.CopyTo(rows);
        var data = rows.ToArray();
        int rowBytes = 97 * 3;
        Assert.Equal((rowBytes + 1) * 61, data.Length);

        var above = new byte[rowBytes];
        for (int y = 0; y < 61; y++)
        {
            int kind = data[y * (rowBytes + 1)];
            var row = new byte[rowBytes];
            for (int i = 0; i < rowBytes; i++)
            {
                int left = i >= 3 ? row[i - 3] : 0, up = above[i], upLeft = i >= 3 ? above[i - 3] : 0;
                int guess = left + up - upLeft;
                int closest = Math.Abs(guess - left) <= Math.Abs(guess - up) && Math.Abs(guess - left) <= Math.Abs(guess - upLeft) ? left
                    : Math.Abs(guess - up) <= Math.Abs(guess - upLeft) ? up : upLeft;
                row[i] = (byte)(data[y * (rowBytes + 1) + 1 + i] + kind switch { 0 => 0, 1 => left, 2 => up, 4 => closest, _ => throw new InvalidDataException($"Row kind {kind}") });
            }

            for (int x = 0; x < 97; x++)
                Assert.Equal(picture.GetPixel(x, y).ToArgb(), Color.FromArgb(row[x * 3], row[x * 3 + 1], row[x * 3 + 2]).ToArgb());
            above = row;
        }
    }

    [Fact]
    public void TheTextIsWrittenWhereItIsWithoutBeingShown()
    {
        using var picture = new Bitmap(800, 30_000);
        var words = new[]
        {
            new PrivateInfoHider.Word("Hello", new RectangleF(100, 200, 80, 20)),
            new PrivateInfoHider.Word("Größe", new RectangleF(200, 200, 80, 20)),
            new PrivateInfoHider.Word("日本語", new RectangleF(100, 25_000, 60, 20)), // on the second page
        };
        using var file = new MemoryStream();
        PdfWriter.Write(picture, file, [words]);
        var bytes = file.ToArray();
        string pdf = Encoding.Latin1.GetString(bytes);

        Assert.Contains("/BaseFont /Courier", pdf);
        Assert.Contains("/Font << /F0 3 0 R >>", pdf);
        // What each byte means, as UTF-16: H, ö and 日.
        Assert.Contains("<21> <0048>", pdf);
        Assert.Contains("<00F6>", pdf);
        Assert.Contains("<65E5>", pdf);

        var drawings = Regex.Matches(pdf, @"<< /Filter /FlateDecode /Length (\d+) >>\nstream\n")
            .Select(match => Unpack(bytes.AsSpan(match.Index + match.Length, int.Parse(match.Groups[1].Value)).ToArray())).ToArray();
        Assert.Equal(2, drawings.Length);
        // Not shown, 20 pixels tall, and stretched to the 80 pixels the word is wide: 60 points over 5 letters of 9.
        Assert.Contains("BT 3 Tr 133.333 Tz /F0 15 Tf 1 0 0 1 75 14238 Tm <212223232420> Tj ET", drawings[0]);
        Assert.Equal(2, Regex.Matches(drawings[0], "BT ").Count);
        Assert.Single(Regex.Matches(drawings[1], "BT "));
    }

    [Fact]
    public void WithoutTextThereIsNoFont()
    {
        Assert.DoesNotContain("/Font", Write(100, 100));
    }

    private static string Unpack(byte[] packed)
    {
        using var text = new MemoryStream();
        using (var zlib = new System.IO.Compression.ZLibStream(new MemoryStream(packed), System.IO.Compression.CompressionMode.Decompress))
            zlib.CopyTo(text);
        return Encoding.ASCII.GetString(text.ToArray());
    }

    private static string Write(int width, int height)
    {
        using var picture = new Bitmap(width, height);
        using var file = new MemoryStream();
        PdfWriter.Write(picture, file);
        return Encoding.Latin1.GetString(file.ToArray());
    }
}
