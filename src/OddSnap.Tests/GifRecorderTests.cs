using OddSnap.Capture;
using Xunit;

namespace OddSnap.Tests;

public sealed class GifRecorderTests
{
    [Theory]
    [InlineData(49, 3.75, 15, 13.067)] // slower than asked: play at the captured rate
    [InlineData(61, 4.0, 15, 15)]      // the first frame must not push it above the requested rate
    [InlineData(1, 0.01, 15, 15)]
    [InlineData(0, 0, 15, 15)]
    public void PlaybackRunsAtTheCapturedRate(int frames, double seconds, int requested, double expected)
        => Assert.Equal(expected, GifRecorder.GetPlaybackFps(frames, TimeSpan.FromSeconds(seconds), requested), 2);

    [Theory]
    [InlineData(15)]
    [InlineData(13.067)]
    [InlineData(30)]
    public void FrameDelaysAddUpToTheRecordedTime(double fps)
    {
        int total = Enumerable.Range(0, 150).Sum(i => GifRecorder.GetFrameDelayMs(i, fps));

        Assert.InRange(total, 150_000 / fps - 10, 150_000 / fps + 10);
    }
}
