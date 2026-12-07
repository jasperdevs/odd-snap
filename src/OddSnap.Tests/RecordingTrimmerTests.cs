using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

public class RecordingTrimmerTests
{
    private static TimeSpan S(double seconds) => TimeSpan.FromSeconds(seconds);

    [Fact]
    public void CutsBothEnds() => Assert.Equal((S(1), S(7)), RecordingTrimmer.GetAutomaticRange(S(10), 1, 2));

    [Theory]
    [InlineData(2, 1, 1)] // nothing left
    [InlineData(2.3, 1, 1)] // hardly anything left
    [InlineData(10, 0, 0)] // nothing to cut
    public void LeavesTheRecordingWhole(double duration, double start, double end) =>
        Assert.Null(RecordingTrimmer.GetAutomaticRange(S(duration), start, end));

    [Fact]
    public void OnlyCuttingTheEndDoesNotEncodeAgain()
    {
        Assert.Contains("-c copy", RecordingTrimmer.BuildArguments("a.mp4", "b.mp4", S(0), S(5)));
        Assert.Contains("libx264", RecordingTrimmer.BuildArguments("a.mp4", "b.mp4", S(1), S(5)));
        Assert.Contains("libvpx-vp9", RecordingTrimmer.BuildArguments("a.webm", "b.webm", S(1), S(5)));
        Assert.Contains("palettegen", RecordingTrimmer.BuildArguments("a.gif", "b.gif", S(0), S(5)));
    }
}
