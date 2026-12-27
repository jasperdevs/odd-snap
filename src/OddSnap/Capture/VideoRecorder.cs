using System.Collections.Concurrent;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Imaging;
using System.Globalization;
using System.IO;
using NAudio.Wave;
using OddSnap.Helpers;
using OddSnap.Services;

namespace OddSnap.Capture;

/// <summary>
/// Captures screen frames and pipes them to FFmpeg for MP4/WebM encoding.
/// Same lifecycle as GifRecorder: Create, Start, Pause/Resume, Stop/Discard.
/// </summary>
public sealed partial class VideoRecorder : IDisposable
{
    private const int DefaultInitialCaptureDelayMs = 0;
    private const double DurationValidationToleranceSeconds = 0.35d;
    private const int MaxPreviewLongEdge = 640;
    // Players assume these colors for HD video. FFmpeg's own default differs, which shifted every red and green.
    // Newer FFmpegs only write down what the pictures themselves say, so they are marked as well.
    private const string ColorTags = "setparams=range=tv:colorspace=bt709:color_primaries=bt709:color_trc=bt709";
    private const string ColorFilter = "scale=out_color_matrix=bt709:out_range=tv:flags=accurate_rnd+full_chroma_int,format={0}," + ColorTags;
    private const string HighQualityScaleFlags = "lanczos+accurate_rnd+full_chroma_int";
    public enum Format { MP4, WebM, MKV }
    private static readonly object FfmpegPathLock = new();
    private static string? _cachedFfmpegPath;
    private static bool _ffmpegPathResolved;

    private readonly Rectangle _region;
    private readonly int _fps;
    private readonly int _maxDurationMs;
    private readonly Format _format;
    private readonly int _maxHeight; // 0 = original
    private readonly bool _showCursor;
    private readonly RecordingInputOverlay? _input;
    private readonly bool _recordMic;
    private readonly string? _micDeviceId;
    private readonly bool _recordDesktop;
    private readonly string? _desktopDeviceId;
    private readonly Models.WebcamOptions? _webcamOptions;
    private Task<WebcamSource>? _webcamStart;
    private readonly CancellationTokenSource _cts = new();
    private readonly object _previewFrameLock = new();

    private Thread? _captureThread;
    private Process? _ffmpeg;
    private Stream? _ffmpegStdin;
    private LimitedTextBuffer? _ffmpegStderr;
    private readonly object _ffmpegGate = new();
    private Func<VideoEncoder, string>? _writeArguments;
    private bool _abandoned; // nothing is kept any more, so there is no point in starting over
    private FfmpegState _state = new();
    private const int OpeningLimitMs = 5_000, StuckLimitMs = 10_000;
    private volatile bool _busy; // waiting for FFmpeg
    private long _progress; // changes with every picture FFmpeg takes
    private bool _sentAny;
    private volatile bool _cardStuck; // it had to be ended

    /// <summary>What is known about one running FFmpeg.</summary>
    private sealed class FfmpegState
    {
        public volatile bool Opened; // the encoder is open, which does not mean that it encodes
        public volatile int Frames; // how many came out of the encoder
        /// <summary>True once the first came out, false when it ended without.</summary>
        public readonly TaskCompletionSource<bool> Works = new(TaskCreationOptions.RunContinuationsAsynchronously);
        /// <summary>Whether it ended well.</summary>
        public readonly TaskCompletionSource<bool> Ended = new(TaskCreationOptions.RunContinuationsAsynchronously);
    }

    private readonly Models.RecordingEncoder _encoderChoice;
    private int _extraBuffers;
    // Frames go back and forth between capturing and encoding, so a long recording needs no more memory than a short one.
    // The one that came back last goes out first: an encoder that keeps up then never needs all of them, and only
    // the ones that are used take memory.
    private readonly BlockingCollection<byte[]> _freeBuffers = new(new ConcurrentStack<byte[]>());
    private readonly BlockingCollection<(byte[] Pixels, long Frame)> _frames = new();
    private long _startTicks; // when the picture started, 0 before that
    private int _capturedFrameCount;
    private int _droppedFrameCount;
    private TimeSpan _recordedDuration = TimeSpan.Zero;
    private readonly RecordingPause _pause = new();
    private readonly long _createdTicks = Stopwatch.GetTimestamp();
    private bool _disposed;
    private static readonly TimeSpan CaptureReadyTimeout = TimeSpan.FromSeconds(2);
    private readonly ManualResetEventSlim _captureReady = new();
    private int _initialCaptureDelayMs = DefaultInitialCaptureDelayMs;
    private Thread? _delayedAudioStartThread;

    // Audio capture
    private IWaveIn? _micCapture;
    private IWaveIn? _desktopCapture;
    private RecordedSound? _micWriter;
    private RecordedSound? _desktopWriter;
    private EventHandler<WaveInEventArgs>? _micDataAvailableHandler;
    private EventHandler<WaveInEventArgs>? _desktopDataAvailableHandler;
    private string? _micWavPath;
    private string? _desktopWavPath;
    private int _micWriteFailureLogged;
    private int _desktopWriteFailureLogged;
    private Bitmap? _firstFramePreview;

    private string? _outputPath;

    /// <summary>
    /// The longest video, in seconds. Sound is kept as WAV until the recording stops, and that format ends at 4 GB:
    /// a little over six hours of <see cref="DesktopSoundFormat"/>.
    /// </summary>
    public const int MaxDurationSeconds = 6 * 60 * 60;
    internal static readonly WaveFormat DesktopSoundFormat = new(48000, 16, 2);
    internal static readonly WaveFormat MicrophoneSoundFormat = new(48000, 16, 1);

    /// <summary>Raised when the recording goes on without a sound, the camera or the graphics card it should have had. The text says which.</summary>
    public event Action<string>? SoundLost;
    private const string CardLost = "The graphics card could not encode this recording, so the processor does.";
    private const string CameraLost = "The camera could not start. The recording goes on without it.";
    private const string DesktopSoundLost = "Desktop audio could not be written. The recording may not contain desktop audio.";
    private const string MicrophoneSoundLost = "Microphone audio could not be written. The recording may not contain microphone audio.";

    /// <summary>True when FFmpeg stopped before the recording did, so only the first part was kept.</summary>
    public bool EndedEarly { get; private set; }

    /// <summary>True when that was because of the graphics card.</summary>
    public bool CardFailed { get; private set; }

    public int FrameCount => GetExpectedFrameCount(_recordedDuration, _fps);
    public int CapturedFrameCount => _capturedFrameCount;
    public int DroppedFrameCount => _droppedFrameCount;
    public TimeSpan Elapsed => _pause.GetActiveTime(_createdTicks);
    public bool IsRecording => _captureThread?.IsAlive == true;
    public bool IsPaused => _pause.IsPaused;

    public Bitmap? GetFirstFrame()
    {
        lock (_previewFrameLock)
            return _firstFramePreview is null ? null : new Bitmap(_firstFramePreview);
    }

    public VideoRecorder(Rectangle region, Format format = Format.MP4, int fps = 60,
                         int maxDurationSeconds = 300, int maxHeight = 0,
                         bool showCursor = false,
                         bool recordMic = false, string? micDeviceId = null,
                         bool recordDesktop = false, string? desktopDeviceId = null,
                         Models.WebcamOptions? webcam = null,
                         RecordingInputOverlay? input = null,
                         Models.RecordingEncoder encoder = Models.RecordingEncoder.Automatic)
    {
        _encoderChoice = encoder;
        _input = input;
        _region = region;
        _format = format;
        _fps = Math.Clamp(fps, 5, 60);
        _maxDurationMs = maxDurationSeconds * 1000;
        _maxHeight = maxHeight;
        _showCursor = showCursor;
        _recordMic = recordMic;
        _micDeviceId = micDeviceId;
        _recordDesktop = recordDesktop;
        _desktopDeviceId = desktopDeviceId;
        _webcamOptions = webcam;
    }

    public static string? FindFfmpeg()
    {
        lock (FfmpegPathLock)
        {
            // An update can move it: the folder is often named after the version.
            if (_ffmpegPathResolved && File.Exists(_cachedFfmpegPath))
                return _cachedFfmpegPath;

            _cachedFfmpegPath = null;
            _ffmpegPathResolved = false;

            var resolved = ResolveFfmpegPath();
            if (!string.IsNullOrWhiteSpace(resolved))
            {
                _cachedFfmpegPath = resolved;
                _ffmpegPathResolved = true;
            }

            return _cachedFfmpegPath;
        }
    }

    public void Start(string outputPath, int initialCaptureDelayMs = DefaultInitialCaptureDelayMs)
    {
        var ffmpegPath = FindFfmpeg();
        if (ffmpegPath == null)
            throw new FileNotFoundException("FFmpeg not found. Place ffmpeg.exe in the app folder or install it to PATH.");

        _initialCaptureDelayMs = Math.Max(0, initialCaptureDelayMs);
        _outputPath = outputPath;

        // The camera starts in the background; frames show it as soon as it is ready.
        if (_webcamOptions is not null)
        {
            var deviceId = _webcamOptions.DeviceId;
            _webcamStart = Task.Run(() => WebcamSource.StartAsync(deviceId));
            _webcamStart.ContinueWith(
                t =>
                {
                    AppDiagnostics.LogWarning("recording.webcam-start", $"Camera could not start: {t.Exception?.GetBaseException().Message}", t.Exception);
                    SoundLost?.Invoke(CameraLost);
                },
                TaskContinuationOptions.OnlyOnFaulted);
        }

        // Compute output dimensions
        int outW = _region.Width;
        int outH = _region.Height;
        bool scaledRecording = false;
        if (_maxHeight > 0 && outH > _maxHeight)
        {
            double scale = (double)_maxHeight / outH;
            outW = (int)(outW * scale);
            outH = _maxHeight;
            scaledRecording = true;
            // Ensure even dimensions for yuv420p encoders after intentional scaling.
            outW = Math.Max(2, outW / 2 * 2);
            outH = Math.Max(2, outH / 2 * 2);
        }

        _outputSize = new Size(outW, outH);
        // Scaling, cutting off a line and drawing the camera all need the original colors.
        _nv12 = !scaledRecording && _webcamOptions is null && ScreenCapture.CanConvertToNv12(_region);
        _writeArguments = encoder => $"-y {(encoder.OnCard ? "-stats_period 0.1 " : "")}-f matroska -i pipe:0 {BuildVideoCodecArguments(_format, _fps, _region.Width, _region.Height, outW, outH, scaledRecording, _nv12, encoder)} \"{outputPath}\"";
        Encoder = _format == Format.WebM ? VideoEncoders.Vp9 : EncoderForTests ?? VideoEncoders.Finder.Choose(_encoderChoice, ffmpegPath, _outputSize);
        if (_format != Format.WebM && !Encoder.OnCard && VideoEncoders.Finder.FindAsync(ffmpegPath).IsCompleted)
            Task.Run(SayCardLost);
        StartFfmpeg(ffmpegPath);

        // FFmpeg takes a moment to start, and nothing that happens until then may be lost.
        int buffers = GetBufferCount(starting: true);
        _extraBuffers = buffers - GetBufferCount(starting: false);
        for (int i = 0; i < buffers; i++)
            _freeBuffers.Add([]);

        _captureThread = new Thread(CaptureLoop) { IsBackground = true, Name = "VideoCapture", Priority = ThreadPriority.AboveNormal };
        _captureThread.Start();

        // Reading an HDR monitor takes a moment to start. Sound that did not wait would run ahead of the picture.
        _captureReady.Wait(CaptureReadyTimeout);
        StartAudioCaptureWithDelay(outputPath);
    }

    /// <summary>What this recording is encoded with.</summary>
    internal VideoEncoder Encoder { get; private set; } = VideoEncoders.X264;

    /// <summary>Lets tests record with one that breaks.</summary>
    internal VideoEncoder? EncoderForTests { private get; init; }

    /// <summary>What tests start instead of FFmpeg while the graphics card encodes.</summary>
    internal string? CardFfmpegForTests { private get; init; }

    /// <summary>How many bytes of pictures can wait while the encoder starts.</summary>
    internal long StartMemory { private get; init; } = Math.Clamp(GC.GetGCMemoryInfo().TotalAvailableMemoryBytes / 16, 300_000_000, 1_000_000_000);

    private int GetBufferCount(bool starting)
    {
        int usual = _nv12 ? 8 : 5;
        long bytes = _region.Width * (long)_region.Height * (_nv12 ? 3 : 8) / 2;
        // They only take memory once they are used, and are given back after the start. A busy graphics card can take seconds.
        return starting ? (int)Math.Clamp(StartMemory / Math.Max(1, bytes), usual, Math.Max(usual, _fps * OpeningLimitMs / 1000)) : usual;
    }

    private void StartFfmpeg(string ffmpegPath)
    {
        var ffmpeg = new Process
        {
            StartInfo = new ProcessStartInfo
            {
                FileName = Encoder.OnCard ? CardFfmpegForTests ?? ffmpegPath : ffmpegPath,
                Arguments = _writeArguments!(Encoder),
                UseShellExecute = false,
                CreateNoWindow = true,
                RedirectStandardInput = true,
                RedirectStandardError = true,
            },
            EnableRaisingEvents = true,
        };
        var stderr = _ffmpegStderr = new LimitedTextBuffer(32_768);
        var state = _state = new FfmpegState();
        ffmpeg.ErrorDataReceived += (_, e) =>
        {
            if (string.IsNullOrWhiteSpace(e.Data))
                return;
            if (e.Data.StartsWith("frame=", StringComparison.Ordinal))
            {
                // There are too many of these to keep.
                if (int.TryParse(e.Data[6..].TrimStart().Split(' ', 2)[0], out int frames) && frames > 0)
                {
                    state.Frames = frames;
                    state.Works.TrySetResult(true);
                }
                return;
            }

            stderr.AppendLine(e.Data);
            // It describes the output once every encoder is open.
            if (e.Data.StartsWith("Output #0", StringComparison.Ordinal))
                state.Opened = true;
        };
        ffmpeg.Exited += (_, _) =>
        {
            bool good = false;
            try
            {
                ffmpeg.WaitForExit(); // for the rest of what it said
                good = ffmpeg.ExitCode == 0;
            }
            catch (InvalidOperationException) { } // already disposed
            state.Works.TrySetResult(good);
            state.Ended.TrySetResult(good);
        };
        ffmpeg.Start();
        ffmpeg.BeginErrorReadLine();
        _ffmpegStdin = ffmpeg.StandardInput.BaseStream;
        _ffmpeg = ffmpeg;
    }

    /// <summary>
    /// The graphics card failed before there was anything to keep, for example because other apps use all it has. The
    /// processor takes over.
    /// </summary>
    private bool TryStartOver()
    {
        lock (_ffmpegGate)
        {
            if (_abandoned || !Encoder.OnCard || _ffmpeg is not { } failed)
                return false;

            AppDiagnostics.LogWarning("recording.encoder", $"{Encoder.Name} failed, so the processor encodes. {_ffmpegStderr}");
            try { failed.Kill(entireProcessTree: true); } catch { }
            failed.WaitForExit(2_000); // or the file would still be in use
            if (IsCardToBlame())
                VideoEncoders.Finder.Forget();
            Encoder = VideoEncoders.X264;
            StartFfmpeg(FindFfmpeg() ?? failed.StartInfo.FileName);
            failed.Dispose();
        }

        SayCardLost();
        return true;
    }

    /// <summary>Only to those who asked for the graphics card, and once: nothing about it changes with the next recording.</summary>
    private void SayCardLost()
    {
        if (_encoderChoice == Models.RecordingEncoder.GraphicsCard && VideoEncoders.Finder.ShouldSayLost())
            SoundLost?.Invoke(CardLost);
    }

    /// <summary>FFmpeg says when it can't write the file. Everything else that ends it is the graphics card or its driver.</summary>
    private bool IsCardToBlame()
        => Encoder.OnCard && _sentAny && (_cardStuck || !new[] { "No space left", "Permission denied", "Input/output error", "I/O error", "Error muxing", "Error writing", "av_interleaved_write_frame" }
            .Any(text => _ffmpegStderr!.ToString().Contains(text, StringComparison.OrdinalIgnoreCase)));

    /// <summary>Ends FFmpeg when the graphics card never answers, which looks like any other failure from there on.</summary>
    private void WatchCard(ManualResetEventSlim done)
    {
        const int step = 100;
        int opening = 0, stuck = 0;
        long before = -1;
        // Counted instead of measured, because the PC can sleep in between.
        while (!done.Wait(step) && Encoder.OnCard)
        {
            var state = _state;
            string? problem = null;
            if (!state.Opened && !state.Works.Task.IsCompleted)
            {
                // FFmpeg needs a second picture, and there is none during a pause.
                if (!_pause.IsPaused || _cts.IsCancellationRequested)
                    opening += step;
                if (opening >= OpeningLimitMs)
                    problem = "did not open";
                else if (_freeBuffers.Count == 0)
                    problem = "takes longer to open than pictures can be kept";
            }

            long now = Interlocked.Read(ref _progress) + state.Frames;
            stuck = _busy && now == before ? stuck + step : 0;
            before = now;
            if (stuck >= StuckLimitMs)
                problem = "stopped answering";
            if (problem is null)
                continue;

            lock (_ffmpegGate)
            {
                if (_abandoned || !Encoder.OnCard)
                    return;
                AppDiagnostics.LogWarning("recording.encoder-stuck", $"{Encoder.Name} {problem}.");
                _cardStuck = true;
                try { _ffmpeg!.Kill(entireProcessTree: true); } catch { }
            }
            return;
        }
    }

    private void StartAudioCaptureWithDelay(string outputPath)
    {
        if (!_recordDesktop && !_recordMic)
            return;

        _delayedAudioStartThread = new Thread(() =>
        {
            if (_initialCaptureDelayMs > 0)
            {
                try { Thread.Sleep(_initialCaptureDelayMs); }
                catch (ThreadInterruptedException) { return; }
            }

            if (_cts.IsCancellationRequested)
                return;

            StartAudioCapture(outputPath);
        })
        {
            IsBackground = true,
            Name = "VideoAudioStart"
        };
        _delayedAudioStartThread.Start();
    }

    private void StartAudioCapture(string outputPath)
    {
        string dir = Path.GetDirectoryName(outputPath) ?? Path.GetTempPath();

        if (_recordDesktop)
            StartDesktopAudioCapture(dir, outputPath);

        if (_recordMic)
            StartMicrophoneAudioCapture(dir, outputPath);
    }

    private void StartDesktopAudioCapture(string dir, string outputPath)
    {
        string wavPath = Path.Combine(dir, Path.GetFileNameWithoutExtension(outputPath) + "_desktop.wav");
        IWaveIn? capture = null;
        RecordedSound? writer = null;
        EventHandler<WaveInEventArgs>? dataAvailableHandler = null;
        bool started = false;

        try
        {
            capture = AudioService.CaptureDesktop(_desktopDeviceId);
            capture.WaveFormat = DesktopSoundFormat;

            writer = new RecordedSound(wavPath, capture.WaveFormat);
            dataAvailableHandler = (_, e) =>
            {
                // Nothing to keep in step with until the picture has started.
                long startTicks = Interlocked.Read(ref _startTicks);
                if (_pause.IsPaused || startTicks == 0)
                    return;

                try
                {
                    writer?.Write(e.Buffer, e.BytesRecorded, _pause.GetActiveTime(startTicks));
                }
                catch (Exception ex)
                {
                    LogAudioWriteFailureOnce(
                        ref _desktopWriteFailureLogged,
                        DesktopSoundLost,
                        ex);
                }
            };
            capture.DataAvailable += dataAvailableHandler;
            capture.RecordingStopped += (_, e) => ReportIfUnexpected(e, ref _desktopWriteFailureLogged, DesktopSoundLost);
            capture.StartRecording();

            _desktopWavPath = wavPath;
            _desktopCapture = capture;
            _desktopWriter = writer;
            _desktopDataAvailableHandler = dataAvailableHandler;
            started = true;
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning(
                "recording.audio-start",
                $"Desktop audio capture did not start: {ex.Message}",
                ex);
            SoundLost?.Invoke(DesktopSoundLost);
        }
        finally
        {
            if (!started)
            {
                if (capture is not null && dataAvailableHandler is not null)
                {
                    try { capture.DataAvailable -= dataAvailableHandler; } catch { }
                }

                try { writer?.Dispose(); } catch { }
                try { capture?.Dispose(); } catch { }
                TryDeleteRecordingTempFile(wavPath, "failed desktop audio startup");
            }
        }
    }

    private void StartMicrophoneAudioCapture(string dir, string outputPath)
    {
        string wavPath = Path.Combine(dir, Path.GetFileNameWithoutExtension(outputPath) + "_mic.wav");
        IWaveIn? capture = null;
        RecordedSound? writer = null;
        EventHandler<WaveInEventArgs>? dataAvailableHandler = null;
        bool started = false;

        try
        {
            capture = AudioService.CaptureMicrophone(_micDeviceId);
            capture.WaveFormat = MicrophoneSoundFormat;
            writer = new RecordedSound(wavPath, capture.WaveFormat);
            dataAvailableHandler = (_, e) =>
            {
                // Nothing to keep in step with until the picture has started.
                long startTicks = Interlocked.Read(ref _startTicks);
                if (_pause.IsPaused || startTicks == 0)
                    return;

                try
                {
                    writer?.Write(e.Buffer, e.BytesRecorded, _pause.GetActiveTime(startTicks));
                }
                catch (Exception ex)
                {
                    LogAudioWriteFailureOnce(
                        ref _micWriteFailureLogged,
                        MicrophoneSoundLost,
                        ex);
                }
            };
            capture.DataAvailable += dataAvailableHandler;
            capture.RecordingStopped += (_, e) => ReportIfUnexpected(e, ref _micWriteFailureLogged, MicrophoneSoundLost);
            capture.StartRecording();

            _micWavPath = wavPath;
            _micCapture = capture;
            _micWriter = writer;
            _micDataAvailableHandler = dataAvailableHandler;
            started = true;
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning(
                "recording.audio-start",
                $"Microphone audio capture did not start: {ex.Message}",
                ex);
            SoundLost?.Invoke(MicrophoneSoundLost);
        }
        finally
        {
            if (!started)
            {
                if (capture is not null && dataAvailableHandler is not null)
                {
                    try { capture.DataAvailable -= dataAvailableHandler; } catch { }
                }

                try { writer?.Dispose(); } catch { }
                try { capture?.Dispose(); } catch { }
                TryDeleteRecordingTempFile(wavPath, "failed microphone audio startup");
            }
        }
    }

    /// <summary>A device that is unplugged stops by itself, while the picture goes on.</summary>
    private void ReportIfUnexpected(StoppedEventArgs e, ref int failureLogged, string message)
    {
        if (!_cts.IsCancellationRequested)
            LogAudioWriteFailureOnce(ref failureLogged, message, e.Exception ?? new IOException("The audio device stopped."));
    }

    private void LogAudioWriteFailureOnce(ref int failureLogged, string message, Exception exception)
    {
        if (Interlocked.Exchange(ref failureLogged, 1) != 0)
            return;

        AppDiagnostics.LogWarning("recording.audio-write", message, exception);
        SoundLost?.Invoke(message);
    }

    /// <summary>Stops taking frames and sound until resumed. The result has no gap.</summary>
    public void SetPaused(bool paused) => _pause.Set(paused);

    /// <summary>Why the screen could not be read at all.</summary>
    private Exception? _captureFailure;

    private ScreenCapture.RecordingFrameCapturer? CreateFrameCapturer()
    {
        try { return ScreenCapture.CreateRecordingFrameCapturer(_region, _showCursor, _input, _nv12); }
        catch (Exception ex)
        {
            // It is not on the thread of the caller. The recording ends, and saving it reports this.
            _captureFailure = ex;
            return null;
        }
        finally { _captureReady.Set(); }
    }

    private void CaptureLoop()
    {
        using var screenPixels = new Native.PerMonitorDpiScope();
        var ct = _cts.Token;
        using var awake = Native.Kernel32.KeepAwake();
        using var frameCapturer = CreateFrameCapturer();
        if (frameCapturer is null)
            return;

        if (_initialCaptureDelayMs > 0)
        {
            try { Thread.Sleep(_initialCaptureDelayMs); }
            catch (ThreadInterruptedException) { return; }
        }

        // Windows otherwise wakes a waiting thread up to 16 ms late, which is a whole frame.
        _ = Native.Winmm.timeBeginPeriod(1);
        var encoding = new Thread(WriteFrames) { IsBackground = true, Name = "VideoEncoding" };
        encoding.Start();
        try
        {
            // A pause during the short warm-up is already over on this clock.
            long startTicks = Stopwatch.GetTimestamp() - _pause.TotalTicks;
            Interlocked.Exchange(ref _startTicks, startTicks);
            long frame = -1, sent = -1;
            while (!ct.IsCancellationRequested && _pause.GetActiveTime(startTicks).TotalMilliseconds < _maxDurationMs)
            {
                WaitUntil(startTicks, TimeSpan.FromSeconds((frame + 1) / (double)_fps), ct);
                if (_nv12)
                {
                    if (!frameCapturer.HasRoomForNv12)
                        HandOver(frameCapturer, wait: true, ct);
                    frame = GetFrameNumber(_pause.GetActiveTime(startTicks), frame, _fps);
                    try
                    {
                        if (frameCapturer.TakeNv12(frame, sent < 0 || IsDue(frame, sent, _fps), _firstFramePreview is null ? CapturePreviewFrame : null))
                            sent = frame;
                        Interlocked.Increment(ref _capturedFrameCount);
                    }
                    catch (Exception ex) when (ex is not OperationCanceledException)
                    {
                        Interlocked.Increment(ref _droppedFrameCount);
                    }

                    while (HandOver(frameCapturer, wait: false, ct)) { }
                    continue;
                }

                // An encoder that is behind holds on to the buffers, and frames are skipped until it has caught up.
                var pixels = _freeBuffers.Take(ct);
                frame = GetFrameNumber(_pause.GetActiveTime(startTicks), frame, _fps);
                try
                {
                    pixels = frameCapturer.CaptureToBuffer(pixels, _firstFramePreview is null ? CapturePreviewFrame : null);
                    if (_webcamOptions is not null && _webcamStart is { IsCompletedSuccessfully: true } webcamStart)
                        webcamStart.Result.DrawInto(pixels, _region.Width, _region.Height, _webcamOptions);
                }
                catch (Exception ex) when (ex is not OperationCanceledException)
                {
                    Interlocked.Increment(ref _droppedFrameCount);
                    _freeBuffers.Add(pixels, CancellationToken.None);
                    continue;
                }

                Interlocked.Increment(ref _capturedFrameCount);
                _frames.Add((pixels, frame), CancellationToken.None);
            }
        }
        catch (OperationCanceledException)
        {
            // Stopped while waiting for the encoder, or the system stopped sharing the screen.
        }
        finally
        {
            _recordedDuration = _pause.GetActiveTime(Interlocked.Read(ref _startTicks));
            while (_nv12 && HandOver(frameCapturer, wait: true, CancellationToken.None)) { }
            if (_nv12)
                TakeLostPicture(frameCapturer);
            _frames.CompleteAdding();
            encoding.Join();
            _ = Native.Winmm.timeEndPeriod(1);
        }
    }

    /// <summary>The graphics card can fail with the very last pictures too. The recording still ends with the newest.</summary>
    private void TakeLostPicture(ScreenCapture.RecordingFrameCapturer frameCapturer)
    {
        try
        {
            frameCapturer.TakeLostNv12();
            while (HandOver(frameCapturer, wait: true, CancellationToken.None)) { }
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("recording.last-picture", ex.Message, ex);
        }
    }

    /// <summary>Gives the encoder the oldest picture that was taken.</summary>
    /// <param name="wait">For the graphics card, and for an encoder that is behind.</param>
    /// <returns>False when there was none, or it was not ready.</returns>
    private bool HandOver(ScreenCapture.RecordingFrameCapturer frameCapturer, bool wait, CancellationToken ct)
    {
        byte[]? pixels;
        if (wait)
            pixels = _freeBuffers.Take(ct);
        else if (!_freeBuffers.TryTake(out pixels))
            return false;

        bool ready = frameCapturer.TryReadNv12(ref pixels, wait, out long frame);
        if (ready)
            _frames.Add((pixels, frame), CancellationToken.None);
        else
            _freeBuffers.Add(pixels, CancellationToken.None);
        return ready;
    }

    /// <summary>Feeds FFmpeg next to the capturing, so neither waits for the other.</summary>
    private void WriteFrames()
    {
        // What was sent. All of it is kept until something came out of the encoder, in case another one has to start
        // over; after that only the last picture, to compare with and to end on.
        var sent = new List<(byte[] Pixels, long Frame)>();
        TimedFrameWriter? writer = null;
        bool keepsAll = Encoder.OnCard;
        using var done = new ManualResetEventSlim();
        Thread? watch = null;
        try
        {
            while (true)
            {
                // Pictures may only come once some of the kept ones are given back, so this can't just wait for them.
                if (!_frames.TryTake(out var next, keepsAll ? 20 : Timeout.Infinite))
                {
                    if (_frames.IsCompleted)
                        break;
                    CheckEncoder();
                    continue;
                }

                if (sent.Count > 0 && !NeedsSending(next.Pixels, next.Frame, sent[^1].Pixels, sent[^1].Frame, _fps))
                {
                    GiveBack(next.Pixels);
                    continue;
                }

                Send(next.Pixels, next.Frame);
                CheckEncoder();
            }

            // The last picture stays until the recording stopped.
            long end = GetExpectedFrameCount(_recordedDuration, _fps) - 1;
            if (sent.Count > 0 && end > sent[^1].Frame)
                Send(sent[^1].Pixels, end);
            // Without a picture FFmpeg fails too, and the encoder has nothing to do with it.
            if (Encoder.OnCard && sent.Count > 0)
            {
                // A short recording can fit into the pipe before FFmpeg has even looked at it.
                try { _ffmpegStdin!.Close(); } catch (IOException) { }
                if (!EndedWell())
                    StartOver();
            }
        }
        catch (Exception ex) when (ex is IOException or ObjectDisposedException or InvalidOperationException or System.ComponentModel.Win32Exception)
        {
            // FFmpeg is gone, for example because the disk is full. Nothing more would be kept, so the recording stops.
            AppDiagnostics.LogWarning("recording.encoder-write", ex.Message, ex);
            try { _cts.Cancel(); } catch (ObjectDisposedException) { }
            // The pictures that are on their way still need somewhere to go.
            sent.ForEach(picture => _freeBuffers.Add(picture.Pixels));
            foreach (var (pixels, _) in _frames.GetConsumingEnumerable())
                _freeBuffers.Add(pixels);
        }
        finally
        {
            done.Set();
            watch?.Join();
        }

        void Send(byte[] pixels, long frame)
        {
            _sentAny = true;
            if (Encoder.OnCard && watch is null)
            {
                watch = new Thread(() => WatchCard(done)) { IsBackground = true, Name = "VideoCardWatch" };
                watch.Start();
            }

            sent.Add((pixels, frame));
            try { Write(pixels, frame); }
            catch (Exception ex) when (Encoder.OnCard && ex is IOException or ObjectDisposedException)
            {
                if (EndedWell() || !StartOver())
                    throw;
            }
        }

        bool EndedWell()
        {
            _busy = true;
            try { return _state.Ended.Task.Result; }
            finally { _busy = false; }
        }

        void Write(byte[] pixels, long frame)
        {
            writer ??= new TimedFrameWriter(_ffmpegStdin!, _region.Width, _region.Height, _fps, _nv12);
            _busy = true;
            try { writer.Write(pixels, TimeSpan.FromSeconds(frame / (double)_fps)); }
            finally { _busy = false; }
            Interlocked.Increment(ref _progress);
        }

        void CheckEncoder()
        {
            if (keepsAll && _state.Works.Task.IsCompleted)
            {
                if (_state.Works.Task.Result)
                    keepsAll = false;
                else
                    StartOver();
            }
            else if (_state.Opened && _freeBuffers.Count == 0)
            {
                keepsAll = false; // it most likely works, and new pictures matter more
            }

            if (keepsAll)
                return;
            foreach (var (pixels, _) in sent.SkipLast(1))
                GiveBack(pixels);
            sent.RemoveRange(0, Math.Max(0, sent.Count - 1));
        }

        bool StartOver()
        {
            // Without the first pictures only an empty file is worth replacing. The video then starts with the oldest one left.
            bool hasAll = keepsAll;
            keepsAll = false;
            if (!hasAll && HasPlayableVideo(_outputPath!))
                return false;
            if (!TryStartOver())
                return false;
            writer = null;
            foreach (var (pixels, frame) in sent)
                Write(pixels, frame);
            return true;
        }

        void GiveBack(byte[] pixels)
        {
            // The ones for the start are not needed any more.
            if (_extraBuffers > 0 && _state.Works.Task.IsCompleted)
                _extraBuffers--;
            else
                _freeBuffers.Add(pixels);
        }
    }

    /// <summary>
    /// FFmpeg repeats the last picture by itself until the next one, so one that is the same only costs time. It still
    /// gets one a few times a second, or a crash during a quiet moment would cost more of the recording.
    /// </summary>
    internal static bool NeedsSending(ReadOnlySpan<byte> pixels, long frame, ReadOnlySpan<byte> sent, long sentFrame, int fps)
        => IsDue(frame, sentFrame, fps) || !pixels.SequenceEqual(sent);

    private static bool IsDue(long frame, long sentFrame, int fps) => frame - sentFrame >= Math.Max(1, fps / 4);

    /// <summary>The frame that belongs to a moment. Every frame is used at most once.</summary>
    internal static long GetFrameNumber(TimeSpan recorded, long previous, int fps)
        => Math.Max(previous + 1, (long)(recorded.TotalSeconds * fps));

    private void WaitUntil(long startTicks, TimeSpan due, CancellationToken ct)
    {
        while (!ct.IsCancellationRequested)
        {
            _pause.WaitWhilePaused(ct);
            var remaining = due - _pause.GetActiveTime(startTicks);
            if (remaining <= TimeSpan.Zero)
                return;

            if (remaining.TotalMilliseconds > 2)
                Thread.Sleep((int)Math.Min(20, remaining.TotalMilliseconds - 1));
            else
                Thread.Yield();
        }
    }

    /// <summary>Stops recording and waits for FFmpeg to finish encoding.</summary>
    public string StopAndEncode(string outputPath)
    {
        _cts.Cancel();
        try { _delayedAudioStartThread?.Join(5_000); } catch { }
        StopAudioCapture();
        StopWebcam();

        if (_ffmpeg == null)
            throw new InvalidOperationException("Video encoder not initialized.");
        if (_captureFailure is { } failure)
        {
            Discard();
            throw new InvalidOperationException(failure.Message, failure);
        }

        // The last frames are still on their way to FFmpeg. It finishes the file once its input is closed.
        // It can still be replaced until then.
        bool written = WaitWhileWorking(() => _ffmpeg!, milliseconds => _captureThread?.Join(milliseconds) != false);
        try { _ffmpegStdin?.Close(); } catch { }

        bool finished = written && WaitWhileWorking(_ffmpeg, _ffmpeg.WaitForExit);
        if (!finished)
        {
            Abandon();
            try { _ffmpeg.Kill(entireProcessTree: true); } catch { }
            try { _ffmpeg.WaitForExit(2_000); } catch { }
            if (!_ffmpeg.HasExited || !HasPlayableVideo(outputPath))
                throw new TimeoutException($"Video encoding timed out. {_ffmpegStderr}");
        }

        try { _ffmpeg.WaitForExit(500); } catch { } // allow async stderr flush

        if (!finished || _ffmpeg.ExitCode != 0)
        {
            if (IsCardToBlame())
            {
                VideoEncoders.Finder.Forget();
                CardFailed = true;
            }

            // What was written until then can still be played.
            if (!HasPlayableVideo(outputPath))
                throw new InvalidOperationException($"Video encoding failed (exit code {_ffmpeg.ExitCode}). {_ffmpegStderr}");
            AppDiagnostics.LogWarning("recording.ended-early", $"FFmpeg exit={_ffmpeg.ExitCode}. {_ffmpegStderr}");
            EndedEarly = true;
        }

        if (!File.Exists(outputPath) || new FileInfo(outputPath).Length == 0)
            throw new InvalidOperationException($"Video encoding failed — no output file produced. {_ffmpegStderr}");

        // Mux audio if we captured any
        bool hasAudioTrack = MuxAudio(outputPath);
        if (!hasAudioTrack)
            FinishMp4(outputPath);
        if (!EndedEarly)
            ValidateAndRepairOutput(outputPath, hasAudioTrack);
        LogRecordingStats(outputPath);

        return outputPath;
    }

    private static bool HasPlayableVideo(string path)
        => HasNonEmptyFile(path) && FindFfmpeg() is { } ffmpeg &&
           TryGetMediaDurationSeconds(ffmpeg, path, out double seconds) && seconds > 0.1;

    /// <summary>
    /// While recording, an MP4 is written in pieces so a crash or power cut costs a few seconds and not all of it.
    /// Some players and editors only handle the usual layout, which joining the sound also makes.
    /// </summary>
    private void FinishMp4(string videoPath)
    {
        if (_format != Format.MP4 || FindFfmpeg() is not { } ffmpegPath)
            return;

        string tempOut = Path.Combine(Path.GetDirectoryName(videoPath)!, Path.GetFileNameWithoutExtension(videoPath) + "_finished.mp4");
        try
        {
            var result = RunProcessWithLimitedOutput(ffmpegPath, $"-y -i \"{videoPath}\" -map 0:v -c copy -movflags +faststart \"{tempOut}\"");
            if (!result.TimedOut && result.ExitCode == 0 && HasPlayableVideo(tempOut))
            {
                File.Move(tempOut, videoPath, overwrite: true);
                return;
            }

            AppDiagnostics.LogWarning("recording.finish-mp4", $"FFmpeg exit={result.ExitCode}. {result.StdErr}");
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("recording.finish-mp4", ex.Message, ex);
        }

        // The recording itself is complete and plays.
        TryDeleteRecordingTempFile(tempOut, "unfinished MP4");
    }

    private void StopAudioCapture()
    {
        StopCaptureAndWait(_micCapture);
        StopCaptureAndWait(_desktopCapture);
        DetachAudioDataHandlers();
        try { _micWriter?.Dispose(); _micWriter = null; } catch { }
        try { _desktopWriter?.Dispose(); _desktopWriter = null; } catch { }
        try { _micCapture?.Dispose(); _micCapture = null; } catch { }
        try { _desktopCapture?.Dispose(); _desktopCapture = null; } catch { }
    }

    private void DetachAudioDataHandlers()
    {
        if (_micCapture is not null && _micDataAvailableHandler is not null)
        {
            try { _micCapture.DataAvailable -= _micDataAvailableHandler; } catch { }
            _micDataAvailableHandler = null;
        }

        if (_desktopCapture is not null && _desktopDataAvailableHandler is not null)
        {
            try { _desktopCapture.DataAvailable -= _desktopDataAvailableHandler; } catch { }
            _desktopDataAvailableHandler = null;
        }
    }

    private void CapturePreviewFrame(Bitmap frame)
    {
        if (_firstFramePreview is not null)
            return;

        lock (_previewFrameLock)
        {
            if (_firstFramePreview is null)
            {
                _firstFramePreview = CaptureOutputService.PrepareBitmap(frame, MaxPreviewLongEdge);
            }
        }
    }

    private Size _outputSize;
    private bool _nv12; // the pictures already have the colors of the video

    private bool MuxAudio(string videoPath)
    {
        bool failed = false;
        var tempAudioFiles = new[] { _desktopWavPath, _micWavPath }
            .Where(static path => !string.IsNullOrWhiteSpace(path))
            .Cast<string>()
            .Distinct(StringComparer.OrdinalIgnoreCase)
            .ToArray();
        string? tempOut = null;

        try
        {
            // Determine which audio files exist
            var audioFiles = new List<string>();
            if (_desktopWavPath != null && HasMeaningfulAudio(_desktopWavPath))
                audioFiles.Add(_desktopWavPath);
            if (_micWavPath != null && HasMeaningfulAudio(_micWavPath))
                audioFiles.Add(_micWavPath);

            if (audioFiles.Count == 0)
                return false;

            var ffmpegPath = FindFfmpeg();
            if (ffmpegPath == null)
            {
                AppDiagnostics.LogWarning(
                    "recording.mux-audio",
                    $"Audio mux skipped for {Path.GetFileName(videoPath)} because FFmpeg was not found.");
                return false;
            }

            string dir = Path.GetDirectoryName(videoPath)!;
            string ext = Path.GetExtension(videoPath);
            tempOut = Path.Combine(dir, Path.GetFileNameWithoutExtension(videoPath) + "_muxed" + ext);
            string audioCodec = ext.Equals(".webm", StringComparison.OrdinalIgnoreCase) ? "libopus" : "aac";
            double targetDurationSeconds = GetCapturedVideoDurationSeconds();

            string args = BuildMuxArguments(videoPath, audioFiles, tempOut, audioCodec, targetDurationSeconds);
            var result = RunProcessWithLimitedOutput(ffmpegPath, args);

            if (!result.TimedOut && result.ExitCode == 0 && HasNonEmptyFile(tempOut))
            {
                File.Move(tempOut, videoPath, overwrite: true);
                return true;
            }
            else
            {
                // Mux failed — keep the original video without audio
                failed = true;
                AppDiagnostics.LogWarning(
                    "recording.mux-audio",
                    result.TimedOut
                        ? $"Audio mux timed out for {Path.GetFileName(videoPath)}."
                        : $"Audio mux failed for {Path.GetFileName(videoPath)}. FFmpeg exit={result.ExitCode}. {result.StdErr}");
                TryDeleteRecordingTempFile(tempOut, "failed mux output");
            }
        }
        catch (Exception ex)
        {
            // Mux failed — keep the original video without audio
            failed = true;
            AppDiagnostics.LogWarning("recording.mux-audio", ex.Message, ex);
            TryDeleteRecordingTempFile(tempOut, "mux exception output");
        }
        finally
        {
            // When the video could not take it in, for example on a full disk, these are the only copy of the sound.
            if (failed)
            {
                SoundLost?.Invoke(_desktopWavPath is not null ? DesktopSoundLost : MicrophoneSoundLost);
            }
            else
            {
                foreach (var f in tempAudioFiles)
                    TryDeleteRecordingTempFile(f, "audio capture");
            }
        }

        return false;
    }

    private static void StopCaptureAndWait(IWaveIn? capture, int timeoutMs = 5_000)
    {
        if (capture == null)
            return;

        using var stopped = new ManualResetEventSlim(false);
        EventHandler<StoppedEventArgs>? handler = (_, _) => stopped.Set();
        capture.RecordingStopped += handler;
        try
        {
            try { capture.StopRecording(); }
            catch { stopped.Set(); }

            try { stopped.Wait(timeoutMs); } catch { }
        }
        finally
        {
            try { capture.RecordingStopped -= handler; } catch { }
        }
    }

    private double GetCapturedVideoDurationSeconds()
    {
        double elapsedDuration = _recordedDuration.TotalSeconds;
        if (elapsedDuration > 0)
            return elapsedDuration;

        double frameDuration = _fps > 0 ? FrameCount / (double)_fps : 0d;
        return Math.Max(0.1d, frameDuration);
    }

    internal static string BuildMuxArguments(
        string videoPath,
        IReadOnlyList<string> audioFiles,
        string tempOut,
        string audioCodec,
        double targetDurationSeconds)
    {
        string duration = targetDurationSeconds.ToString("0.###", CultureInfo.InvariantCulture);
        string muxerArgs = Path.GetExtension(tempOut).Equals(".mp4", StringComparison.OrdinalIgnoreCase)
            ? " -movflags +faststart"
            : "";

        if (audioFiles.Count == 1)
        {
            return $"-y -i \"{videoPath}\" -i \"{audioFiles[0]}\" " +
                   $"-filter_complex \"[1:a]apad,atrim=0:{duration}[a]\" " +
                   $"-c:v copy -c:a {audioCodec} -map 0:v -map \"[a]\"{muxerArgs} \"{tempOut}\"";
        }

        return $"-y -i \"{videoPath}\" -i \"{audioFiles[0]}\" -i \"{audioFiles[1]}\" " +
               // Mixing halves both, so they are doubled again. Both last until the end, or the other would jump in volume.
               $"-filter_complex \"[1:a]apad[d];[2:a]apad[m];[d][m]amix=inputs=2:dropout_transition=0,volume=2,alimiter=limit=0.95:level=disabled,atrim=0:{duration}[a]\" " +
               $"-c:v copy -c:a {audioCodec} -map 0:v -map \"[a]\"{muxerArgs} \"{tempOut}\"";
    }

    internal static int GetExpectedFrameCount(TimeSpan elapsed, int fps)
    {
        int clampedFps = Math.Clamp(fps, 1, 240);
        if (elapsed <= TimeSpan.Zero)
            return 1;

        return Math.Max(1, (int)Math.Ceiling(elapsed.TotalSeconds * clampedFps));
    }

    internal static bool TryParseMediaDuration(string ffmpegOutput, out double durationSeconds)
    {
        durationSeconds = 0d;
        if (string.IsNullOrWhiteSpace(ffmpegOutput))
            return false;

        const string marker = "Duration:";
        int markerIndex = ffmpegOutput.IndexOf(marker, StringComparison.OrdinalIgnoreCase);
        if (markerIndex < 0)
            return false;

        int valueStart = markerIndex + marker.Length;
        int valueEnd = ffmpegOutput.IndexOf(',', valueStart);
        string raw = valueEnd > valueStart
            ? ffmpegOutput[valueStart..valueEnd]
            : ffmpegOutput[valueStart..];

        if (!TimeSpan.TryParse(raw.Trim(), CultureInfo.InvariantCulture, out var duration))
            return false;

        durationSeconds = duration.TotalSeconds;
        return durationSeconds > 0;
    }

    internal string BuildRepairArguments(string videoPath, string tempOut, double actualDurationSeconds, bool hasAudioTrack)
    {
        string expectedDuration = GetCapturedVideoDurationSeconds().ToString("0.###", CultureInfo.InvariantCulture);
        string padDuration = Math.Max(0d, GetCapturedVideoDurationSeconds() - actualDurationSeconds).ToString("0.###", CultureInfo.InvariantCulture);
        string videoCodec = GetRepairVideoCodecArguments(_format, _fps, _outputSize.IsEmpty ? _region.Size : _outputSize);
        string audioCodec = GetRepairAudioCodec(_format);

        if (!hasAudioTrack)
        {
            return $"-y -i \"{videoPath}\" -vf \"tpad=stop_mode=clone:stop_duration={padDuration},trim=duration={expectedDuration}\" {videoCodec} \"{tempOut}\"";
        }

        return $"-y -i \"{videoPath}\" " +
               $"-filter_complex \"[0:v]tpad=stop_mode=clone:stop_duration={padDuration},trim=duration={expectedDuration}[v];[0:a]apad,atrim=0:{expectedDuration}[a]\" " +
               $"-map \"[v]\" -map \"[a]\" {videoCodec} -c:a {audioCodec} \"{tempOut}\"";
    }

    private void Abandon()
    {
        lock (_ffmpegGate)
            _abandoned = true;
    }

    /// <summary>Cancels recording without saving.</summary>
    public void Discard()
    {
        Abandon();
        _cts.Cancel();
        try { _delayedAudioStartThread?.Join(3_000); } catch { }
        _captureThread?.Join(3000);
        StopAudioCapture();
        StopWebcam();
        try { _ffmpegStdin?.Close(); } catch { }
        try { _ffmpeg?.Kill(); } catch { }
        // FFmpeg keeps the unfinished video open until it has exited.
        try { _ffmpeg?.WaitForExit(2_000); } catch { }
        TryDeleteRecordingTempFile(_outputPath, "discarded video");
        TryDeleteRecordingTempFile(_micWavPath, "discarded mic audio");
        TryDeleteRecordingTempFile(_desktopWavPath, "discarded desktop audio");
    }

    private void StopWebcam()
    {
        var start = Interlocked.Exchange(ref _webcamStart, null);
        if (start is null)
            return;

        // Release the camera once it has finished starting (or failed to).
        _ = start.ContinueWith(async t =>
        {
            if (t.IsCompletedSuccessfully)
                await t.Result.DisposeAsync();
        }, TaskScheduler.Default);
    }

    public void Dispose()
    {
        if (_disposed) return;
        _disposed = true;
        Abandon();
        _cts.Cancel();
        try { _delayedAudioStartThread?.Join(3_000); } catch { }
        JoinThreadIfNotCurrent(_captureThread, 3_000);
        StopAudioCapture();
        StopWebcam();
        TryDeleteRecordingTempFile(_micWavPath, "disposed mic audio");
        TryDeleteRecordingTempFile(_desktopWavPath, "disposed desktop audio");
        try { _ffmpegStdin?.Dispose(); } catch { }
        try
        {
            if (_ffmpeg is { HasExited: false })
                _ffmpeg.Kill(entireProcessTree: true);
        }
        catch { }
        try { _ffmpeg?.Dispose(); } catch { }
        lock (_previewFrameLock)
        {
            _firstFramePreview?.Dispose();
            _firstFramePreview = null;
        }
        _cts.Dispose();
    }

    private static void JoinThreadIfNotCurrent(Thread? thread, int timeoutMs)
    {
        if (thread is null || !thread.IsAlive || ReferenceEquals(thread, Thread.CurrentThread))
            return;

        try { thread.Join(timeoutMs); } catch { }
    }

    private static bool HasMeaningfulAudio(string path)
    {
        try { return File.Exists(path) && new FileInfo(path).Length > 44; }
        catch { return false; }
    }

    private static bool HasNonEmptyFile(string path)
    {
        try { return File.Exists(path) && new FileInfo(path).Length > 0; }
        catch { return false; }
    }

    private void ValidateAndRepairOutput(string outputPath, bool hasAudioTrack)
    {
        var ffmpegPath = FindFfmpeg();
        if (ffmpegPath == null)
            return;

        double expectedDuration = GetCapturedVideoDurationSeconds();
        if (expectedDuration <= 0.1d)
            return;

        if (!TryGetMediaDurationSeconds(ffmpegPath, outputPath, out double actualDuration))
            return;

        if (Math.Abs(actualDuration - expectedDuration) <= DurationValidationToleranceSeconds)
            return;

        AppDiagnostics.LogWarning(
            "recording.duration-mismatch",
            $"Expected about {expectedDuration:F3}s but encoded {actualDuration:F3}s for {Path.GetFileName(outputPath)}. Attempting repair.");

        string tempOut = Path.Combine(
            Path.GetDirectoryName(outputPath)!,
            Path.GetFileNameWithoutExtension(outputPath) + "_repaired" + Path.GetExtension(outputPath));

        try
        {
            string args = BuildRepairArguments(outputPath, tempOut, actualDuration, hasAudioTrack);
            var result = RunProcessWithLimitedOutput(ffmpegPath, args);

            if (result.TimedOut || result.ExitCode != 0 || !HasNonEmptyFile(tempOut))
            {
                AppDiagnostics.LogWarning(
                    "recording.duration-repair",
                    result.TimedOut
                        ? $"Repair timed out for {Path.GetFileName(outputPath)}."
                        : $"Repair failed for {Path.GetFileName(outputPath)}. FFmpeg exit={result.ExitCode}. {result.StdErr}");
                TryDeleteRecordingTempFile(tempOut, "failed repair output");
                return;
            }

            File.Delete(outputPath);
            File.Move(tempOut, outputPath);

            if (TryGetMediaDurationSeconds(ffmpegPath, outputPath, out double repairedDuration))
            {
                AppDiagnostics.LogInfo(
                    "recording.duration-repair",
                    $"Repaired {Path.GetFileName(outputPath)} from {actualDuration:F3}s to {repairedDuration:F3}s.");
            }
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError("recording.duration-repair", ex);
            TryDeleteRecordingTempFile(tempOut, "repair exception output");
        }
    }

    private static void TryDeleteRecordingTempFile(string? path, string context)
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
                "recording.temp-cleanup",
                $"Failed to delete {context} temporary file {Path.GetFileName(path)}: {ex.Message}",
                ex);
        }
    }

    internal static bool TryGetMediaDurationSeconds(string ffmpegPath, string mediaPath, out double durationSeconds)
    {
        durationSeconds = 0d;
        return DescribeMedia(ffmpegPath, mediaPath) is { } description && TryParseMediaDuration(description, out durationSeconds);
    }

    /// <summary>What FFmpeg says about a file: how long it is, and what is in it. Null when it can't say.</summary>
    internal static string? DescribeMedia(string ffmpegPath, string mediaPath)
    {
        try
        {
            // Without an output FFmpeg only describes the file, and calls that an error.
            var result = RunProcessWithLimitedOutput(ffmpegPath, $"-hide_banner -i \"{mediaPath}\"", timeoutMs: 30_000);
            return result.TimedOut ? null : result.StdErr;
        }
        catch
        {
            return null;
        }
    }

    /// <param name="size">Keeps the file from getting larger than recording it would have made it.</param>
    internal static string GetRepairVideoCodecArguments(Format format, int fps, Size size = default) => format switch
    {
        Format.WebM => VideoEncoders.Vp9.GetArguments(fps),
        Format.MKV => VideoEncoders.X264.GetArguments(fps) + LimitRate(size.Width, size.Height, fps),
        _ => $"{VideoEncoders.X264.GetArguments(fps)}{LimitRate(size.Width, size.Height, fps)} -movflags +faststart",
    };

    /// <summary>
    /// Windows and text stay far below this. A game or a film, where everything moves all the time, would otherwise
    /// become a gigabyte a minute, which many players can't even keep up with.
    /// </summary>
    internal static string LimitRate(int width, int height, int fps)
    {
        if (width < 1 || height < 1)
            return "";
        long rate = Math.Max(8_000_000, (long)(width * (double)height * Math.Max(1, fps) * 0.16));
        return string.Create(CultureInfo.InvariantCulture, $" -maxrate {rate} -bufsize {rate * 2}");
    }

    internal static string BuildVideoCodecArguments(Format format, int fps, int inputWidth, int inputHeight, int outputWidth, int outputHeight, bool scaleToOutput, bool nv12 = false, VideoEncoder? encoder = null)
    {
        encoder ??= format == Format.WebM ? VideoEncoders.Vp9 : VideoEncoders.X264;
        string filterArgs = BuildVideoFilterArguments(fps, inputWidth, inputHeight, outputWidth, outputHeight, scaleToOutput, nv12, encoder);
        string codec = encoder.GetArguments(fps, live: true, nv12 && format != Format.WebM);

        return format switch
        {
            Format.WebM => $"{codec}{filterArgs}",
            Format.MKV => $"{codec}{LimitRate(outputWidth, outputHeight, fps)}{filterArgs}",
            _ => $"{codec}{LimitRate(outputWidth, outputHeight, fps)}{filterArgs} -movflags +frag_keyframe+empty_moov+default_base_moof",
        };
    }

    private static string BuildVideoFilterArguments(int fps, int inputWidth, int inputHeight, int outputWidth, int outputHeight, bool scaleToOutput, bool nv12, VideoEncoder encoder)
    {
        var filters = new List<string>();
        int filteredWidth = inputWidth;
        int filteredHeight = inputHeight;

        if (scaleToOutput && outputWidth > 0 && outputHeight > 0)
        {
            filters.Add($"scale={outputWidth}:{outputHeight}:flags={HighQualityScaleFlags}");
            filteredWidth = outputWidth;
            filteredHeight = outputHeight;
        }

        if (filteredWidth % 2 != 0 || filteredHeight % 2 != 0)
            filters.Add("crop=floor(iw/2)*2:floor(ih/2)*2:0:0"); // these formats need even sides, and a black line would show

        filters.Add(nv12 ? ColorTags : string.Format(CultureInfo.InvariantCulture, ColorFilter, encoder.OnCard ? "nv12" : "yuv420p")); // first, or FFmpeg takes the colors for those of standard video and changes them
        filters.Add($"fps={fps}:start_time=0"); // repeats the picture where one was missed, after the slow steps
        return $" -vf \"{string.Join(",", filters)}\"";
    }

    internal static string GetRepairAudioCodec(Format format)
        => format == Format.WebM ? "libopus" : "aac";

    private void LogRecordingStats(string outputPath)
    {
        AppDiagnostics.LogInfo(
            "recording.stats",
            $"{Path.GetFileName(outputPath)} duration={GetCapturedVideoDurationSeconds():F3}s encodedFrames={FrameCount} capturedFrames={CapturedFrameCount} missedFrames={Math.Max(0, FrameCount - CapturedFrameCount)} droppedFrames={DroppedFrameCount} encoder={Encoder.Name}");
    }

    /// <summary>
    /// Waits for as long as FFmpeg is busy, because a long recording simply takes longer. Only gives up when it
    /// has done nothing at all for a while.
    /// </summary>
    internal static bool WaitWhileWorking(Process process, Func<int, bool> wait, int idleLimitMs = 30_000)
        => WaitWhileWorking(() => process, wait, idleLimitMs);

    private static bool WaitWhileWorking(Func<Process> getProcess, Func<int, bool> wait, int idleLimitMs = 30_000)
    {
        var used = TimeSpan.MinValue;
        long idleSince = Stopwatch.GetTimestamp();
        while (!wait(250))
        {
            TimeSpan now;
            try { now = getProcess().TotalProcessorTime; }
            catch (InvalidOperationException) { now = used; } // it has just exited

            if (now != used)
                (used, idleSince) = (now, Stopwatch.GetTimestamp());
            else if (Stopwatch.GetElapsedTime(idleSince).TotalMilliseconds >= idleLimitMs)
                return false;
        }

        return true;
    }

    internal static ProcessCaptureResult RunProcessWithLimitedOutput(string fileName, string arguments, int? timeoutMs = null, bool captureStdOut = false)
    {
        using var errorMode = WindowsErrorModeScope.SuppressSystemDialogs();
        using var proc = new Process
        {
            StartInfo = new ProcessStartInfo
            {
                FileName = fileName,
                Arguments = arguments,
                UseShellExecute = false,
                CreateNoWindow = true,
                RedirectStandardOutput = captureStdOut,
                RedirectStandardError = true,
            }
        };

        var stdout = captureStdOut ? new LimitedTextBuffer(32_768) : null;
        var stderr = new LimitedTextBuffer(32_768);
        if (captureStdOut)
        {
            proc.OutputDataReceived += (_, e) =>
            {
                if (!string.IsNullOrWhiteSpace(e.Data))
                    stdout?.AppendLine(e.Data);
            };
        }

        proc.ErrorDataReceived += (_, e) =>
        {
            if (!string.IsNullOrWhiteSpace(e.Data))
                stderr.AppendLine(e.Data);
        };

        proc.Start();
        if (captureStdOut)
            proc.BeginOutputReadLine();
        proc.BeginErrorReadLine();

        if (!(timeoutMs is { } limit ? proc.WaitForExit(limit) : WaitWhileWorking(proc, proc.WaitForExit)))
        {
            try { proc.Kill(entireProcessTree: true); } catch { }
            try { proc.WaitForExit(2_000); } catch { }
            return new ProcessCaptureResult(-1, stdout?.ToString() ?? "", stderr.ToString(), TimedOut: true);
        }

        proc.WaitForExit(); // it has ended: only without a limit does this wait for the last of what it said
        return new ProcessCaptureResult(proc.ExitCode, stdout?.ToString() ?? "", stderr.ToString(), TimedOut: false);
    }

    internal sealed record ProcessCaptureResult(int ExitCode, string StdOut, string StdErr, bool TimedOut);
}
