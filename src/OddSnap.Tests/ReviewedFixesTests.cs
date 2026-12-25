using System.Globalization;
using OddSnap.Capture;
using OddSnap.Helpers;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

public sealed class ReviewedFixesTests
{
    [Fact]
    public void FileNamesHaveTheUsualYearInThai()
    {
        var before = CultureInfo.CurrentCulture;
        try
        {
            CultureInfo.CurrentCulture = CultureInfo.GetCultureInfo("th"); // its calendar is 543 years ahead
            Assert.Equal("shot_2026-04", FileNameTemplate.FormatExample("shot_{year}-{month}"));
        }
        finally
        {
            CultureInfo.CurrentCulture = before;
        }
    }

    [Theory]
    [InlineData("Shots/50% #1?", "Shots/50%25%20%231%3F")]
    [InlineData("/plain/name.png", "/plain/name.png")]
    public void FileNamesFitInAddresses(string path, string expected) => Assert.Equal(expected, UploadService.EscapePath(path));

    [Fact]
    public void SoundThatStartsLateIsNotMovedForward()
    {
        var format = VideoRecorder.DesktopSoundFormat;
        int tenth = format.AverageBytesPerSecond / 10;

        Assert.Equal(tenth, RecordedSound.GetMissingBytes(0, tenth, TimeSpan.FromSeconds(0.2), format));
        Assert.Equal(0, RecordedSound.GetMissingBytes(tenth, tenth, TimeSpan.FromSeconds(0.3), format)); // a little late is normal later on
    }
}
