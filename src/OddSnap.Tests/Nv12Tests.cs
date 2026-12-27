using System.Diagnostics;
using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using System.Runtime.InteropServices;
using OddSnap.Capture;
using OddSnap.Native;
using Vortice.Direct3D;
using Vortice.Direct3D11;
using Vortice.DXGI;
using Xunit;
using static OddSnap.Capture.ScreenCapture.RecordingFrameCapturer;

namespace OddSnap.Tests;

/// <summary>Recording with the pictures converted on the graphics card. Runs on Windows' software one, with made-up pictures.</summary>
[Collection(MadeUpScreen.Name)]
public sealed class Nv12Tests(ITestOutputHelper output) : IDisposable
{
    // Nothing of the real screen is there, so reading it the normal way gives black.
    private static readonly Point Nowhere = new(-31000, -31000);

    public void Dispose() => ScreenRegionStream.Synthetic = null;

    [Theory]
    [InlineData(2, 2)]
    [InlineData(18, 6)]
    [InlineData(642, 358)]
    public void EveryWayOfConvertingGivesTheSameColors(int width, int height)
    {
        var size = new Size(width, height);
        byte[] picture = Noise(size, 3), exact = ConvertExactly(picture, size), onCpu = Convert(picture, size);
        using var card = new Card(size);
        card.Converter.Add(card.Upload(picture), []);
        var onCard = new byte[exact.Length];
        Assert.True(card.Converter.TryRead(onCard, wait: true));

        AssertAlmostEqual(exact, onCpu);
        AssertAlmostEqual(exact, onCard);
    }

    [Fact]
    public void AnHdrPictureIsConvertedWithoutLeavingTheGraphicsCard()
    {
        var size = new Size(64, 32);
        using var card = new Card(size);
        using var toneMapper = new HdrToneMapper(card.Device, card.Context);
        var random = new Random(4);
        var bytes = MemoryMarshal.AsBytes(Enumerable.Range(0, size.Width * size.Height * 4).Select(_ => (Half)(random.NextDouble() * 4)).ToArray().AsSpan()).ToArray();
        using var hdr = Upload(card.Device, bytes, size, Format.R16G16B16A16_Float, 8);
        var screen = new Rectangle(Point.Empty, size);

        card.Converter.Add(toneMapper.Render(hdr, ModeRotation.Identity, screen, screen, 2.5f), []);
        var bgra = new byte[size.Width * size.Height * 4];
        Pin(bgra, pixels => { toneMapper.Read(pixels, size.Width * 4); return 0; });
        var actual = new byte[Nv12Pixels.GetLength(size)];
        Assert.True(card.Converter.TryRead(actual, wait: true));
        AssertAlmostEqual(ConvertExactly(bgra, size), actual);
    }

    [Fact]
    public void WhiteBlackAndRedAreWhatPlayersExpect()
    {
        var size = new Size(16, 2);
        foreach (var (color, y, u, v) in new[] { (Color.White, 235, 128, 128), (Color.Black, 16, 128, 128), (Color.Red, 63, 102, 240), (Color.Blue, 32, 240, 118) })
        {
            var picture = new byte[size.Width * size.Height * 4];
            MemoryMarshal.Cast<byte, int>(picture.AsSpan()).Fill(color.ToArgb());
            byte[] nv12 = Convert(picture, size);
            Assert.All(nv12[..32], value => Assert.Equal(y, value));
            Assert.All(nv12[32..].Chunk(2), pair => Assert.Equal((u, v), (pair[0], pair[1])));
        }
    }

    [Fact]
    public void PicturesComeOutInOrderWithTheirOwnContent()
    {
        var size = new Size(64, 32);
        using var card = new Card(size);
        var read = new byte[Nv12Pixels.GetLength(size)];
        Assert.False(card.Converter.TryRead(read, wait: true));
        for (int round = 0; round < 3; round++)
        {
            var pictures = Enumerable.Range(0, Nv12Converter.Slots).Select(i => Noise(size, round * 10 + i)).ToArray();
            foreach (byte[] picture in pictures)
                card.Converter.Add(card.Upload(picture), []);
            Assert.Throws<InvalidOperationException>(() => card.Converter.Add(card.Upload(pictures[0]), []));
            foreach (byte[] picture in pictures)
            {
                Assert.True(card.Converter.TryRead(read, wait: true));
                AssertAlmostEqual(ConvertExactly(picture, size), read);
            }
        }
    }

    [Theory]
    [InlineData(300, 200)]
    [InlineData(1, 1)] // at the edge
    [InlineData(639, 359)]
    [InlineData(320, 330)] // on top of the keys
    public void PointerClicksAndKeysLookAsIfDrawnBeforeConverting(int x, int y)
    {
        var size = new Size(640, 360);
        byte[] picture = Noise(size, 8);
        var marks = new Marks(new ScreenPointer.State(LoadCursor(IntPtr.Zero, 32512), new Point(x, y), 1),
            new RecordingInputOverlay.Moment(size, [new(new Point(x, y), true, true, 0.4f), new(new Point(500, 90), false, false, 0.7f)], "Ctrl + Shift + S", 0.8f));

        using var card = new Card(size);
        var areas = marks.GetAreas(size).Select(area => Marks.Grow(area, size)).ToArray();
        card.Converter.Add(card.Upload(picture), areas);
        var actual = new byte[Nv12Pixels.GetLength(size)];
        byte[] scratch = [];
        Assert.True(card.Converter.TryRead(actual, wait: true, (area, pixels, stride) => marks.Redraw(area, pixels, stride, actual, size, ref scratch)));

        byte[] plain = ConvertExactly(picture, size);
        Pin(picture, pixels =>
        {
            using var whole = new Bitmap(size.Width, size.Height, size.Width * 4, PixelFormat.Format32bppArgb, pixels);
            marks.Draw(whole, Point.Empty);
            return 0;
        });

        byte[] expected = ConvertExactly(picture, size);
        Assert.True(expected.Zip(plain).Count(pair => Math.Abs(pair.First - pair.Second) > 10) > 1000);
        AssertAlmostEqual(expected, actual);
    }

    [Fact]
    public void APictureThatStaysTheSameIsNotTakenAgain()
    {
        var region = new Rectangle(Nowhere, new Size(64, 48));
        using var pictures = new Pictures(region.Size);
        ScreenRegionStream.Synthetic = new(region, (device, _) => pictures.Next(device, step => step < 3 ? step : null), DriverType.Warp);
        using var capturer = ScreenCapture.CreateRecordingFrameCapturer(region, nv12: true);

        // The first was already read while starting.
        Assert.Equal([true, true, false, false, true, false], new[] { false, false, false, false, true, false }.Select((always, frame) =>
        {
            bool taken = capturer.TakeNv12(frame, always, null);
            byte[] buffer = [];
            Assert.Equal(taken, capturer.TryReadNv12(ref buffer, wait: true, out long read));
            Assert.Equal(taken ? frame : -1, read);
            return taken;
        }));
    }

    [Theory]
    [InlineData(1)] // before the first
    [InlineData(2)] // while handing over the first
    [InlineData(5)] // while reading one
    [InlineData(6)] // with others on their way
    public void AGraphicsCardThatFailsOnlyMakesItSlower(int failingStep)
    {
        var region = new Rectangle(Nowhere, new Size(64, 48));
        using var pictures = new Pictures(region.Size);
        int steps = 0;
        ScreenRegionStream.Synthetic = new(region, (device, _) => pictures.Next(device, step => step), DriverType.Warp,
            () => { if (++steps >= failingStep) throw new InvalidOperationException("The graphics card is gone."); });
        using var capturer = ScreenCapture.CreateRecordingFrameCapturer(region, nv12: true);
        Assert.Equal(failingStep > 1, capturer.HasConverter); // ready before the clock starts

        var read = new List<long>();
        byte[] buffer = [];
        for (int frame = 0; frame < 9; frame++)
        {
            Assert.True(capturer.HasRoomForNv12);
            Assert.True(capturer.TakeNv12(frame, false, null));
            if (frame % 2 == 1)
            {
                while (capturer.TryReadNv12(ref buffer, wait: true, out long number))
                {
                    read.Add(number);
                    AssertAlmostEqual(ConvertExactly(pictures.Draw((int)number + 1), region.Size), buffer);
                }
            }
        }

        Assert.Equal(read.Order(), read);
        Assert.InRange(read.Count, 5, 8); // the ones that were on the card are lost
        Assert.Contains(7, read);
        Assert.Equal(failingStep, steps); // it is not tried again
    }

    /// <summary>Nothing changes on the screen any more, so nothing else would bring the lost picture back.</summary>
    [Theory]
    [InlineData(false)]
    [InlineData(true)] // the recording ends
    public void TheNewestPictureIsTakenAgainWhenTheGraphicsCardLosesIt(bool ends)
    {
        var region = new Rectangle(Nowhere, new Size(64, 48));
        using var pictures = new Pictures(region.Size);
        int steps = 0;
        ScreenRegionStream.Synthetic = new(region, (device, _) => pictures.Next(device, step => Math.Min(step, 2)), DriverType.Warp,
            () => { if (++steps == 4) throw new InvalidOperationException("The graphics card is gone."); });
        using var capturer = ScreenCapture.CreateRecordingFrameCapturer(region, nv12: true);
        byte[] buffer = [];

        Assert.True(capturer.TakeNv12(0, true, null));
        Assert.True(capturer.TakeNv12(1, false, null));
        Assert.False(capturer.TryReadNv12(ref buffer, wait: true, out _)); // both are lost
        if (ends)
            capturer.TakeLostNv12();
        else
            Assert.True(capturer.TakeNv12(2, false, null));
        Assert.True(capturer.TryReadNv12(ref buffer, wait: true, out long frame));
        Assert.Equal(ends ? 1 : 2, frame);
        AssertAlmostEqual(ConvertExactly(pictures.Draw(2), region.Size), buffer);
        Assert.False(capturer.TakeNv12(3, false, null));
        capturer.TakeLostNv12(); // nothing is
        Assert.False(capturer.TryReadNv12(ref buffer, wait: true, out _));
    }

    [Fact]
    public void ARecordingEndsWithTheNewestPictureWhenTheGraphicsCardFailsAtStop()
    {
        if (VideoRecorder.FindFfmpeg() is not { } ffmpeg)
            return; // nothing to encode with on this PC

        var region = new Rectangle(Nowhere, new Size(322, 182));
        string folder = Directory.CreateTempSubdirectory("oddsnap_test_").FullName;
        try
        {
            using var pictures = new Pictures(region.Size, flat: true);
            using var reading = new ManualResetEventSlim();
            int level = 40, stepsSinceLast = -1;
            ScreenRegionStream.Synthetic = new(region, (device, _) =>
            {
                var next = pictures.Next(device, _ => Volatile.Read(ref level));
                if (next is not null && Volatile.Read(ref level) == 200)
                    stepsSinceLast = 0;
                return next;
            }, DriverType.Warp, () =>
            {
                // The last picture was handed over, and is lost while it is read and the recording stops.
                if (stepsSinceLast < 0 || ++stepsSinceLast != 2)
                    return;
                reading.Set();
                Thread.Sleep(500);
                throw new InvalidOperationException("The graphics card is gone.");
            });
            string path = Path.Combine(folder, "recording.mp4");
            using var recorder = new VideoRecorder(region, fps: 30);
            recorder.Start(path);
            Assert.True(SpinWait.SpinUntil(() => recorder.CapturedFrameCount >= 20, 20_000));
            Volatile.Write(ref level, 200);
            Assert.True(reading.Wait(20_000, TestContext.Current.CancellationToken));
            recorder.StopAndEncode(path);

            byte[][] frames = Decode(ffmpeg, path, region.Size);
            Assert.Equal(2, stepsSinceLast);
            Assert.InRange((int)frames[0][90 * 322 + 20], 48, 53);
            Assert.InRange((int)frames[^1][90 * 322 + 20], 186, 190);
        }
        finally
        {
            Directory.Delete(folder, recursive: true);
        }
    }

    /// <summary>The whole way, through the encoder: a pause, a monitor that changes midway, and the last picture.</summary>
    [Theory]
    [InlineData(VideoRecorder.Format.MP4, false)]
    [InlineData(VideoRecorder.Format.MP4, true)]
    [InlineData(VideoRecorder.Format.WebM, false)]
    public void ARecordingShowsWhatWasThere(VideoRecorder.Format format, bool monitorChanges)
    {
        if (VideoRecorder.FindFfmpeg() is not { } ffmpeg)
            return; // nothing to encode with on this PC

        var region = new Rectangle(Nowhere, new Size(322, 182));
        string folder = Directory.CreateTempSubdirectory("oddsnap_test_").FullName;
        try
        {
            var left = region with { Width = region.Width / 2 };
            using var pictures = new Pictures(region.Size, flat: true);
            using var narrow = new Pictures(left.Size, flat: true);
            int level = 40;
            ScreenRegionStream.Synthetic = new(region, (device, _) => pictures.Next(device, _ => Volatile.Read(ref level)), DriverType.Warp);
            string path = Path.Combine(folder, "recording." + format.ToString().ToLowerInvariant());
            using var recorder = new VideoRecorder(region, format, fps: 30);
            recorder.Start(path);
            var watch = Stopwatch.StartNew();
            Record(20);
            Assert.NotNull(recorder.GetFirstFrame());
            recorder.SetPaused(true);
            Volatile.Write(ref level, 120);
            Thread.Sleep(700);
            recorder.SetPaused(false);
            if (monitorChanges)
                ScreenRegionStream.Synthetic = new(left, (device, _) => narrow.Next(device, _ => Volatile.Read(ref level)), DriverType.Warp);
            // The monitors are looked at every second.
            Record(45);
            Volatile.Write(ref level, 200);
            Record(6);
            recorder.StopAndEncode(path);
            var took = watch.Elapsed;

            Assert.Contains("(tv, bt709", VideoRecorder.DescribeMedia(ffmpeg, path)!);
            Assert.DoesNotContain("bt709/", VideoRecorder.DescribeMedia(ffmpeg, path)!);
            byte[][] frames = Decode(ffmpeg, path, region.Size);
            output.WriteLine($"{frames.Length} frames, {recorder.FrameCount} expected, {recorder.DroppedFrameCount} dropped");
            Assert.InRange(frames.Length, recorder.FrameCount - 1, recorder.FrameCount + 1);
            Assert.True(frames.Length / 30d < took.TotalSeconds - 0.6); // without the pause
            int[] levels = frames.Select(frame => (int)frame[90 * 322 + 20]).ToArray();
            output.WriteLine(string.Join(' ', levels));
            Assert.InRange(levels[0], 48, 53); // 16 + 40 * 219 / 255
            Assert.Contains(levels, value => value is >= 117 and <= 121);
            Assert.InRange(levels[^1], 186, 190);
            Assert.Equal(levels.Order(), levels); // nothing from the wrong moment
            foreach (byte[] frame in new[] { frames[0], frames[^1] })
            {
                // Close to every edge, so colors that are swapped or in the wrong place show.
                foreach (int row in new[] { 1, 28 })
                {
                    AssertColor(frame, 1, row, 102, 240);
                    AssertColor(frame, 38, row, 102, 240);
                    AssertColor(frame, 41, row, 240, 118);
                    AssertColor(frame, 78, row, 240, 118);
                }
                AssertColor(frame, 20, 32, 128, 128);
                AssertColor(frame, 60, 32, 128, 128);
            }

            void AssertColor(byte[] frame, int x, int row, int u, int v)
            {
                int colors = 322 * 182, at = row * 161 + x;
                Assert.InRange((int)frame[colors + at], u - 8, u + 8);
                Assert.InRange((int)frame[colors + 161 * 91 + at], v - 8, v + 8);
            }

            void Record(int pictures)
            {
                int until = recorder.CapturedFrameCount + pictures;
                Assert.True(SpinWait.SpinUntil(() => recorder.CapturedFrameCount >= until, 20_000)); // FFmpeg starts slowly on a busy PC
            }
        }
        finally
        {
            Directory.Delete(folder, recursive: true);
        }
    }

    private static byte[][] Decode(string ffmpeg, string path, Size size)
    {
        using var process = Process.Start(new ProcessStartInfo(ffmpeg, $"-hide_banner -loglevel error -nostdin -i \"{path}\" -f rawvideo -pix_fmt yuv420p -") { UseShellExecute = false, CreateNoWindow = true, RedirectStandardOutput = true })!;
        using var bytes = new MemoryStream();
        process.StandardOutput.BaseStream.CopyTo(bytes);
        process.WaitForExit();
        return bytes.ToArray().Chunk(size.Width * size.Height * 3 / 2).ToArray();
    }

    private static void AssertAlmostEqual(byte[] expected, byte[] actual)
    {
        Assert.Equal(expected.Length, actual.Length);
        Assert.True(expected.Zip(actual).All(pair => Math.Abs(pair.First - pair.Second) <= 1));
        Assert.True(expected.Zip(actual).Count(pair => pair.First != pair.Second) <= expected.Length / 50); // only what is halfway
    }

    private static byte[] Noise(Size size, int seed)
    {
        var pixels = new byte[size.Width * size.Height * 4];
        new Random(seed).NextBytes(pixels);
        for (int i = 3; i < pixels.Length; i += 4)
            pixels[i] = 255;
        return pixels;
    }

    private static T Pin<T>(byte[] bytes, Func<IntPtr, T> use)
    {
        var pin = GCHandle.Alloc(bytes, GCHandleType.Pinned);
        try { return use(pin.AddrOfPinnedObject()); }
        finally { pin.Free(); }
    }

    private static byte[] Convert(byte[] bgra, Size size)
    {
        var nv12 = new byte[Nv12Pixels.GetLength(size)];
        var whole = new Rectangle(Point.Empty, size);
        return Pin(bgra, pixels =>
        {
            Nv12Pixels.Convert(pixels, size.Width * 4, whole, whole, nv12, size);
            return nv12;
        });
    }

    /// <summary>By the book, one pixel at a time.</summary>
    private static byte[] ConvertExactly(byte[] bgra, Size size)
    {
        var (width, height) = (size.Width, size.Height);
        var nv12 = new byte[width * height * 3 / 2];
        for (int y = 0; y < height; y++)
            for (int x = 0; x < width; x++)
                nv12[y * width + x] = Round(16 + 219 * Light(Pixel(x, y)));
        for (int y = 0; y < height; y += 2)
            for (int x = 0; x < width; x += 2)
            {
                var sum = new double[3];
                foreach (var (dx, weight) in new[] { (-1, 1), (0, 2), (1, 1) })
                    for (int dy = 0; dy < 2; dy++)
                        for (int c = 0; c < 3; c++)
                            sum[c] += Pixel(Math.Max(0, x + dx), y + dy)[c] * weight / 8;
                nv12[width * height + y / 2 * width + x] = Round(128 + 224 * (sum[0] - Light(sum)) / 1.8556);
                nv12[width * height + y / 2 * width + x + 1] = Round(128 + 224 * (sum[2] - Light(sum)) / 1.5748);
            }
        return nv12;

        double[] Pixel(int x, int y) => [bgra[(y * width + x) * 4] / 255d, bgra[(y * width + x) * 4 + 1] / 255d, bgra[(y * width + x) * 4 + 2] / 255d];
        static double Light(double[] pixel) => pixel[2] * 0.2126 + pixel[1] * 0.7152 + pixel[0] * 0.0722;
        static byte Round(double value) => (byte)Math.Floor(value + 0.5);
    }

    [DllImport("user32.dll", EntryPoint = "LoadCursorW")]
    private static extern IntPtr LoadCursor(IntPtr instance, nint id);

    private static ID3D11Texture2D Upload(ID3D11Device device, byte[] picture, Size size, Format format = Format.B8G8R8A8_UNorm, int pixelBytes = 4)
        => Pin(picture, pixels => device.CreateTexture2D(new Texture2DDescription(format, (uint)size.Width, (uint)size.Height, 1, 1, BindFlags.ShaderResource),
            [new SubresourceData(pixels, (uint)(size.Width * pixelBytes))]));

    private sealed class Card : IDisposable
    {
        private readonly Size _size;
        private readonly List<ID3D11Texture2D> _textures = [];

        public Card(Size size)
        {
            _size = size;
            (Device, Context) = DxgiScreenCapture.CreateDevice(DriverType.Warp);
            Converter = new Nv12Converter(Device, Context, size);
        }

        public ID3D11Device Device { get; }
        public ID3D11DeviceContext Context { get; }
        public Nv12Converter Converter { get; }

        public ID3D11Texture2D Upload(byte[] picture)
        {
            _textures.Add(Nv12Tests.Upload(Device, picture, _size));
            return _textures[^1];
        }

        public void Dispose()
        {
            _textures.ForEach(texture => texture.Dispose());
            Converter.Dispose();
            Context.Dispose();
            Device.Dispose();
        }
    }

    /// <summary>What a made-up monitor shows.</summary>
    private sealed class Pictures(Size size, bool flat = false) : IDisposable
    {
        private readonly List<ID3D11Texture2D> _textures = [];
        private int _step;
        private int? _shown;

        public byte[] Draw(int seed)
        {
            if (!flat)
                return Noise(size, seed);
            // One gray, with a red and a blue area at the top left.
            var pixels = new byte[size.Width * size.Height * 4];
            var colors = MemoryMarshal.Cast<byte, int>(pixels.AsSpan());
            colors.Fill(Color.FromArgb(seed, seed, seed).ToArgb());
            for (int y = 0; y < Math.Min(60, size.Height); y++)
            {
                colors.Slice(y * size.Width, 80).Fill(Color.Red.ToArgb());
                colors.Slice(y * size.Width + 80, 80).Fill(Color.Blue.ToArgb());
            }
            return pixels;
        }

        /// <param name="getSeed">Gets how many times this was asked, and gives what to show.</param>
        public ID3D11Texture2D? Next(ID3D11Device device, Func<int, int?> getSeed)
        {
            if (getSeed(_step++) is not { } seed || seed == _shown)
                return null;
            _shown = seed;
            _textures.Add(Upload(device, Draw(seed), size));
            return _textures[^1];
        }

        public void Dispose() => _textures.ForEach(texture => texture.Dispose());
    }
}
