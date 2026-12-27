using System.Diagnostics;
using System.Drawing;
using System.IO;
using OddSnap.Capture;
using OddSnap.Models;
using OddSnap.Services;
using Vortice.Direct3D;
using Vortice.Direct3D11;
using Vortice.DXGI;
using Xunit;

namespace OddSnap.Tests;

/// <summary>Which encoder a recording gets. Only the last test needs a graphics card, and skips itself without.</summary>
[Collection(MadeUpScreen.Name)]
public sealed class VideoEncodersTests : IDisposable
{
    private static readonly Size Usual = new(1920, 1080);
    private readonly string _folder = Directory.CreateTempSubdirectory("oddsnap_test_").FullName;
    private readonly string _ffmpeg;
    private readonly List<string> _tried = [];
    private readonly EncoderFinder _before = VideoEncoders.Finder;
    private string? _cards = "Card 1.0";

    public VideoEncodersTests() => File.WriteAllText(_ffmpeg = Path.Combine(_folder, "ffmpeg.exe"), "one");

    public void Dispose()
    {
        ScreenRegionStream.Synthetic = null;
        VideoEncoders.Finder = _before;
        Directory.Delete(_folder, recursive: true);
    }

    private EncoderFinder CreateFinder(params string[] working) => new(
        (_, encoder) => { _tried.Add(encoder.Name); return working.Contains(encoder.Name); }, () => _cards, Path.Combine(_folder, "found", "encoder.txt"));

    [Theory]
    [InlineData(RecordingEncoder.GraphicsCard, "nvenc", "nvenc", "nvenc-older")]
    [InlineData(RecordingEncoder.GraphicsCard, "nvenc-older", "nvenc-older")]
    [InlineData(RecordingEncoder.GraphicsCard, "x264")]
    [InlineData(RecordingEncoder.Processor, "x264", "nvenc")]
    public async Task TheBestOneThatWorksIsChosen(RecordingEncoder choice, string expected, params string[] working)
    {
        var finder = CreateFinder(working);
        await finder.FindAsync(_ffmpeg);
        Assert.Equal(expected, finder.Choose(choice, _ffmpeg, Usual).Name);
    }

    [Fact]
    public async Task NothingIsTriedForTheProcessor()
    {
        CreateFinder("nvenc").Choose(RecordingEncoder.Processor, _ffmpeg, Usual);
        _cards = null; // Linux and macOS
        Assert.Null(await CreateFinder("nvenc").FindAsync(_ffmpeg));
        Assert.Empty(_tried);
    }

    [Theory]
    [InlineData(100, 1080)]
    [InlineData(1920, 100)]
    [InlineData(5120, 1440)]
    public async Task SizesThatTheCardCantDoAreLeftToTheProcessor(int width, int height)
    {
        var finder = CreateFinder("nvenc");
        await finder.FindAsync(_ffmpeg);
        Assert.Equal("x264", finder.Choose(RecordingEncoder.GraphicsCard, _ffmpeg, new Size(width, height)).Name);
    }

    [Fact]
    public async Task AutomaticNeverWaits()
    {
        using var ready = new ManualResetEventSlim();
        var finder = new EncoderFinder((_, _) => { ready.Wait(TestContext.Current.CancellationToken); return true; }, () => _cards, Path.Combine(_folder, "encoder.txt"));
        Assert.Equal("x264", finder.Choose(RecordingEncoder.Automatic, _ffmpeg, Usual).Name);
        ready.Set();
        await finder.FindAsync(_ffmpeg);
        Assert.Equal("nvenc", finder.Choose(RecordingEncoder.Automatic, _ffmpeg, Usual).Name);
    }

    [Fact]
    public async Task TheAnswerIsKeptUntilFfmpegOrTheDriverChanges()
    {
        Assert.Equal("nvenc-older", (await CreateFinder("nvenc-older").FindAsync(_ffmpeg))!.Name);
        Assert.Equal(["nvenc", "nvenc-older"], _tried);
        _tried.Clear();

        var again = CreateFinder("nvenc-older");
        Assert.Equal("nvenc-older", (await again.FindAsync(_ffmpeg))!.Name);
        await again.FindAsync(_ffmpeg);
        Assert.Empty(_tried);

        _cards = "Card 2.0";
        Assert.Equal("nvenc", (await CreateFinder("nvenc").FindAsync(_ffmpeg))!.Name);
        Assert.Equal(["nvenc"], _tried);

        File.WriteAllText(_ffmpeg, "a newer one");
        Assert.Null(await CreateFinder().FindAsync(_ffmpeg));
        Assert.Equal(1 + VideoEncoders.OnCard.Count, _tried.Count);
        _tried.Clear();
        Assert.Null(await CreateFinder("nvenc").FindAsync(_ffmpeg)); // for a few days
        Assert.Empty(_tried);
        File.SetLastWriteTimeUtc(Path.Combine(_folder, "found", "encoder.txt"), DateTime.UtcNow.AddDays(-4));
        Assert.Equal("nvenc", (await CreateFinder("nvenc").FindAsync(_ffmpeg))!.Name);
    }

    [Fact]
    public async Task ACardThatFailedInARecordingIsLeftOutUntilTheNextStart()
    {
        var finder = CreateFinder("nvenc", "nvenc-older");
        await finder.FindAsync(_ffmpeg);
        finder.Forget();
        Assert.Null(await finder.FindAsync(_ffmpeg));
        Assert.Equal("nvenc", (await CreateFinder("nvenc").FindAsync(_ffmpeg))!.Name);
    }

    [Fact]
    public void EveryEncoderIsAskedForTheSameKindOfVideo()
    {
        foreach (var encoder in VideoEncoders.OnCard)
        {
            string direct = VideoRecorder.BuildVideoCodecArguments(VideoRecorder.Format.MP4, 60, 1920, 1080, 1920, 1080, false, nv12: true, encoder);
            Assert.Contains(" -g 120", direct);
            Assert.Contains(" -maxrate 19906560 -bufsize 39813120", direct);
            Assert.Contains(" -movflags +frag_keyframe", direct);
            Assert.Contains("-vf \"setparams=", direct);
            Assert.DoesNotContain("scale=", direct);

            // Made smaller, or with the camera: FFmpeg converts it with the right colors, and never the card.
            string scaled = VideoRecorder.BuildVideoCodecArguments(VideoRecorder.Format.MKV, 60, 2560, 1440, 1920, 1080, true, nv12: false, encoder);
            Assert.Contains("scale=out_color_matrix=bt709:out_range=tv:flags=accurate_rnd+full_chroma_int,format=nv12,setparams=", scaled);
            Assert.All([direct, scaled], arguments => Assert.Contains(" -pix_fmt nv12 -color_range tv -colorspace bt709", arguments));
        }

        Assert.Contains("-c:v libx264 -preset veryfast -profile:v high -crf 15 -g 120 -threads 0 -pix_fmt yuv420p", VideoRecorder.BuildVideoCodecArguments(VideoRecorder.Format.MP4, 60, 1920, 1080, 1920, 1080, false));
        Assert.Contains("-c:v libvpx-vp9 -deadline realtime -cpu-used 8 -row-mt 1 -threads 0 -crf 22 -b:v 0 -g 120 -pix_fmt yuv420p", VideoRecorder.BuildVideoCodecArguments(VideoRecorder.Format.WebM, 60, 1920, 1080, 1920, 1080, false, nv12: true));
        Assert.Contains(" -cq 30 ", VideoEncoders.OnCard[0].GetArguments(60, quality: VideoQuality.Standard with { Nvenc = 30 }));
    }

    [Fact]
    public void ARecordingCanBeMatchedWithWhatItWasMadeWith()
    {
        var nvenc = VideoEncoders.OnCard[0];
        string[] ways = VideoEncoders.GetRecordingArguments(VideoRecorder.Format.MP4, 60, Usual, nvenc).ToArray();
        Assert.StartsWith(nvenc.GetArguments(60), ways[0]);
        Assert.Contains("veryfast", ways[1]);
        Assert.Equal(ways.Length, ways.Distinct().Count());
        Assert.Equal(VideoEncoders.OnCard.Count + 2, ways.Length);
        Assert.All(VideoEncoders.GetRecordingArguments(VideoRecorder.Format.WebM, 60, Usual), way => Assert.Contains("vp9", way));
    }

    [Theory]
    [InlineData("PSNR y:49.844863 u:36.98 v:34.34 average:39.93", 49.844863)]
    [InlineData("PSNR y:inf u:inf v:inf", 100)]
    [InlineData("Error", 0)]
    public void ReadsHowGoodAPictureIs(string output, double expected) => Assert.Equal(expected, VideoEncoders.ReadPsnr(output));

    /// <summary>The card says yes when asked and no when recording: nothing of the start may be missing.</summary>
    [Theory]
    [InlineData("-c:v libx264 -preset nonsense", 322, 40)]
    [InlineData("-c:v libx264 -preset nonsense", 1280, 40)] // larger than the pipe
    [InlineData("-c:v no-such-encoder", 322, 40)]
    [InlineData("-c:v libx264 -preset nonsense", 322, 3)] // stopped before FFmpeg has failed
    [InlineData("-c:v libx264 -preset nonsense", 1280, 3)]
    public async Task TheProcessorTakesOverFromTheFirstPicture(string broken, int width, int pictures)
    {
        if (VideoRecorder.FindFfmpeg() is not { } ffmpeg)
            return; // nothing to encode with on this PC

        VideoEncoders.Finder = CreateFinder("nvenc");
        await VideoEncoders.Finder.FindAsync(ffmpeg);
        var messages = new List<string>();
        var (levels, first, recorder) = Record(ffmpeg, new Size(width, 182), VideoEncoders.OnCard[0] with { WriteArguments = (_, _, _) => broken }, messages, pictures);

        Assert.Equal("x264", recorder.Encoder.Name);
        Assert.Contains("processor", Assert.Single(messages));
        Assert.InRange(levels.Length, recorder.FrameCount - 1, recorder.FrameCount + 1);
        Assert.InRange(levels[0], first - 1, first + 1);
        Assert.Equal(levels.Order(), levels);
        Assert.InRange(levels[^1], levels[0] + (pictures > 3 ? 20 : 3), 255);
        Assert.NotEqual("nvenc", (await VideoEncoders.Finder.FindAsync(ffmpeg))?.Name);
    }

    [Fact]
    public async Task TheGraphicsCardOfThisPcRecords()
    {
        var finder = new EncoderFinder(_before.Works, () => "this", Path.Combine(_folder, "real.txt"));
        if (VideoRecorder.FindFfmpeg() is not { } ffmpeg || await finder.FindAsync(ffmpeg) is not { } encoder)
        {
            Assert.Skip("No graphics card that encodes, or no FFmpeg.");
            return;
        }

        VideoEncoders.Finder = finder;
        var messages = new List<string>();
        var (levels, first, recorder) = Record(ffmpeg, new Size(640, 360), null, messages);
        Assert.Equal(encoder, recorder.Encoder);
        Assert.Empty(messages);
        Assert.InRange(levels.Length, recorder.FrameCount - 1, recorder.FrameCount + 1);
        Assert.InRange(levels[0], first - 1, first + 1);
        Assert.Equal(levels.Order(), levels);
    }

    private const string OpensEncoder = "echo Output #0, mp4, to 'x': 1>&2\r\n";
    private const string Waits = "ping -n 2 127.0.0.1 >nul\r\n";
    private const string NeverAnswers = "ping -n 90 127.0.0.1 >nul\r\n";
    private const string RealFfmpeg = "\"{0}\" %*\r\n";
    private const string Fails = "exit /b 1\r\n";

    /// <summary>Every way in which the card can fail before there is anything to play: no picture may be missing.</summary>
    [Theory]
    [InlineData(Fails)]
    [InlineData(OpensEncoder + Waits + Fails)]
    [InlineData(NeverAnswers)]
    [InlineData(OpensEncoder + NeverAnswers)]
    public async Task NoPictureIsLostToTheGraphicsCard(string script)
    {
        if (await UseCard() is not { } ffmpeg)
            return; // nothing to encode with on this PC

        var messages = new List<string>();
        var (levels, first, recorder) = Record(ffmpeg, new Size(642, 182), VideoEncoders.OnCard[0], messages, script: script);
        Assert.Equal("x264", recorder.Encoder.Name);
        Assert.False(recorder.EndedEarly);
        Assert.Single(messages);
        Assert.InRange(levels.Length, recorder.FrameCount - 1, recorder.FrameCount + 1);
        Assert.InRange(levels[0], first - 1, first + 1);
        Assert.Equal(levels.Order(), levels);
        Assert.InRange(levels[^1], levels[0] + 20, 255);
        Assert.Null(await VideoEncoders.Finder.FindAsync(ffmpeg));
    }

    /// <summary>The first pictures were given back already, and the file is still empty. The rest is recorded.</summary>
    [Fact]
    public async Task ARecordingGoesOnWhenTheCardFailsBeforeAnythingIsInTheFile()
    {
        if (await UseCard() is not { } ffmpeg)
            return; // nothing to encode with on this PC

        var (levels, _, recorder) = Record(ffmpeg, new Size(642, 182), VideoEncoders.OnCard[0], [], 60,
            OpensEncoder + "echo frame=    9 fps=9.0 q=1.0 1>&2\r\n" + Waits + Fails);
        Assert.Equal("x264", recorder.Encoder.Name);
        Assert.InRange(levels.Length, recorder.FrameCount - 1, recorder.FrameCount + 1); // so the sound still fits
        Assert.InRange(levels[^1], levels[0] + 20, 255);
    }

    [Theory]
    [InlineData("", true)]
    [InlineData("echo [out#0/mp4] Error muxing a packet: No space left on device 1>&2\r\n", false)]
    public async Task WhatWasRecordedIsKeptWhenTheCardFailsLater(string says, bool isTheCard)
    {
        if (await UseCard() is not { } ffmpeg)
            return; // nothing to encode with on this PC

        // It encodes two seconds and is gone then.
        var encoder = VideoEncoders.OnCard[0] with { WriteArguments = (_, _, _) => "-c:v libx264 -preset ultrafast -g 15 -t 2" };
        var (levels, first, recorder) = Record(ffmpeg, new Size(642, 182), encoder, [], int.MaxValue, RealFfmpeg + says + Fails);
        Assert.True(recorder.EndedEarly);
        Assert.Equal(isTheCard, recorder.CardFailed);
        Assert.InRange(levels.Length, 30, 62);
        Assert.InRange(levels[0], first - 1, first + 1);
        Assert.Equal(isTheCard, await VideoEncoders.Finder.FindAsync(ffmpeg) is null);
    }

    [Fact]
    public async Task TheProcessorTakesOverWhenThereIsNoMemoryLeftToWait()
    {
        if (await UseCard() is not { } ffmpeg)
            return; // nothing to encode with on this PC

        using var recorder = new VideoRecorder(ShowPictures(new Size(642, 182)), fps: 30)
        {
            EncoderForTests = VideoEncoders.OnCard[0], CardFfmpegForTests = Pretend(ffmpeg, NeverAnswers), StartMemory = 10 * 642 * 182 * 3 / 2,
        };
        string path = Path.Combine(_folder, "recording.mp4");
        recorder.Start(path);
        Assert.True(SpinWait.SpinUntil(() => recorder.CapturedFrameCount >= 60, 30_000));
        Assert.Equal("x264", recorder.Encoder.Name);
        recorder.StopAndEncode(path);
        Assert.False(recorder.EndedEarly);
    }

    /// <summary>The encoder runs but has not shown a result yet, and there is no memory to keep more pictures.</summary>
    [Fact]
    public async Task TheCardGoesOnWhenItWorksButPicturesCantBeKept()
    {
        if (await UseCard() is not { } ffmpeg)
            return; // nothing to encode with on this PC

        var encoder = VideoEncoders.OnCard[0] with { WriteArguments = (_, _, _) => "-c:v libx264 -preset ultrafast -loglevel error -nostats" };
        var (levels, _, recorder) = Record(ffmpeg, new Size(642, 182), encoder, [], 60, OpensEncoder + RealFfmpeg, memory: 10 * 642 * 182 * 3 / 2);
        Assert.Equal("nvenc", recorder.Encoder.Name);
        Assert.False(recorder.EndedEarly);
        Assert.InRange(levels.Length, recorder.FrameCount - 1, recorder.FrameCount + 1);
    }

    [Fact]
    public async Task ThatTheCardCantEncodeIsSaidOnce()
    {
        VideoEncoders.Finder = CreateFinder();
        if (VideoRecorder.FindFfmpeg() is not { } ffmpeg)
            return; // nothing to encode with on this PC

        await VideoEncoders.Finder.FindAsync(ffmpeg);
        var messages = new List<string>();
        for (int i = 0; i < 2; i++)
            Assert.Equal("x264", Record(ffmpeg, new Size(322, 182), null, messages, 5).Recorder.Encoder.Name);
        Assert.Single(messages);
    }

    [Fact]
    public async Task AFailureThatPassesIsNotRememberedForGood()
    {
        // A recording failed, and it is asked again after that.
        var finder = CreateFinder("nvenc", "nvenc-older");
        await finder.FindAsync(_ffmpeg);
        finder.Forget();
        await finder.FindAsync(_ffmpeg);
        Assert.Equal("nvenc", (await CreateFinder("nvenc", "nvenc-older").FindAsync(_ffmpeg))!.Name);

        // The best one was busy the first time.
        _cards = "Card 2.0";
        Assert.Equal("nvenc-older", (await CreateFinder("nvenc-older").FindAsync(_ffmpeg))!.Name);
        File.SetLastWriteTimeUtc(Path.Combine(_folder, "found", "encoder.txt"), DateTime.UtcNow.AddDays(-4));
        Assert.Equal("nvenc", (await CreateFinder("nvenc", "nvenc-older").FindAsync(_ffmpeg))!.Name);
    }

    [Fact]
    public async Task ChoosingNeverWaitsOrFails()
    {
        using var ready = new ManualResetEventSlim();
        var slow = new EncoderFinder((_, _) => { ready.Wait(10_000); return true; }, () => _cards, Path.Combine(_folder, "encoder.txt"));
        var watch = Stopwatch.StartNew();
        Assert.Equal("x264", slow.Choose(RecordingEncoder.GraphicsCard, _ffmpeg, Usual).Name);
        Assert.InRange(watch.Elapsed.TotalSeconds, 0, 1);
        ready.Set();
        await slow.FindAsync(_ffmpeg);

        var broken = new EncoderFinder((_, _) => true, () => throw new InvalidOperationException("No graphics driver."), Path.Combine(_folder, "encoder.txt"));
        Assert.Equal("x264", broken.Choose(RecordingEncoder.GraphicsCard, _ffmpeg, Usual).Name);
        Assert.Null(await broken.FindAsync(_ffmpeg));
    }

    private async Task<string?> UseCard()
    {
        VideoEncoders.Finder = CreateFinder("nvenc");
        if (VideoRecorder.FindFfmpeg() is { } ffmpeg)
            await VideoEncoders.Finder.FindAsync(ffmpeg);
        return VideoRecorder.FindFfmpeg();
    }

    /// <summary>Something that is started like FFmpeg and does what the script says.</summary>
    private string Pretend(string ffmpeg, string script)
    {
        string path = Path.Combine(_folder, "pretend.cmd");
        File.WriteAllText(path, "@echo off\r\n" + script.Replace("{0}", ffmpeg));
        return path;
    }

    [Fact]
    public async Task ARecordingWithoutPicturesIsNotTheFaultOfTheEncoder()
    {
        if (VideoRecorder.FindFfmpeg() is not { } ffmpeg)
            return; // nothing to encode with on this PC

        VideoEncoders.Finder = CreateFinder("nvenc");
        await VideoEncoders.Finder.FindAsync(ffmpeg);
        using var stopping = new ManualResetEventSlim();
        ScreenRegionStream.Synthetic = new(new Rectangle(-31000, -31000, 322, 182), (_, _) => { stopping.Wait(20_000); return null; }, DriverType.Warp);
        string path = Path.Combine(_folder, "empty.mp4");
        // Any encoder that works will do here.
        using var recorder = new VideoRecorder(new Rectangle(-31000, -31000, 322, 182), fps: 30) { EncoderForTests = VideoEncoders.OnCard[0] with { WriteArguments = VideoEncoders.X264.WriteArguments } };
        recorder.Start(path);
        var stop = Task.Run(() => recorder.StopAndEncode(path), TestContext.Current.CancellationToken);
        await Task.Delay(300, TestContext.Current.CancellationToken); // it has asked to stop by then
        stopping.Set();
        await Assert.ThrowsAsync<InvalidOperationException>(() => stop);
        Assert.Equal(0, recorder.CapturedFrameCount);
        Assert.Equal("nvenc", recorder.Encoder.Name);
        Assert.Equal("nvenc", (await VideoEncoders.Finder.FindAsync(ffmpeg))!.Name);
    }

    [Fact]
    public void CancellingWhileTheEncoderFailsLeavesNothingRunning()
    {
        if (VideoRecorder.FindFfmpeg() is null)
            return; // nothing to encode with on this PC

        VideoEncoders.Finder = CreateFinder("nvenc");
        string path = Path.Combine(_folder, "cancelled.mp4");
        using var recorder = new VideoRecorder(ShowPictures(new Size(1280, 182)), fps: 30, encoder: RecordingEncoder.GraphicsCard) { EncoderForTests = VideoEncoders.OnCard[0] with { WriteArguments = (_, _, _) => "-c:v no-such-encoder" } };
        recorder.Start(path);
        var watch = Stopwatch.StartNew();
        recorder.Discard();
        Assert.InRange(watch.Elapsed.TotalSeconds, 0, 10);
        Assert.Equal("nvenc", recorder.Encoder.Name); // it did not start over for nothing
        Assert.False(File.Exists(path));
    }

    private static Rectangle ShowPictures(Size size)
    {
        var region = new Rectangle(new Point(-31000, -31000), size); // nothing of the real screen
        ID3D11Texture2D? texture = null;
        int shown = 0;
        ScreenRegionStream.Synthetic = new(region, (device, context) =>
        {
            texture ??= device.CreateTexture2D(new Texture2DDescription(Format.B8G8R8A8_UNorm, (uint)size.Width, (uint)size.Height, 1, 1, BindFlags.ShaderResource));
            var pixels = new byte[size.Width * size.Height * 4];
            int level = Math.Min(10 + 3 * shown++, 250);
            System.Runtime.InteropServices.MemoryMarshal.Cast<byte, int>(pixels.AsSpan()).Fill(Color.FromArgb(level, level, level).ToArgb());
            context.UpdateSubresource(pixels, texture, 0, (uint)size.Width * 4);
            return texture;
        }, DriverType.Warp);
        return region;
    }

    /// <summary>Records a screen that gets 3 brighter with every picture, so a lost one shows.</summary>
    /// <returns>How bright each picture of the video is, and how bright the first one was when it was taken.</returns>
    private (int[] Levels, int First, VideoRecorder Recorder) Record(string ffmpeg, Size size, VideoEncoder? encoder, List<string> messages, int pictures = 40, string? script = null, long memory = 300_000_000)
    {
        var region = ShowPictures(size);
        string path = Path.Combine(_folder, "recording.mp4");
        using var recorder = new VideoRecorder(region, fps: 30, encoder: RecordingEncoder.GraphicsCard) { EncoderForTests = encoder, CardFfmpegForTests = script is null ? null : Pretend(ffmpeg, script), StartMemory = memory };
        recorder.SoundLost += messages.Add;
        recorder.Start(path);
        Assert.True(SpinWait.SpinUntil(() => recorder.CapturedFrameCount >= pictures || !recorder.IsRecording, 40_000));
        using var preview = recorder.GetFirstFrame()!;
        int first = preview.GetPixel(preview.Width / 2, preview.Height / 2).G;
        recorder.StopAndEncode(path);

        using var process = Process.Start(new ProcessStartInfo(ffmpeg, $"-hide_banner -loglevel error -nostdin -i \"{path}\" -vf extractplanes=y,scale=1:1 -f rawvideo -pix_fmt gray -") { UseShellExecute = false, CreateNoWindow = true, RedirectStandardOutput = true })!;
        using var bytes = new MemoryStream();
        process.StandardOutput.BaseStream.CopyTo(bytes);
        process.WaitForExit();
        return (bytes.ToArray().Select(value => (int)value).ToArray(), first, recorder);
    }
}

/// <summary>Tests that record a made-up screen share it, so they run one after the other.</summary>
[CollectionDefinition(Name)]
public sealed class MadeUpScreen
{
    public const string Name = "Made-up screen";
}
