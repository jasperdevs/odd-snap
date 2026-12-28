using System.Buffers.Binary;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using System.Runtime.InteropServices.WindowsRuntime;
using OddSnap.Capture;
using OddSnap.Models;
using OddSnap.Services;
using Windows.Graphics.Imaging;
using Xunit;

namespace OddSnap.Tests;

/// <summary>Faster ways of recording and reading that must give exactly what the slower ones gave.</summary>
public sealed class RecordingSpeedTests(ITestOutputHelper output)
{
    [Theory]
    [InlineData(1920, 1080, 1280, 720, WebcamSize.Medium, true)]
    [InlineData(1921, 1079, 640, 480, WebcamSize.Large, false)]
    [InlineData(300, 1000, 1280, 720, WebcamSize.Large, true)]
    [InlineData(200, 100, 4, 2, WebcamSize.Small, true)]
    [InlineData(20, 12, 640, 480, WebcamSize.Large, true)]
    [InlineData(3, 2, 640, 480, WebcamSize.Large, false)]
    public void TheCameraIsDrawnAsBefore(int frameWidth, int frameHeight, int cameraWidth, int cameraHeight, WebcamSize size, bool mirror)
    {
        var random = new Random(5);
        var camera = new byte[cameraWidth * cameraHeight * 4];
        random.NextBytes(camera);
        foreach (var position in Enum.GetValues<WebcamPosition>())
        {
            var expected = new byte[frameWidth * frameHeight * 4];
            random.NextBytes(expected);
            var actual = expected.ToArray();
            var options = new WebcamOptions(null, position, size, mirror);
            DrawEveryPixel(expected, frameWidth, frameHeight, camera, cameraWidth, cameraHeight, options);
            WebcamCompositor.Draw(actual, frameWidth, frameHeight, camera, cameraWidth, cameraHeight, options);
            Assert.True(expected.AsSpan().SequenceEqual(actual));
        }
    }

    [Theory]
    [InlineData(1, 0)]
    [InlineData(3, 10)]
    [InlineData(4097, 50_000)]
    [InlineData(1 << 20, 60_000)]
    public void SoundInPiecesOfAnySizeKeepsEverySample(int piece, int expected)
    {
        var bytes = new byte[100_001]; // the last half of a sample is dropped
        new Random(7).NextBytes(bytes);
        var samples = CaptionService.ReadSamples(new Pieces(bytes, piece), expected).ToArray();

        Assert.Equal(50_000, samples.Length);
        for (int i = 0; i < samples.Length; i++)
            Assert.Equal(BinaryPrimitives.ReadInt16LittleEndian(bytes.AsSpan(i * 2)) / 32768f, samples[i]);
    }

    [Theory]
    [InlineData(PixelFormat.Format32bppArgb, false)]
    [InlineData(PixelFormat.Format24bppRgb, false)]
    [InlineData(PixelFormat.Format32bppArgb, true)]
    public async Task TextIsReadFromTheSamePixelsAsBefore(PixelFormat format, bool seeThrough)
    {
        using var picture = new Bitmap(701, 303, format);
        using (var graphics = Graphics.FromImage(picture))
        {
            graphics.Clear(seeThrough ? Color.Transparent : Color.White);
            using var brush = new System.Drawing.Drawing2D.LinearGradientBrush(new Rectangle(0, 0, 701, 303), Color.FromArgb(seeThrough ? 90 : 255, 200, 30, 90), Color.Teal, 30f);
            graphics.FillRectangle(brush, 50, 40, 600, 200);
            using var font = new Font("Segoe UI", 20);
            graphics.DrawString("The quick brown fox 0123", font, Brushes.Black, 60, 60);
        }

        using var png = new MemoryStream();
        CaptureOutputService.WritePng(picture, png);
        png.Position = 0;
        using var stream = png.AsRandomAccessStream();
        var decoder = await BitmapDecoder.CreateAsync(stream);
        using var before = await decoder.GetSoftwareBitmapAsync(BitmapPixelFormat.Bgra8, BitmapAlphaMode.Premultiplied);
        byte[] staging = [];
        using var after = OcrService.ToSoftwareBitmap(picture, ref staging);

        Assert.Equal((before.PixelWidth, before.PixelHeight, before.BitmapPixelFormat, before.BitmapAlphaMode), (after.PixelWidth, after.PixelHeight, after.BitmapPixelFormat, after.BitmapAlphaMode));
        byte[] first = Pixels(before), second = Pixels(after);
        int most = first.Zip(second, (a, b) => Math.Abs(a - b)).Max();
        output.WriteLine($"largest difference {most}");
        Assert.True(most <= (seeThrough ? 1 : 0)); // half see-through colors may be rounded the other way
    }

    [Theory]
    [InlineData(1920, 1080, 12)]
    [InlineData(3840, 2160, 3)]
    [InlineData(7680, 4320, 3)]
    [InlineData(200, 100, 12)]
    public void WaitingGifFramesDoNotFillTheMemory(int width, int height, int frames)
        => Assert.Equal(frames, GifRecorder.GetQueueCapacity(new Size(width, height)));

    [Fact]
    public void OnlyChangedPicturesAreSentAndNowAndThenTheSameOne()
    {
        byte[] same = [1, 2, 3, 4], other = [1, 2, 3, 5];
        Assert.False(VideoRecorder.NeedsSending(same, 11, same, 10, 60));
        Assert.True(VideoRecorder.NeedsSending(other, 11, same, 10, 60));
        Assert.True(VideoRecorder.NeedsSending(same, 25, same, 10, 60));
        Assert.True(VideoRecorder.NeedsSending(same, 2, same, 1, 1));
    }

    [Fact]
    public void ARecordingThatStaysAsItIsIsNotEncodedAgain()
    {
        if (VideoRecorder.FindFfmpeg() is not { } ffmpeg)
            return; // nothing to encode with on this PC

        string folder = Directory.CreateTempSubdirectory("oddsnap_test_").FullName;
        try
        {
            string path = Path.Combine(folder, "made.mp4"), copy = Path.Combine(folder, "copy.mp4");
            using (var process = Process.Start(new ProcessStartInfo(ffmpeg, $"-hide_banner -loglevel error -nostdin -f lavfi -i testsrc2=size=1280x720:rate=30:duration=4 -f lavfi -i sine=duration=4 -c:v libx264 -pix_fmt yuv420p -c:a aac \"{path}\"") { UseShellExecute = false, CreateNoWindow = true })!)
                process.WaitForExit();
            var info = RecordingExporter.Read(path)!;
            Assert.Equal(new RecordingInfo(info.Duration, new Size(1280, 720), 30, true), info);
            Assert.InRange(info.Duration.TotalSeconds, 3.9, 4.1);
            Assert.Null(RecordingExporter.Read(Path.Combine(folder, "missing.mp4")));

            byte[] original = File.ReadAllBytes(path);
            var whole = RecordingTimeline.Whole(info.Duration);
            foreach (long? limit in new long?[] { null, original.Length })
            {
                RecordingExporter.Export(path, copy, new RecordingExporter.Plan(whole, [], limit), cancellation: TestContext.Current.CancellationToken);
                Assert.Equal(original, File.ReadAllBytes(copy));
                RecordingExporter.Export(path, path, new RecordingExporter.Plan(whole, [], limit), cancellation: TestContext.Current.CancellationToken);
                Assert.Equal(original, File.ReadAllBytes(path));
            }

            RecordingExporter.Export(path, copy, new RecordingExporter.Plan(whole, [], original.Length / 4), cancellation: TestContext.Current.CancellationToken);
            Assert.InRange(new FileInfo(copy).Length, 1, original.Length / 4);
            Assert.InRange(RecordingExporter.Read(copy)!.Duration.TotalSeconds, 3.9, 4.1);
            RecordingExporter.Export(path, copy, new RecordingExporter.Plan(whole.WithEnd(TimeSpan.FromSeconds(2)), []), cancellation: TestContext.Current.CancellationToken);
            Assert.InRange(RecordingExporter.Read(copy)!.Duration.TotalSeconds, 1.9, 2.1);
        }
        finally
        {
            Directory.Delete(folder, recursive: true);
        }
    }

    [Theory]
    [InlineData(600.5, "-y -ss 599 -i ", "trim=start=1.5:end=5.5")]
    [InlineData(2, "-y -ss 1 -i ", "trim=start=1:end=5")]
    [InlineData(1.9, "-y -i ", "trim=start=1.9:end=5.9")]
    [InlineData(0, "-y -i ", "trim=start=0:end=4")]
    public void WhatComesBeforeTheFirstPartIsSkipped(double from, string input, string range)
    {
        var timeline = RecordingTimeline.Whole(TimeSpan.FromSeconds(3600)).WithStart(TimeSpan.FromSeconds(from)).WithEnd(TimeSpan.FromSeconds(from + 4));
        foreach (string extension in new[] { "mp4", "gif" })
        {
            string arguments = RecordingExporter.BuildArguments("made." + extension, "out." + extension, new RecordingInfo(timeline.Duration, new Size(1280, 720), 30, true), timeline, false, new RecordingExporter.Squeeze(), 0);
            Assert.StartsWith(input, arguments);
            Assert.Contains("[0:v]" + range, arguments);
            Assert.Equal(extension == "mp4", arguments.Contains("[0:a:0]a" + range));
        }
    }

    /// <summary>Every picture has its own brightness, far from that of its neighbors, and the sound starts at 14 seconds, so both tell where they came from.</summary>
    [Theory]
    [InlineData("mp4", "")]
    [InlineData("mp4", "-output_ts_offset 5.37")]
    [InlineData("mkv", "")]
    public void ALatePartHasTheRightPicturesAndSound(string extension, string more)
    {
        if (VideoRecorder.FindFfmpeg() is not { } ffmpeg)
            return; // nothing to encode with on this PC

        string folder = Directory.CreateTempSubdirectory("oddsnap_test_").FullName;
        try
        {
            string path = Path.Combine(folder, "made." + extension), copy = Path.Combine(folder, "copy." + extension);
            // One complete frame at the start, so skipping lands far before the part.
            Run(ffmpeg, $"-f lavfi -i \"color=black:size=64x64:rate=10:duration=20,format=yuv420p,geq=lum='20+mod(N*37,200)':cb=128:cr=128\" -f lavfi -i \"sine=frequency=440:sample_rate=48000:duration=20,volume=0:enable='lt(t,14)'\" -c:v libx264 -qp 0 -g 1000 -bf 2 -c:a aac {more} \"{path}\"");
            var timeline = RecordingTimeline.Whole(TimeSpan.FromSeconds(20)).SplitAt(TimeSpan.FromSeconds(14.5)).SplitAt(TimeSpan.FromSeconds(16)).WithPart(1, removed: true)
                .WithStart(TimeSpan.FromSeconds(12.3)).WithEnd(TimeSpan.FromSeconds(18));
            RecordingExporter.Export(path, copy, new RecordingExporter.Plan(timeline, []), cancellation: TestContext.Current.CancellationToken);

            byte[] pictures = Run(ffmpeg, $"-i \"{copy}\" -vf extractplanes=y,crop=2:2:32:32 -f rawvideo -");
            int[] wanted = [.. Enumerable.Range(123, 22), .. Enumerable.Range(160, 20)];
            Assert.Equal(wanted.Length * 4, pictures.Length);
            for (int i = 0; i < wanted.Length; i++)
                Assert.InRange(pictures[i * 4] - (20 + wanted[i] * 37 % 200), -8, 8);

            byte[] sound = Run(ffmpeg, $"-i \"{copy}\" -ac 1 -ar 48000 -f s16le -");
            int first = Enumerable.Range(0, sound.Length / 2).First(i => Math.Abs((int)BinaryPrimitives.ReadInt16LittleEndian(sound.AsSpan(i * 2))) > 500);
            Assert.InRange(first / 48000d, 14 - 12.3 - 0.05, 14 - 12.3 + 0.05);
        }
        finally
        {
            Directory.Delete(folder, recursive: true);
        }
    }

    private static byte[] Run(string ffmpeg, string arguments)
    {
        using var process = Process.Start(new ProcessStartInfo(ffmpeg, "-hide_banner -loglevel error -nostdin " + arguments) { UseShellExecute = false, CreateNoWindow = true, RedirectStandardOutput = true })!;
        using var result = new MemoryStream();
        process.StandardOutput.BaseStream.CopyTo(result);
        process.WaitForExit();
        Assert.Equal(0, process.ExitCode);
        return result.ToArray();
    }

    /// <summary>Encodes the same recording with every picture and with only the ones that are needed.</summary>
    [Theory]
    [InlineData("mp4", 60)]
    [InlineData("mp4", 24)]
    [InlineData("mkv", 30)]
    [InlineData("webm", 30)]
    public void LeavingOutUnchangedPicturesGivesTheSameVideo(string extension, int fps)
    {
        if (VideoRecorder.FindFfmpeg() is not { } ffmpeg)
            return; // nothing to encode with on this PC

        const int width = 640, height = 360;
        string folder = Directory.CreateTempSubdirectory("oddsnap_test_").FullName;
        try
        {
            var format = extension switch { "webm" => VideoRecorder.Format.WebM, "mkv" => VideoRecorder.Format.MKV, _ => VideoRecorder.Format.MP4 };
            string codec = VideoRecorder.BuildVideoCodecArguments(format, fps, width, height, width, height, false);
            string all = Path.Combine(folder, "all." + extension), needed = Path.Combine(folder, "needed." + extension);
            int sentAll = Encode(ffmpeg, codec, all, width, height, fps, leaveOut: false);
            int sentNeeded = Encode(ffmpeg, codec, needed, width, height, fps, leaveOut: true);
            output.WriteLine($"sent {sentAll} and {sentNeeded}");
            Assert.True(sentNeeded < sentAll / 2);

            string about = VideoRecorder.DescribeMedia(ffmpeg, all)!;
            Assert.Contains("(tv, bt709", about);
            Assert.DoesNotContain("bt709/", about); // the rest of what players need to know about the colors is missing

            string[] before = Frames(ffmpeg, all), after = Frames(ffmpeg, needed);
            Assert.Equal(5 * fps, before.Length);
            Assert.Equal(before, after); // when each picture is shown, how long, and every pixel of it
            Assert.True(VideoRecorder.TryGetMediaDurationSeconds(ffmpeg, all, out double long1));
            Assert.True(VideoRecorder.TryGetMediaDurationSeconds(ffmpeg, needed, out double long2));
            Assert.Equal(long1, long2);
            Assert.InRange(long2, 4.9, 5.1);
        }
        finally
        {
            Directory.Delete(folder, recursive: true);
        }
    }

    /// <summary>Five seconds: still, moving, one small change, frames that were missed, and still until the end.</summary>
    private static int Encode(string ffmpeg, string codec, string path, int width, int height, int fps, bool leaveOut)
    {
        using var process = Process.Start(new ProcessStartInfo(ffmpeg, $"-hide_banner -loglevel error -y -f matroska -i pipe:0 {codec} \"{path}\"")
        {
            UseShellExecute = false,
            CreateNoWindow = true,
            RedirectStandardInput = true,
        })!;
        int sent = 0;
        using (var input = process.StandardInput.BaseStream)
        {
            var writer = new TimedFrameWriter(input, width, height, fps);
            byte[]? last = null;
            long lastFrame = -1, end = 5 * fps - 1;
            for (long frame = 0; frame < end; frame++)
            {
                if (frame > 3 * fps && frame < 3 * fps + 5)
                    continue;
                var pixels = Picture(width, height, frame < fps ? 0 : frame < 2 * fps ? (int)(frame - fps) : fps, dot: frame > 2.5 * fps);
                if (leaveOut && last is not null && !VideoRecorder.NeedsSending(pixels, frame, last, lastFrame, fps))
                    continue;
                writer.Write(pixels, TimeSpan.FromSeconds(frame / (double)fps));
                (last, lastFrame) = (pixels, frame);
                sent++;
            }

            writer.Write(last, TimeSpan.FromSeconds(end / (double)fps));
        }

        process.WaitForExit();
        Assert.Equal(0, process.ExitCode);
        return sent;
    }

    private static byte[] Picture(int width, int height, int step, bool dot)
    {
        var pixels = new byte[width * height * 4];
        for (int y = 0; y < height; y++)
            for (int x = 0; x < width; x++)
            {
                int at = (y * width + x) * 4;
                bool box = x >= 40 + step * 4 && x < 140 + step * 4 && y is >= 100 and < 200;
                pixels[at] = (byte)(box ? 40 : x / 3);
                pixels[at + 1] = (byte)(box ? 90 : y / 2);
                pixels[at + 2] = (byte)(box ? 230 : 120);
                pixels[at + 3] = 255;
            }
        if (dot)
            pixels.AsSpan((300 * width + 500) * 4, 40).Fill(255);
        return pixels;
    }

    private static string[] Frames(string ffmpeg, string path)
    {
        using var process = Process.Start(new ProcessStartInfo(ffmpeg, $"-hide_banner -loglevel error -nostdin -i \"{path}\" -map 0:v -f framemd5 -")
        {
            UseShellExecute = false,
            CreateNoWindow = true,
            RedirectStandardOutput = true,
        })!;
        string text = process.StandardOutput.ReadToEnd();
        process.WaitForExit();
        return text.Split('\n').Where(line => line.Length > 0 && line[0] != '#').ToArray();
    }

    private static byte[] Pixels(SoftwareBitmap bitmap)
    {
        var pixels = new byte[bitmap.PixelWidth * bitmap.PixelHeight * 4];
        bitmap.CopyToBuffer(pixels.AsBuffer());
        return pixels;
    }

    /// <summary>What <see cref="WebcamCompositor.Draw"/> did before it only looked closely at the corners.</summary>
    private static void DrawEveryPixel(byte[] frame, int frameWidth, int frameHeight, byte[] camera, int cameraWidth, int cameraHeight, WebcamOptions options)
    {
        var box = WebcamCompositor.GetBox(frameWidth, frameHeight, cameraWidth, cameraHeight, options);
        float radius = Math.Min(box.Width, box.Height) * 0.08f;
        double scaleX = cameraWidth / (double)box.Width, scaleY = cameraHeight / (double)box.Height;
        for (int y = 0; y < box.Height && box.Y + y < frameHeight; y++)
        {
            int row = Math.Min(cameraHeight - 1, (int)((y + 0.5) * scaleY)) * cameraWidth * 4;
            for (int x = 0; x < box.Width && box.X + x < frameWidth; x++)
            {
                float coverage = WebcamCompositor.CornerCoverage(x + 0.5f, y + 0.5f, box.Width, box.Height, radius);
                if (coverage <= 0f)
                    continue;
                int column = Math.Min(cameraWidth - 1, (int)((x + 0.5) * scaleX));
                int from = row + (options.Mirror ? cameraWidth - 1 - column : column) * 4, to = ((box.Y + y) * frameWidth + box.X + x) * 4;
                for (int color = 0; color < 3; color++)
                    frame[to + color] = coverage >= 1f ? camera[from + color] : (byte)Math.Round(frame[to + color] + (camera[from + color] - frame[to + color]) * coverage);
                frame[to + 3] = 255;
            }
        }
    }

    /// <summary>Hands out at most a few bytes at a time, like a pipe.</summary>
    private sealed class Pieces(byte[] bytes, int most) : MemoryStream(bytes)
    {
        public override int Read(byte[] buffer, int offset, int count) => base.Read(buffer, offset, Math.Min(count, most));
    }
}
