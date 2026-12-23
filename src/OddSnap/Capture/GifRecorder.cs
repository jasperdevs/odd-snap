using System.Collections.Concurrent;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using AnimatedGif;
using OddSnap.Helpers;
using OddSnap.Services;

namespace OddSnap.Capture;

/// <summary>
/// Captures screen frames at a target FPS and encodes them to GIF.
/// Pure engine — no UI. Create, Start, Stop/Discard.
/// </summary>
public sealed class GifRecorder : IDisposable
{
    private const int DefaultInitialCaptureDelayMs = 0;
    private readonly Rectangle _region;
    private readonly int _fps;
    private readonly int _maxDurationMs;
    private readonly bool _showCursor;
    private readonly RecordingInputOverlay? _input;

    /// <summary>Seconds to leave out at the start and end.</summary>
    public (double Start, double End) Trim { get; init; }
    private readonly string _tempDir;
    private readonly CancellationTokenSource _cts = new();
    private readonly BlockingCollection<(Bitmap frame, int index)> _frameQueue;
    private readonly string? _ffmpegPath;
    private const string TempFolderPrefix = "oddsnap_gif_";
    private readonly string? _framesPath;

    private Thread? _captureThread;
    private Thread? _writerThread;
    private int _frameCount;
    private int _writtenFrameCount;
    private readonly RecordingPause _pause = new();
    private readonly long _createdTicks = Stopwatch.GetTimestamp();
    private bool _disposed;
    private int _initialCaptureDelayMs = DefaultInitialCaptureDelayMs;
    private TimeSpan _capturedDuration;

    public int FrameCount => _frameCount;
    public TimeSpan Elapsed => _pause.GetActiveTime(_createdTicks);
    public bool IsPaused => _pause.IsPaused;

    /// <summary>Stops taking frames until resumed. The result has no gap.</summary>
    public void SetPaused(bool paused) => _pause.Set(paused);
    public bool IsRecording => _captureThread?.IsAlive == true;

    public GifRecorder(Rectangle region, int fps = 15, int maxDurationSeconds = 30, bool showCursor = false, RecordingInputOverlay? input = null)
    {
        _input = input;
        _region = region;
        _frameQueue = new(GetQueueCapacity(region.Size));
        _fps = Math.Clamp(fps, 5, 30);
        _maxDurationMs = maxDurationSeconds * 1000;
        _showCursor = showCursor;
        _tempDir = Path.Combine(Path.GetTempPath(), $"{TempFolderPrefix}{Guid.NewGuid():N}");
        Directory.CreateDirectory(_tempDir);
        _ffmpegPath = VideoRecorder.FindFfmpeg();
        _framesPath = _ffmpegPath is null ? null : Path.Combine(_tempDir, "frames.mkv");
    }

    /// <summary>Enough to get over a short delay of the disk, but a large screen must not take hundreds of megabytes for it.</summary>
    internal static int GetQueueCapacity(Size frame)
        => (int)Math.Clamp(96L * 1024 * 1024 / Math.Max(1L, frame.Width * 4L * frame.Height), 3, 12);

    public void Start(int initialCaptureDelayMs = DefaultInitialCaptureDelayMs)
    {
        _initialCaptureDelayMs = Math.Max(0, initialCaptureDelayMs);

        // Producer: capture frames
        _captureThread = new Thread(CaptureLoop) { IsBackground = true, Name = "GifCapture" };
        _captureThread.Start();

        // Consumer: write frames to disk
        _writerThread = new Thread(WriteLoop) { IsBackground = true, Name = "GifWriter" };
        _writerThread.Start();
    }

    private void CaptureLoop()
    {
        using var screenPixels = new Native.PerMonitorDpiScope();
        var ct = _cts.Token;
        int index = 0;
        long firstFrameTicks = 0;

        try
        {
            using var awake = Native.Kernel32.KeepAwake();
            using var frameCapturer = ScreenCapture.CreateRecordingFrameCapturer(_region, _showCursor, _input);

            if (_initialCaptureDelayMs > 0)
            {
                try { Thread.Sleep(_initialCaptureDelayMs); }
                catch (ThreadInterruptedException) { return; }
            }

            firstFrameTicks = Stopwatch.GetTimestamp() - _pause.TotalTicks;
            for (long slot = 1; !ct.IsCancellationRequested; slot++)
            {
                _pause.WaitWhilePaused(ct);
                if (ct.IsCancellationRequested)
                    break;

                // Auto-stop at max duration
                if (Elapsed.TotalMilliseconds >= _maxDurationMs)
                    break;

                try
                {
                    Bitmap? frame = frameCapturer.CaptureBitmap();
                    try
                    {
                        if (_frameQueue.TryAdd((frame, index), 100, ct))
                        {
                            Interlocked.Increment(ref _frameCount);
                            index++;
                            frame = null;
                        }
                    }
                    finally { frame?.Dispose(); }
                }
                catch (OperationCanceledException) { break; }
                catch { /* skip frame on capture error */ }

                // Wait for the next slot on a fixed clock, so short oversleeps don't add up. Skip missed slots.
                double elapsedMs = _pause.GetActiveTime(firstFrameTicks).TotalMilliseconds;
                slot = Math.Max(slot, (long)(elapsedMs * _fps / 1000d));
                int sleep = (int)Math.Ceiling(slot * 1000d / _fps - elapsedMs);
                if (sleep > 0)
                    ct.WaitHandle.WaitOne(sleep);
            }
        }
        finally
        {
            if (firstFrameTicks != 0)
                _capturedDuration = _pause.GetActiveTime(firstFrameTicks);
            try { _frameQueue.CompleteAdding(); } catch { }
        }
    }

    /// <summary>
    /// The rate frames really arrived at. A busy PC captures fewer than requested, and playing those at the
    /// requested rate would speed the recording up.
    /// </summary>
    internal static double GetPlaybackFps(int frameCount, TimeSpan duration, int requestedFps)
    {
        if (frameCount < 2 || duration <= TimeSpan.Zero)
            return requestedFps;

        return Math.Clamp(frameCount / duration.TotalSeconds, 0.1, requestedFps);
    }

    private void WriteLoop()
    {
        try
        {
            if (_framesPath is { } framesPath)
            {
                WriteFrameVideo(framesPath);
                return;
            }

            foreach (var (frame, index) in _frameQueue.GetConsumingEnumerable())
            {
                string path = Path.Combine(_tempDir, $"frame_{index:D6}.bmp");
                using (frame)
                {
                    frame.Save(path, ImageFormat.Bmp);
                }
                Interlocked.Increment(ref _writtenFrameCount);
            }
        }
        catch (ObjectDisposedException) { }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or System.Runtime.InteropServices.ExternalException or InvalidOperationException)
        {
            // Usually a full disk. The recording stops, and what was written so far becomes the GIF.
            AppDiagnostics.LogWarning("gif.frame-write", ex.Message, ex);
            try { _cts.Cancel(); } catch (ObjectDisposedException) { }
            while (_frameQueue.TryTake(out var pending))
                pending.frame.Dispose();
        }
    }

    /// <summary>
    /// Keeps the frames in a lossless video until the recording stops. Uncompressed they take gigabytes a minute;
    /// most of the screen stays the same from one frame to the next, so this is a small part of that.
    /// </summary>
    private void WriteFrameVideo(string framesPath)
    {
        using var ffmpeg = new Process
        {
            StartInfo = new ProcessStartInfo
            {
                FileName = _ffmpegPath!,
                Arguments = $"-y -f rawvideo -pix_fmt bgra -s {_region.Width}x{_region.Height} -framerate {_fps} -i pipe:0 -c:v libx264rgb -preset ultrafast -qp 0 -pix_fmt bgr24 \"{framesPath}\"",
                UseShellExecute = false,
                CreateNoWindow = true,
                RedirectStandardInput = true,
                RedirectStandardError = true,
            }
        };
        var stderr = new LimitedTextBuffer(32_768);
        ffmpeg.ErrorDataReceived += (_, e) =>
        {
            if (!string.IsNullOrWhiteSpace(e.Data))
                stderr.AppendLine(e.Data);
        };
        ffmpeg.Start();
        ffmpeg.BeginErrorReadLine();

        try
        {
            using (var stream = ffmpeg.StandardInput.BaseStream)
            {
                byte[]? frameBuffer = null;
                foreach (var (frame, _) in _frameQueue.GetConsumingEnumerable())
                {
                    using (frame)
                    {
                        frameBuffer = WriteBitmapBgra(frame, stream, frameBuffer);
                    }
                    Interlocked.Increment(ref _writtenFrameCount);
                }
            }

            if (!VideoRecorder.WaitWhileWorking(ffmpeg, ffmpeg.WaitForExit))
                throw new IOException("FFmpeg stopped responding while keeping the frames.");
            if (ffmpeg.ExitCode != 0)
                throw new IOException($"FFmpeg could not keep the frames (exit code {ffmpeg.ExitCode}). {stderr}");
        }
        catch (IOException ex) when (ex.Message.Length > 0 && ffmpeg.WaitForExit(2_000) && stderr.ToString() is { Length: > 0 } reason && !ex.Message.Contains(reason))
        {
            throw new IOException($"{ex.Message} {reason}", ex);
        }
        finally
        {
            try
            {
                if (!ffmpeg.HasExited)
                    ffmpeg.Kill(entireProcessTree: true);
                ffmpeg.WaitForExit(2_000);
            }
            catch (Exception ex) when (ex is InvalidOperationException or System.ComponentModel.Win32Exception) { }
        }
    }

    /// <summary>Frees the space of recordings that were cut off by a crash or a power cut.</summary>
    public static void DeleteAbandonedFrames()
    {
        try
        {
            foreach (var folder in Directory.EnumerateDirectories(Path.GetTempPath(), TempFolderPrefix + "*"))
            {
                if (IsAbandoned(folder))
                    TryDeleteTempDirectory(folder);
            }
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            AppDiagnostics.LogWarning("gif.temp-cleanup", ex.Message, ex);
        }
    }

    /// <summary>Another OddSnap, such as a portable one, may be recording right now.</summary>
    internal static bool IsAbandoned(string folder)
        => Directory.EnumerateFiles(folder).Select(File.GetLastWriteTimeUtc)
            .Append(Directory.GetLastWriteTimeUtc(folder)).Max() < DateTime.UtcNow.AddDays(-1);

    /// <summary>Stops recording and encodes frames to GIF. Uses FFmpeg when available.</summary>
    public string StopAndEncode(string outputPath)
    {
        _cts.Cancel();
        // Ensure the consumer can drain and exit promptly.
        try { _frameQueue.CompleteAdding(); } catch { }

        // Wait for capture/writer threads to finish flushing frames to disk.
        if (_captureThread != null && !_captureThread.Join(10_000))
            throw new TimeoutException("GIF capture thread did not stop in time.");
        if (_writerThread != null && !_writerThread.Join(120_000))
            throw new TimeoutException("GIF writer thread did not flush frames in time.");

        try
        {
            var frameFiles = _framesPath is null
                ? Directory.EnumerateFiles(_tempDir, "frame_*.bmp").ToArray()
                : Array.Empty<string>();
            if (frameFiles.Length > 1)
                Array.Sort(frameFiles, StringComparer.Ordinal);

            int writtenFrameCount = Math.Max(_writtenFrameCount, frameFiles.Length);
            if (writtenFrameCount == 0)
                throw new InvalidOperationException("No frames captured.");

            double playbackFps = GetPlaybackFps(writtenFrameCount, _capturedDuration, _fps);

            int firstFrame = 0, frameCount = writtenFrameCount;
            if (RecordingTrimmer.GetAutomaticRange(TimeSpan.FromSeconds(writtenFrameCount / playbackFps), Trim.Start, Trim.End) is { } kept)
            {
                firstFrame = Math.Min(writtenFrameCount - 1, (int)Math.Round(kept.Start.TotalSeconds * playbackFps));
                frameCount = Math.Clamp((int)Math.Round(kept.Length.TotalSeconds * playbackFps), 1, writtenFrameCount - firstFrame);
            }

            // Try FFmpeg first for palette-optimized encoding.
            // If FFmpeg fails for any reason, fall back to in-process encoding.
            Exception? ffmpegError = null;
            var ffmpeg = _ffmpegPath;
            if (ffmpeg != null)
            {
                try
                {
                    EncodeFfmpegGif(ffmpeg, _framesPath!, outputPath, firstFrame, frameCount, playbackFps);
                }
                catch (Exception ex)
                {
                    ffmpegError = ex;
                    TryDeleteTempFile(outputPath, "failed GIF output");
                }
            }

            if (!IsValidOutputFile(outputPath))
            {
                if (frameFiles.Length == 0)
                    throw new InvalidOperationException(
                        ffmpegError != null
                            ? $"GIF encoding failed. FFmpeg error: {ffmpegError.Message}"
                            : "GIF encoding failed.");

                try
                {
                    EncodeAnimatedGif(outputPath, frameFiles[firstFrame..Math.Min(frameFiles.Length, firstFrame + frameCount)], playbackFps);
                }
                catch (Exception ex)
                {
                    throw new InvalidOperationException(
                        ffmpegError != null
                            ? $"GIF encoding failed. FFmpeg error: {ffmpegError.Message}"
                            : "GIF encoding failed.",
                        ex);
                }
            }

            if (!IsValidOutputFile(outputPath))
                throw new InvalidOperationException("GIF encoding failed — no output file produced.");

            return outputPath;
        }
        finally
        {
            Cleanup();
        }
    }

    private void EncodeFfmpegGif(string ffmpegPath, string framesPath, string outputPath, int firstFrame, int frameCount, double fps)
    {
        string paletteFile = Path.Combine(_tempDir, "palette.png");
        string input = $"-r {FormatFps(fps)} -i \"{framesPath}\"";
        string kept = $"trim=start_frame={firstFrame}:end_frame={firstFrame + frameCount},setpts=PTS-STARTPTS";

        // Two passes: the colors that fit this recording best, then the GIF with them.
        RunFfmpegChecked(ffmpegPath, $"-y {input} -vf \"{kept},palettegen=stats_mode=diff\" \"{paletteFile}\"");

        if (!File.Exists(paletteFile) || new FileInfo(paletteFile).Length == 0)
            throw new InvalidOperationException("FFmpeg palette generation failed — no palette file produced.");

        RunFfmpegChecked(ffmpegPath,
            $"-y {input} -i \"{paletteFile}\" -lavfi \"[0:v]{kept}[v];[v][1:v]paletteuse=dither=sierra2_4a:diff_mode=rectangle\" \"{outputPath}\"");

        if (!IsValidOutputFile(outputPath))
            throw new InvalidOperationException("FFmpeg GIF encoding failed — no output file produced.");
    }

    private static string FormatFps(double fps)
        => fps.ToString("0.###", System.Globalization.CultureInfo.InvariantCulture);

    private static void RunFfmpegChecked(string path, string args)
    {
        using var proc = new Process
        {
            StartInfo = new ProcessStartInfo
            {
                FileName = path,
                Arguments = args,
                UseShellExecute = false,
                CreateNoWindow = true,
                RedirectStandardError = true,
            }
        };

        var stderr = new LimitedTextBuffer(32_768);
        proc.ErrorDataReceived += (_, e) =>
        {
            if (!string.IsNullOrWhiteSpace(e.Data))
                stderr.AppendLine(e.Data);
        };

        proc.Start();
        proc.BeginErrorReadLine();

        if (!VideoRecorder.WaitWhileWorking(proc, proc.WaitForExit))
        {
            try { proc.Kill(entireProcessTree: true); } catch { }
            try { proc.WaitForExit(2_000); } catch { }
            throw new TimeoutException("FFmpeg timed out while encoding GIF.");
        }

        try { proc.WaitForExit(500); } catch { } // allow async stderr flush

        if (proc.ExitCode != 0)
            throw new InvalidOperationException($"FFmpeg failed (exit code {proc.ExitCode}). {stderr}");
    }

    private static void EncodeAnimatedGif(string outputPath, string[] frameFiles, double fps)
    {
        using var gif = AnimatedGif.AnimatedGif.Create(outputPath, (int)Math.Round(1000 / fps));
        for (int i = 0; i < frameFiles.Length; i++)
        {
            using var img = Image.FromFile(frameFiles[i]);
            gif.AddFrame(img, delay: GetFrameDelayMs(i, fps), quality: GifQuality.Bit8);
        }
    }

    /// <summary>GIF delays are whole hundredths of a second, so spread the rounding over the frames.</summary>
    internal static int GetFrameDelayMs(int index, double fps)
    {
        static int Hundredths(int frame, double fps) => (int)Math.Round(frame * 100 / fps);
        return (Hundredths(index + 1, fps) - Hundredths(index, fps)) * 10;
    }

    /// <summary>Gets the first frame as a Bitmap for preview. Caller must dispose.</summary>
    public Bitmap? GetFirstFrame()
    {
        try
        {
            var first = Path.Combine(_tempDir, "frame_000000.bmp");
            return File.Exists(first) ? BitmapPerf.LoadDetached(first) : null;
        }
        catch { return null; }
    }

    /// <summary>Cancels recording and discards all frames.</summary>
    public void Discard()
    {
        _cts.Cancel();
        try { _frameQueue.CompleteAdding(); } catch { }
        _captureThread?.Join(10_000);
        _writerThread?.Join(10_000);
        Cleanup();
    }

    private void Cleanup()
    {
        TryDeleteTempDirectory(_tempDir);
    }

    public void Dispose()
    {
        if (_disposed) return;
        _disposed = true;
        _cts.Cancel();
        try { _frameQueue.CompleteAdding(); } catch { }
        JoinThreadIfNotCurrent(_captureThread, 3_000);
        JoinThreadIfNotCurrent(_writerThread, 3_000);
        while (_frameQueue.TryTake(out var pending))
            pending.frame.Dispose();
        _frameQueue.Dispose();
        _cts.Dispose();
        Cleanup();
    }

    private static void JoinThreadIfNotCurrent(Thread? thread, int timeoutMs)
    {
        if (thread is null || !thread.IsAlive || ReferenceEquals(thread, Thread.CurrentThread))
            return;

        try { thread.Join(timeoutMs); } catch { }
    }

    private static bool IsValidOutputFile(string path)
    {
        try { return File.Exists(path) && new FileInfo(path).Length > 0; }
        catch { return false; }
    }

    private static void TryDeleteTempFile(string? path, string context)
    {
        if (string.IsNullOrWhiteSpace(path))
            return;

        try
        {
            if (File.Exists(path))
                File.Delete(path);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning(
                "gif.temp-cleanup",
                $"Failed to delete {context} temporary file {Path.GetFileName(path)}: {ex.Message}",
                ex);
        }
    }

    private static void TryDeleteTempDirectory(string path)
    {
        try
        {
            if (Directory.Exists(path))
                Directory.Delete(path, true);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning(
                "gif.temp-cleanup",
                $"Failed to delete GIF temporary directory {Path.GetFileName(path)}: {ex.Message}",
                ex);
        }
    }

    private static byte[] WriteBitmapBgra(Bitmap bitmap, Stream stream, byte[]? buffer)
    {
        var rect = new Rectangle(0, 0, bitmap.Width, bitmap.Height);
        var data = bitmap.LockBits(rect, ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
        try
        {
            int bytes = data.Stride * data.Height;
            if (buffer is null || buffer.Length != bytes)
                buffer = new byte[bytes];
            System.Runtime.InteropServices.Marshal.Copy(data.Scan0, buffer, 0, bytes);
            stream.Write(buffer, 0, bytes);
            return buffer;
        }
        finally
        {
            bitmap.UnlockBits(data);
        }
    }

}
