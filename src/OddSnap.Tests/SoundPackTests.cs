using System.IO;
using NAudio.Wave;
using OddSnap.Models;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

[Collection("SoundService")]
public sealed class SoundPackTests
{
    [Fact]
    public void EveryPackProducesPlayableSoundsForEveryEvent()
    {
        var original = SoundService.CurrentPack;
        try
        {
            foreach (var pack in Enum.GetValues<SoundPack>())
            {
                SoundService.SetPack(pack);
                foreach (var wav in SoundService.GenerateAllEventSounds())
                {
                    using var reader = new WaveFileReader(new MemoryStream(wav));
                    Assert.Equal(16, reader.WaveFormat.BitsPerSample);
                    Assert.InRange(reader.TotalTime.TotalMilliseconds, 20, 600);

                    // Audible, but never clipping hard.
                    var samples = new short[reader.Length / 2];
                    var bytes = new byte[reader.Length];
                    reader.ReadExactly(bytes);
                    Buffer.BlockCopy(bytes, 0, samples, 0, bytes.Length);
                    int peak = samples.Max(s => Math.Abs((int)s));
                    Assert.InRange(peak, 1500, short.MaxValue);
                }
            }
        }
        finally
        {
            SoundService.SetPack(original);
        }
    }

    [Fact]
    public void CustomSoundFilesAreDecodedAndCappedToMaxLength()
    {
        var path = Path.Combine(Path.GetTempPath(), $"oddsnap-sound-{Guid.NewGuid():N}.wav");
        try
        {
            // 8 seconds of a 440 Hz tone at 48 kHz stereo.
            var format = new WaveFormat(48_000, 16, 2);
            using (var writer = new WaveFileWriter(path, format))
            {
                var frame = new byte[4];
                for (int i = 0; i < 48_000 * 8; i++)
                {
                    short value = (short)(Math.Sin(2 * Math.PI * 440 * i / 48_000.0) * 8000);
                    BitConverter.GetBytes(value).CopyTo(frame, 0);
                    BitConverter.GetBytes(value).CopyTo(frame, 2);
                    writer.Write(frame, 0, frame.Length);
                }
            }

            var wav = SoundService.LoadSoundFile(path);

            using var reader = new WaveFileReader(new MemoryStream(wav));
            Assert.Equal(44_100, reader.WaveFormat.SampleRate);
            Assert.Equal(16, reader.WaveFormat.BitsPerSample);
            Assert.InRange(reader.TotalTime.TotalSeconds,
                SoundService.MaxCustomSoundLength.TotalSeconds - 0.1,
                SoundService.MaxCustomSoundLength.TotalSeconds + 0.1);
        }
        finally
        {
            File.Delete(path);
        }
    }

    [Fact]
    public void NonAudioFilesAreRejected()
    {
        var path = Path.Combine(Path.GetTempPath(), $"oddsnap-not-audio-{Guid.NewGuid():N}.mp3");
        try
        {
            File.WriteAllText(path, "not audio");
            Assert.ThrowsAny<Exception>(() => SoundService.LoadSoundFile(path));
        }
        finally
        {
            File.Delete(path);
        }
    }
}
