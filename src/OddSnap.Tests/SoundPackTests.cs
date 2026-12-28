using System.IO;
using NAudio.Wave;
using OddSnap.Capture;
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
    public void SoundsStartAtOnceFadeOutAndAreAboutAsLoudAsEachOther()
    {
        foreach (var pack in Enum.GetValues<SoundPack>())
        {
            var loudness = new List<double>();
            foreach (var sound in Enum.GetValues<SoundEvent>())
            {
                var samples = Read(SoundPackSynth.Render(pack, sound), out _);
                float peak = samples.Max(Math.Abs);
                Assert.True(Array.FindIndex(samples, s => Math.Abs(s) > peak * 0.05f) < 2 * 44_100 * 0.003, $"{pack} {sound} starts late");
                Assert.True(samples[^400..].Max(Math.Abs) < peak * 0.01f, $"{pack} {sound} is cut off");
                if (sound is not (SoundEvent.UploadStart or SoundEvent.Capture))
                    loudness.Add(10 * Math.Log10(samples.Sum(s => (double)s * s)));
            }
            Assert.True(loudness.Max() - loudness.Min() < 6, $"{pack}: {loudness.Max() - loudness.Min():0.0} dB apart");
        }
    }

    [Fact]
    public void ARecordingDoesNotHearItsOwnStart()
    {
        foreach (var pack in Enum.GetValues<SoundPack>())
        {
            var start = SoundPackSynth.Render(pack, SoundEvent.RecordStart);
            Read(start, out var length);
            Assert.True(length.TotalMilliseconds < RecordingForm.RecordingWarmupDelayMs, $"{pack}: {length.TotalMilliseconds} ms");
            Assert.NotEqual(start, SoundPackSynth.Render(pack, SoundEvent.RecordStop));
        }
    }

    [Fact]
    public void CapturesInARowAreAlmostTheSame()
    {
        foreach (var pack in Enum.GetValues<SoundPack>())
        {
            var takes = Enumerable.Range(0, 5).Select(take => Read(SoundPackSynth.Render(pack, SoundEvent.Capture, take), out _)).ToArray();
            var levels = takes.Select(take => 10 * Math.Log10(take.Sum(s => (double)s * s))).ToArray();
            Assert.Equal(5, takes.Select(take => take.Sum(s => (double)s * s)).Distinct().Count());
            Assert.True(levels.Max() - levels.Min() < 2, $"{pack}: {levels.Max() - levels.Min():0.0} dB apart");
        }
    }

    private static float[] Read(byte[] wav, out TimeSpan length)
    {
        using var reader = new WaveFileReader(new MemoryStream(wav));
        length = reader.TotalTime;
        var samples = new List<float>();
        while (reader.ReadNextSampleFrame() is { } frame)
            samples.AddRange(frame);
        return [.. samples];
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
    public void AWavWithNothingInItIsRejected()
    {
        var path = Path.Combine(Path.GetTempPath(), $"oddsnap-empty-{Guid.NewGuid():N}.wav");
        try
        {
            using (new WaveFileWriter(path, new WaveFormat(44_100, 16, 2))) { }
            Assert.ThrowsAny<Exception>(() => SoundService.LoadSoundFile(path));
        }
        finally
        {
            File.Delete(path);
        }
    }

    [Fact]
    public async Task ASlowOlderSoundFileDoesNotReplaceANewerOne()
    {
        using var goOn = new ManualResetEventSlim();
        byte[] old = [1], newer = [2];
        try
        {
            var slow = SoundService.SetCustomCaptureSound("old.wav", _ => { goOn.Wait(TimeSpan.FromSeconds(20)); return old; });
            await SoundService.SetCustomCaptureSound("new.wav", _ => newer);
            goOn.Set();
            await slow;
            Assert.Same(newer, SoundService.CustomCaptureSound);

            goOn.Reset();
            slow = SoundService.SetCustomCaptureSound("old.wav", _ => { goOn.Wait(TimeSpan.FromSeconds(20)); return old; });
            SoundService.SetCustomCaptureSound(null);
            goOn.Set();
            await slow;
            Assert.Null(SoundService.CustomCaptureSound);
        }
        finally
        {
            goOn.Set();
            SoundService.SetCustomCaptureSound(null);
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
