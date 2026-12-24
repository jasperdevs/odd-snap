using System.Diagnostics;
using System.Drawing.Imaging;
using System.IO;
using System.Runtime.InteropServices;
using System.Text.RegularExpressions;
using System.Windows.Forms;
using OddSnap.Models;
using OddSnap.Services;
using OddSnap.Toolkit;

namespace OddSnap.Capture;

public sealed partial class VideoRecorder
{
    private static string? _incompleteFfmpeg;

    /// <summary>The one OddSnap downloaded, or the one of the system if that can make every format. Fedora's can't make MP4.</summary>
    private static string? ResolveFfmpegPath()
    {
        string name = OperatingSystem.IsWindows() ? "ffmpeg.exe" : "ffmpeg";
        string own = Path.Combine(AppStoragePaths.DataDirectory, name);
        if (File.Exists(own))
            return own;
        if (Programs.Find(name) is not { } path || path == _incompleteFfmpeg)
            return null;
        if (RunProcessWithLimitedOutput(path, "-hide_banner -encoders", timeoutMs: 5_000, captureStdOut: true) is var result
            && result.StdOut.Contains("libx264", StringComparison.Ordinal))
            return path;
        AppDiagnostics.LogWarning("recording.ffmpeg", $"{path} has no libx264, so it is not used.");
        _incompleteFfmpeg = path;
        return null;
    }
}

public sealed partial class RecordingInputOverlay
{
    private IDisposable? _watching;

    private partial void StartWatching()
    {
        _watching = Desktop.Current.WatchInput(
            (at, button, down) =>
            {
                if (!_clicks)
                    return;
                if (!down)
                    ReleaseClicks();
                // The recording's own Stop and Pause buttons are not part of what is being shown.
                else if (!Form.OpenForms.Any(form => form.Visible && form is not (RecordingForm or RecordingBorderForm) && form.Bounds.Contains(at)))
                    AddClick(at, button == MouseButtons.Left);
            },
            (modifiers, key, text) =>
            {
                if (_keys is not null)
                    AddKey(modifiers, key, _keys == RecordingKeys.All ? text : null);
            });
        if (_watching is null)
            AppDiagnostics.LogWarning("recording.input-overlay", "The system does not let OddSnap watch clicks and keys.");
    }

    private partial void StopWatching()
    {
        _watching?.Dispose();
        _watching = null;
    }
}

/// <summary>Reads a camera through FFmpeg, which every recording needs anyway, and keeps the latest picture.</summary>
internal sealed partial class WebcamSource : IAsyncDisposable
{
    private readonly object _gate = new();
    private Process? _process;
    private byte[]? _latest;
    private int _width, _height;
    private bool _disposed;

    public static async Task<IReadOnlyList<(string Id, string Name)>> GetCamerasAsync()
    {
        if (!OperatingSystem.IsMacOS())
            return !Directory.Exists("/sys/class/video4linux") ? [] : Directory.GetDirectories("/sys/class/video4linux").Order(StringComparer.Ordinal)
                // One camera can have several of these. Only the first gives pictures.
                .Where(folder => !File.Exists(Path.Combine(folder, "index")) || File.ReadAllText(Path.Combine(folder, "index")).Trim() == "0")
                .Select(folder => ("/dev/" + Path.GetFileName(folder), File.ReadAllText(Path.Combine(folder, "name")).Trim())).ToList();

        if (VideoRecorder.FindFfmpeg() is not { } ffmpeg)
            return [];
        var result = await ProcessRunner.RunAsync(ffmpeg, ["-hide_banner", "-f", "avfoundation", "-list_devices", "true", "-i", ""], CancellationToken.None);
        return result.StdErr.Split('\n').TakeWhile(line => !line.Contains("audio devices")).Select(line => MacCamera().Match(line))
            .Where(match => match.Success && !match.Groups["name"].Value.StartsWith("Capture screen", StringComparison.Ordinal))
            .Select(match => (match.Groups["name"].Value, match.Groups["name"].Value)).ToList();
    }

    public static async Task<WebcamSource> StartAsync(string? deviceId)
    {
        var cameras = await GetCamerasAsync();
        string device = cameras.Any(camera => camera.Id == deviceId) ? deviceId! : cameras.Select(camera => camera.Id).FirstOrDefault() ?? throw new InvalidOperationException("No camera was found.");
        var source = new WebcamSource();
        try
        {
            source.Start(device);
            return source;
        }
        catch
        {
            await source.DisposeAsync();
            throw;
        }
    }

    private void Start(string device)
    {
        // Always the same size, so that the size of a picture does not have to be asked for first.
        (_width, _height) = (1280, 720);
        string input = OperatingSystem.IsMacOS() ? $"-f avfoundation -framerate 30 -i \"{device}\"" : $"-f v4l2 -i \"{device}\"";
        _process = Process.Start(new ProcessStartInfo(VideoRecorder.FindFfmpeg()!,
            $"-hide_banner -loglevel error -nostdin -fflags nobuffer {input} -vf \"scale={_width}:{_height}:force_original_aspect_ratio=increase,crop={_width}:{_height}\" -r 30 -f rawvideo -pix_fmt bgra pipe:1")
        {
            UseShellExecute = false,
            RedirectStandardOutput = true
        }) ?? throw new InvalidOperationException("The camera could not start.");
        new Thread(Read) { IsBackground = true, Name = "Camera" }.Start();
    }

    private void Read()
    {
        var output = _process!.StandardOutput.BaseStream;
        var frame = new byte[_width * _height * 4];
        try
        {
            while (!_disposed)
            {
                output.ReadExactly(frame);
                lock (_gate)
                    (_latest, frame) = (frame, _latest ?? new byte[frame.Length]);
            }
        }
        catch (Exception ex) when (ex is EndOfStreamException or IOException or ObjectDisposedException or InvalidOperationException)
        {
            if (!_disposed)
                AppDiagnostics.LogWarning("recording.webcam", "The camera stopped.", ex);
        }
    }

    public void DrawInto(byte[] frame, int frameWidth, int frameHeight, WebcamOptions options)
    {
        lock (_gate)
            if (_latest is not null)
                WebcamCompositor.Draw(frame, frameWidth, frameHeight, _latest, _width, _height, options);
    }

    public ValueTask DisposeAsync()
    {
        _disposed = true;
        try
        {
            _process?.Kill();
        }
        catch (InvalidOperationException)
        {
            // It just ended.
        }

        _process?.Dispose();
        return ValueTask.CompletedTask;
    }

    [GeneratedRegex(@"\]\s\[\d+\]\s(?<name>.+?)\s*$")]
    private static partial Regex MacCamera();
}

public sealed partial class GifRecorder
{
    /// <summary>For when there is no FFmpeg.</summary>
    private static void EncodeAnimatedGif(string outputPath, string[] frameFiles, double fps)
    {
        using var output = File.Create(outputPath);
        GifWriter? gif = null;
        for (int i = 0; i < frameFiles.Length; i++)
        {
            using var picture = new Bitmap(frameFiles[i]);
            gif ??= new GifWriter(output, picture.Width, picture.Height);
            gif.Add(picture, GetFrameDelayMs(i, fps));
        }

        gif?.Finish();
    }
}

/// <summary>Writes an animated GIF. Every picture gets the 256 colors that suit it best.</summary>
internal sealed class GifWriter
{
    private readonly BinaryWriter _output;
    private readonly int _width, _height;

    public GifWriter(Stream output, int width, int height)
    {
        _output = new BinaryWriter(output);
        (_width, _height) = (width, height);
        _output.Write("GIF89a"u8);
        _output.Write((ushort)width);
        _output.Write((ushort)height);
        _output.Write([0x70, 0, 0]); // every picture has its own colors
        _output.Write([0x21, 0xFF, 11, .. "NETSCAPE2.0"u8, 3, 1, 0, 0, 0]); // repeats forever
    }

    public void Add(Bitmap picture, int milliseconds)
    {
        var pixels = new int[_width * _height];
        var data = picture.LockBits(new Rectangle(0, 0, _width, _height), ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
        for (int y = 0; y < _height; y++)
            Marshal.Copy(data.Scan0 + y * data.Stride, pixels, y * _width, _width);
        picture.UnlockBits(data);

        var (palette, map) = ChooseColors(pixels);
        _output.Write([0x21, 0xF9, 4, 4]);
        _output.Write((ushort)Math.Max(2, milliseconds / 10));
        _output.Write([0, 0]);
        _output.Write((byte)0x2C);
        _output.Write((uint)0);
        _output.Write((ushort)_width);
        _output.Write((ushort)_height);
        _output.Write((byte)0x87);
        _output.Write(palette);
        var indexes = new byte[pixels.Length];
        for (int i = 0; i < pixels.Length; i++)
            indexes[i] = map[Shorten(pixels[i])];
        Compress(indexes);
    }

    public void Finish()
    {
        _output.Write((byte)0x3B);
        _output.Flush();
    }

    private static int Shorten(int color) => (color >> 9 & 0x7C00) | (color >> 6 & 0x3E0) | (color >> 3 & 0x1F);

    /// <summary>Splits the colors again and again where they differ most, until there are 256 groups.</summary>
    private static (byte[] Palette, byte[] Map) ChooseColors(int[] pixels)
    {
        var counts = new int[1 << 15];
        foreach (int pixel in pixels)
            counts[Shorten(pixel)]++;
        var groups = new List<int[]> { Enumerable.Range(0, counts.Length).Where(color => counts[color] > 0).ToArray() };
        static int Part(int color, int channel) => color >> (10 - channel * 5) & 31;
        static (int Channel, int Range) Widest(int[] colors)
            => Enumerable.Range(0, 3).Select(channel => (channel, colors.Max(color => Part(color, channel)) - colors.Min(color => Part(color, channel)))).MaxBy(range => range.Item2);
        var spans = new List<(int Channel, int Range)> { Widest(groups[0]) };
        while (groups.Count < 256)
        {
            int next = -1;
            double most = 0;
            for (int i = 0; i < groups.Count; i++)
            {
                double weight = spans[i].Range * Math.Sqrt(groups[i].Sum(color => (long)counts[color]));
                if (groups[i].Length > 1 && weight > most)
                    (next, most) = (i, weight);
            }

            if (next < 0)
                break;
            int channel = spans[next].Channel;
            var colors = groups[next].OrderBy(color => Part(color, channel)).ToArray();
            long half = colors.Sum(color => (long)counts[color]) / 2, seen = 0;
            int cut = 0;
            while (cut < colors.Length - 2 && (seen += counts[colors[cut]]) < half)
                cut++;
            groups[next] = colors[..(cut + 1)];
            groups.Add(colors[(cut + 1)..]);
            spans[next] = Widest(groups[next]);
            spans.Add(Widest(groups[^1]));
        }

        var palette = new byte[768];
        var map = new byte[counts.Length];
        for (int i = 0; i < groups.Count; i++)
        {
            long total = groups[i].Sum(color => (long)counts[color]);
            for (int channel = 0; channel < 3; channel++)
                palette[i * 3 + channel] = (byte)(groups[i].Sum(color => (long)counts[color] * (Part(color, channel) * 255 / 31)) / Math.Max(1, total));
            foreach (int color in groups[i])
                map[color] = (byte)i;
        }

        return (palette, map);
    }

    private void Compress(byte[] indexes)
    {
        _output.Write((byte)8);
        var block = new byte[255];
        int used = 0, bits = 0, held = 0, size = 9, next = 258;
        var known = new Dictionary<int, int>(4096);

        void Emit(int code)
        {
            held |= code << bits;
            bits += size;
            while (bits >= 8)
            {
                Put((byte)held);
                held >>= 8;
                bits -= 8;
            }
        }

        void Put(byte value)
        {
            block[used++] = value;
            if (used == 255)
                Flush();
        }

        void Flush()
        {
            if (used == 0)
                return;
            _output.Write((byte)used);
            _output.Write(block, 0, used);
            used = 0;
        }

        Emit(256);
        int current = indexes[0];
        foreach (byte index in indexes.AsSpan(1))
        {
            int pair = current << 8 | index;
            if (known.TryGetValue(pair, out int code))
            {
                current = code;
                continue;
            }

            Emit(current);
            if (next < 4096)
            {
                known[pair] = next++;
                if (next > 1 << size && size < 12)
                    size++;
            }
            else
            {
                Emit(256);
                known.Clear();
                (size, next) = (9, 258);
            }

            current = index;
        }

        Emit(current);
        // The reader adds one more entry after the last color.
        if (next == 1 << size && size < 12)
            size++;
        Emit(257);
        if (bits > 0)
            Put((byte)held);
        Flush();
        _output.Write((byte)0);
    }
}
