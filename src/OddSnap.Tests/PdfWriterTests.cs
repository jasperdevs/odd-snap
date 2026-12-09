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

    private static string Write(int width, int height)
    {
        using var picture = new Bitmap(width, height);
        using var file = new MemoryStream();
        PdfWriter.Write(picture, file);
        return Encoding.Latin1.GetString(file.ToArray());
    }
}
