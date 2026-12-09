using NAudio.Wave;
using OddSnap.Capture;
using Xunit;

namespace OddSnap.Tests;

public sealed class VideoRecorderTests
{
    private static readonly WaveFormat Format = new(48000, 16, 2);

    [Theory]
    [InlineData(0, -1, 0)]
    [InlineData(16.7, 0, 1)]
    [InlineData(10, 0, 1)] // woke up early: still the next one
    [InlineData(1000, 3, 60)] // the encoder was behind: skip what was missed
    public void AFrameBelongsToTheMomentItWasTaken(double milliseconds, long previous, long expected)
        => Assert.Equal(expected, VideoRecorder.GetFrameNumber(TimeSpan.FromMilliseconds(milliseconds), previous, 60));

    [Fact]
    public void SoundAfterASilenceIsNotMovedForward()
    {
        using var file = new MemoryStream();
        using (var sound = new RecordedSound(file, Format))
        {
            var piece = Enumerable.Repeat((byte)1, Format.AverageBytesPerSecond / 10).ToArray();
            sound.Write(piece, piece.Length, TimeSpan.FromSeconds(0.1));
            sound.Write(piece, piece.Length, TimeSpan.FromSeconds(5)); // nothing played in between
        }

        using var reader = new WaveFileReader(new MemoryStream(file.ToArray()));
        var samples = new byte[reader.Length];
        reader.ReadExactly(samples);
        Assert.Equal(5, reader.TotalTime.TotalSeconds, 2);
        Assert.Equal(1, samples[0]);
        Assert.Equal(0, samples[Format.AverageBytesPerSecond * 2]);
        Assert.Equal(1, samples[^1]);
    }

    [Theory]
    [InlineData(1.0)]
    [InlineData(1.1)] // a little late is normal
    [InlineData(0.9)]
    public void SteadySoundIsLeftAlone(double recordedSeconds)
        => Assert.Equal(0, RecordedSound.GetMissingBytes(
            Format.AverageBytesPerSecond * 9 / 10, Format.AverageBytesPerSecond / 10, TimeSpan.FromSeconds(recordedSeconds), Format));
}
