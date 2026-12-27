using System.Diagnostics;
using NAudio.Wave;
using OddSnap.Capture;
using Xunit;

namespace OddSnap.Tests;

/// <summary>Sound encoded while recording has to be exactly what encoding it afterwards gives.</summary>
public sealed class LiveSoundTests : IDisposable
{
    private const double Length = 31.7;
    private readonly string _folder = Directory.CreateTempSubdirectory("oddsnap_test_").FullName;

    public void Dispose() => Directory.Delete(_folder, recursive: true);

    [Theory]
    [InlineData("mp4", true, false)]
    [InlineData("mp4", false, true)]
    [InlineData("mp4", true, true)]
    [InlineData("mkv", true, true)]
    [InlineData("webm", true, false)]
    [InlineData("webm", true, true)]
    public void IsTheSameAsEncodingItAfterwards(string extension, bool desktop, bool microphone)
    {
        if (VideoRecorder.FindFfmpeg() is not { } ffmpeg)
            return; // nothing to encode with on this PC

        string codec = extension == "webm" ? "libopus" : "aac";
        string video = Path.Combine(_folder, "video." + extension), afterwards = Path.Combine(_folder, "afterwards." + extension), live = Path.Combine(_folder, "live." + extension);
        Run(ffmpeg, $"-y -f lavfi -i testsrc=s=64x64:r=10:d={Length} {(extension == "webm" ? "-c:v libvpx-vp9 -deadline realtime -cpu-used 8" : "-c:v libx264")} \"{video}\"");

        var sources = new List<(RecordedSound, string)>();
        if (desktop)
            sources.Add(Create("desktop.wav", VideoRecorder.DesktopSoundFormat));
        if (microphone)
            sources.Add(Create("microphone.wav", VideoRecorder.MicrophoneSoundFormat));
        long now = 0;
        using (var sound = new LiveSound(ffmpeg, sources, Path.Combine(_folder, codec == "aac" ? "sound.m4a" : "sound.mka"), codec, () => TimeSpan.FromMilliseconds(Interlocked.Read(ref now))))
        {
            for (int step = 1; step <= Length * 10 + 3; step++) // a little is recorded after the picture has stopped
            {
                Interlocked.Exchange(ref now, step * 100);
                // The desktop is silent at first and for a while in between. The microphone is unplugged halfway.
                if (desktop && step is > 7 and < 100 or > 280)
                    Write(sources[0].Item1, step);
                if (microphone && step < 160)
                    Write(sources[^1].Item1, step);
                if (step is 275 or 315)
                    Assert.True(SpinWait.SpinUntil(() => sound.Encoded.TotalMilliseconds >= step * 100 - LiveSound.SilentAfter.TotalMilliseconds, 20_000)); // nothing is left for later, sound or not
            }

            foreach (var (recorded, _) in sources)
                recorded.Dispose();
            Assert.True(sound.Finish(TimeSpan.FromSeconds(Length)));
            Run(ffmpeg, VideoRecorder.BuildJoinArguments(video, sound.Path, live, Length));
        }

        Run(ffmpeg, VideoRecorder.BuildMuxArguments(video, sources.Select(source => source.Item2).ToArray(), afterwards, codec, Length));
        string expected = Packets(ffmpeg, afterwards);
        Assert.True(expected.Split('\n').Length > 100);
        Assert.Equal(expected, Packets(ffmpeg, live));
    }

    [Fact]
    public void SoundThatCameTooLateIsNotLeftOut()
    {
        if (VideoRecorder.FindFfmpeg() is not { } ffmpeg)
            return;

        var source = Create("desktop.wav", VideoRecorder.DesktopSoundFormat);
        long now = 0;
        using var sound = new LiveSound(ffmpeg, [source], Path.Combine(_folder, "sound.m4a"), "aac", () => TimeSpan.FromMilliseconds(Interlocked.Read(ref now)));
        Write(source.Sound, 1);
        Interlocked.Exchange(ref now, 15_000);
        Assert.True(SpinWait.SpinUntil(() => sound.Encoded.TotalSeconds >= 5, 20_000));
        var held = new byte[VideoRecorder.DesktopSoundFormat.AverageBytesPerSecond * 13]; // the system was holding on to it
        source.Sound.Write(held, held.Length, TimeSpan.FromSeconds(15));
        source.Sound.Dispose();
        Assert.True(source.Sound.CameTooLate);
        Assert.False(sound.Finish(TimeSpan.FromSeconds(15)));
    }

    [Fact]
    public void AnEncoderThatFailsLosesNothing()
    {
        if (VideoRecorder.FindFfmpeg() is not { } ffmpeg)
            return;

        var source = Create("desktop.wav", VideoRecorder.DesktopSoundFormat);
        using var sound = new LiveSound(ffmpeg, [source], Path.Combine(_folder, "missing", "sound.m4a"), "aac", () => TimeSpan.FromSeconds(1));
        for (int step = 1; step <= 50; step++)
            Write(source.Sound, step);
        source.Sound.Dispose();
        Assert.False(sound.Finish(TimeSpan.FromSeconds(5)));
        using var reader = new WaveFileReader(source.WavPath);
        Assert.Equal(5, reader.TotalTime.TotalSeconds, 3);
    }

    private (RecordedSound Sound, string WavPath) Create(string name, WaveFormat format)
    {
        string path = Path.Combine(_folder, name);
        return (new RecordedSound(path, format), path);
    }

    /// <summary>A tenth of a second of a tone, louder and quieter by turns, that ends at this step.</summary>
    private static void Write(RecordedSound sound, int step)
    {
        var format = sound.Format;
        var piece = new byte[format.AverageBytesPerSecond / 10];
        for (int i = 0; i < piece.Length / 2; i++)
            BitConverter.TryWriteBytes(piece.AsSpan(i * 2), (short)(Math.Sin(((step - 1) * piece.Length / 2 + i) * 0.03 * format.Channels) * (step % 7) * 4500));
        sound.Write(piece, piece.Length, TimeSpan.FromMilliseconds(step * 100));
    }

    /// <summary>When each piece of encoded sound is played, and what is in it.</summary>
    private static string Packets(string ffmpeg, string path)
        => string.Join('\n', Run(ffmpeg, $"-i \"{path}\" -map 0:a -c copy -f framemd5 -").Split('\n').Where(line => line.Contains(',') && line[0] != '#').Select(line => line.Split(',')).Select(part => $"{part[1]} {part[4]} {part[5]}"));

    private static string Run(string ffmpeg, string arguments)
    {
        using var process = Process.Start(new ProcessStartInfo(ffmpeg, "-hide_banner -loglevel error " + arguments)
        {
            UseShellExecute = false,
            CreateNoWindow = true,
            RedirectStandardOutput = true,
        })!;
        string text = process.StandardOutput.ReadToEnd();
        process.WaitForExit();
        Assert.Equal(0, process.ExitCode);
        return text.ReplaceLineEndings("\n");
    }
}
