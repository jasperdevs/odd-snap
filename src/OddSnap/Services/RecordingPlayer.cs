using System.Diagnostics;
using System.Drawing;
using System.Globalization;
using System.IO;
using OddSnap.Capture;

namespace OddSnap.Services;

/// <summary>One picture of a recording: four bytes for every pixel, and when it is shown.</summary>
internal sealed record PlayedFrame(byte[] Pixels, Size Size, TimeSpan Time);

/// <summary>
/// Reads the pictures of a recording as fast as they are shown. FFmpeg decodes them, because it is there wherever
/// something can be recorded, and reads every format that can be recorded.
/// </summary>
internal sealed class RecordingPlayer(string path, double fps) : IDisposable
{
    /// <summary>Enough to get over a hiccup, and not much memory.</summary>
    private const int Ahead = 6;

    /// <summary>More than this many pixels a second only costs time, and the window seldom shows more.</summary>
    internal const int MaxWidth = 1920;

    private readonly double _fps = double.IsFinite(fps) ? Math.Clamp(fps, 1, 60) : 30;
    private readonly object _lock = new();
    private Run? _run;

    /// <summary>Pictures from one place on, at one speed.</summary>
    private sealed class Run(Process process, TimeSpan from, double speed)
    {
        public readonly Process Process = process;
        public readonly TimeSpan From = from;
        public readonly double Speed = speed;
        public readonly Queue<PlayedFrame> Frames = new();
        public readonly Stack<byte[]> Free = new();
        public bool Stopped, Ended;
        public TimeSpan ReadUntil = from;
    }

    /// <summary>Starts to read. What was read before is forgotten.</summary>
    public void Play(TimeSpan from, double speed, Size size)
    {
        Stop();
        // A window that is minimized has no room for a picture.
        if (size.Width < 2 || size.Height < 2 || VideoRecorder.FindFfmpeg() is not { } ffmpeg)
            return;

        Run run;
        try
        {
            run = new Run(Start(ffmpeg, BuildArguments(path, from, speed, size, _fps)), from, speed);
        }
        catch (Exception ex) when (ex is InvalidOperationException or System.ComponentModel.Win32Exception)
        {
            AppDiagnostics.LogWarning("recording-player.start", ex.Message, ex);
            return;
        }

        lock (_lock)
            _run = run;
        new Thread(() => Read(run, size)) { IsBackground = true, Name = "RecordingPlayer" }.Start();
    }

    /// <summary>How far the pictures reach that were read so far. Playing on beyond that has to wait.</summary>
    public TimeSpan ReadUntil
    {
        get
        {
            lock (_lock)
                return _run is null or { Ended: true } ? TimeSpan.MaxValue : _run.ReadUntil;
        }
    }

    /// <summary>Where the pictures ended, once there are no more. Before the end of the recording when it can't be read on.</summary>
    public TimeSpan? EndedAt
    {
        get
        {
            lock (_lock)
                return _run is { Ended: true } run ? run.ReadUntil : null;
        }
    }

    /// <summary>The picture that belongs to a moment, when there is a newer one than before. Give it back with <see cref="Return"/>.</summary>
    public PlayedFrame? Take(TimeSpan time)
    {
        lock (_lock)
        {
            PlayedFrame? newest = null;
            while (_run is { } run && run.Frames.TryPeek(out var next) && next.Time <= time)
            {
                if (newest is not null)
                    run.Free.Push(newest.Pixels);
                newest = run.Frames.Dequeue();
            }

            if (newest is not null)
                Monitor.PulseAll(_lock);
            return newest;
        }
    }

    public void Return(PlayedFrame frame)
    {
        lock (_lock)
            _run?.Free.Push(frame.Pixels);
    }

    public void Stop()
    {
        Run? run;
        lock (_lock)
        {
            run = _run;
            _run = null;
            if (run is null)
                return;
            run.Stopped = true;
            Monitor.PulseAll(_lock);
        }

        Kill(run.Process);
    }

    public void Dispose() => Stop();

    private void Read(Run run, Size size)
    {
        int length = size.Width * size.Height * 4;
        var between = TimeSpan.FromSeconds(run.Speed / _fps);
        try
        {
            var stream = run.Process.StandardOutput.BaseStream;
            for (long number = 0; ; number++)
            {
                byte[]? pixels;
                lock (_lock)
                {
                    while (!run.Stopped && run.Frames.Count >= Ahead)
                        Monitor.Wait(_lock);
                    if (run.Stopped)
                        return;
                    if (!run.Free.TryPop(out pixels) || pixels.Length != length)
                        pixels = new byte[length];
                }

                if (stream.ReadAtLeast(pixels, length, throwOnEndOfStream: false) < length)
                    return;

                var time = run.From + between * number;
                lock (_lock)
                {
                    run.Frames.Enqueue(new PlayedFrame(pixels, size, time));
                    run.ReadUntil = time + between;
                }
            }
        }
        catch (Exception ex) when (ex is IOException or ObjectDisposedException or InvalidOperationException)
        {
            // It was stopped.
        }
        finally
        {
            lock (_lock)
                run.Ended = true;
            Kill(run.Process);
            run.Process.Dispose();
        }
    }

    /// <summary>One sharp picture, or null when there is none or it is no longer wanted.</summary>
    public static async Task<PlayedFrame?> ReadOneAsync(string path, TimeSpan time, Size size, double fps, CancellationToken cancellation)
    {
        if (VideoRecorder.FindFfmpeg() is not { } ffmpeg)
            return null;

        try
        {
            using var process = Start(ffmpeg, BuildArguments(path, time, 1, size, fps, only: 1));
            using var stop = cancellation.Register(() => Kill(process));
            var pixels = new byte[size.Width * size.Height * 4];
            int read = await process.StandardOutput.BaseStream.ReadAtLeastAsync(pixels, pixels.Length, throwOnEndOfStream: false, CancellationToken.None).ConfigureAwait(false);
            return read == pixels.Length && !cancellation.IsCancellationRequested ? new PlayedFrame(pixels, size, time) : null;
        }
        catch (Exception ex) when (ex is IOException or InvalidOperationException or System.ComponentModel.Win32Exception)
        {
            return null;
        }
    }

    internal static string BuildArguments(string path, TimeSpan from, double speed, Size size, double fps, int only = 0)
    {
        static string Number(double value) => value.ToString("0.######", CultureInfo.InvariantCulture);
        // After -ss, times count from the place that was asked for. The first picture may come later than that, and
        // fps fills the gap with it, so every picture keeps its own time.
        // Much faster than normal, pictures that no other one builds on are not even decoded.
        string skip = speed >= 4 ? "-skip_frame noref " : "";
        string timing = only > 0 ? "" : $"setpts=PTS/{Number(speed)},fps={Number(fps)}:start_time=0,";
        return $"{skip}-ss {Number(from.TotalSeconds)} -i \"{path}\" -an -sn -vf \"{timing}scale={size.Width}:{size.Height}:flags=bilinear\"{(only > 0 ? $" -frames:v {only}" : "")} -f rawvideo -pix_fmt bgra pipe:1";
    }

    /// <summary>How large to read the pictures: as they are shown, with even sides, and never larger than they are.</summary>
    internal static Size FitInto(Size video, double width, double height)
    {
        if (video.Width < 1 || video.Height < 1)
            return Size.Empty;
        double scale = Math.Min(1, Math.Min(Math.Min(width, MaxWidth) / video.Width, height / video.Height));
        return new Size(Math.Max(2, (int)Math.Round(video.Width * scale / 2) * 2), Math.Max(2, (int)Math.Round(video.Height * scale / 2) * 2));
    }

    private static Process Start(string ffmpeg, string arguments) =>
        Process.Start(new ProcessStartInfo(ffmpeg, "-hide_banner -loglevel quiet -nostdin " + arguments)
        {
            UseShellExecute = false,
            CreateNoWindow = true,
            RedirectStandardOutput = true,
        }) ?? throw new InvalidOperationException("FFmpeg did not start.");

    private static void Kill(Process process)
    {
        try { process.Kill(); }
        catch (Exception ex) when (ex is InvalidOperationException or System.ComponentModel.Win32Exception) { } // it already ended
    }
}
