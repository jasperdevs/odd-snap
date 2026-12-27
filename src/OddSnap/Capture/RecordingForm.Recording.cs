using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Text;
using System.IO;
using System.Windows.Forms;
using OddSnap.Native;
using OddSnap.Helpers;
using OddSnap.Services;

namespace OddSnap.Capture;

public sealed partial class RecordingForm
{
    private const string VideoPreviewSeekOffset = "0.40";
    private IDisposable? _desktopAudioSoundSuppression;

    private static readonly List<Task> Unfinished = [];
    private TaskCompletionSource? _finished;

    /// <summary>Done when no recording is running or still being saved. One can start while the last is still being saved.</summary>
    public static Task Finished
    {
        get
        {
            lock (Unfinished)
            {
                Unfinished.RemoveAll(recording => recording.IsCompleted);
                return Task.WhenAll(Unfinished);
            }
        }
    }

    /// <summary>Raised on any thread when a recording goes on without its sound. The text says which.</summary>
    public event Action<string>? SoundLost;

    /// <summary>Raised before <see cref="RecordingCompleted"/> when the end of the recording could not be kept.</summary>
    public event Action<bool>? RecordingEndedEarly;

    // ─── Recording lifecycle ──────────────────────────────────────────

    private void StartRecording()
    {
        if (_state is State.Recording or State.Encoding)
            return;

        var startStarted = PerformanceTrace.Timestamp();
        EndCountdown();
        // Esc belongs to the app being recorded from here on. It used to throw the recording away.
        _escapeHook?.Dispose();
        _escapeHook = null;
        _recordingStopRequested = 0;
        var screenRegion = ScreenSelection;

        if (ShowClicks || ShownKeys is not null)
            _inputOverlay = new RecordingInputOverlay(ShowClicks, ShownKeys);

        if (_format == Models.RecordingFormat.GIF)
        {
            _recorder = new GifRecorder(screenRegion, _fps, _maxDuration, _showCursor, _inputOverlay) { Trim = Trim };
        }
        else
        {
            var vfmt = _format switch
            {
                Models.RecordingFormat.WebM => VideoRecorder.Format.WebM,
                Models.RecordingFormat.MKV => VideoRecorder.Format.MKV,
                _ => VideoRecorder.Format.MP4
            };
            _videoRecorder = new VideoRecorder(screenRegion, vfmt, _fps, VideoRecorder.MaxDurationSeconds, _maxHeight,
                _showCursor, _recordMic, _micDeviceId, _recordDesktop, _desktopDeviceId, _webcam, _inputOverlay, Encoder);
            _videoRecorder.SoundLost += message => SoundLost?.Invoke(message);
        }
        _state = State.Recording;
        LeaveSelection();
        ShowControlBar(
            GetRecordingStatus(),
            [
                new CaptureBarButton("stopSquare", "Stop", null, Primary: true, StopRecording, Labeled: false),
                PauseButton,
                new CaptureBarButton("trash", "Discard", null, Primary: false, DiscardRecording, Labeled: false)
            ],
            UiChrome.RecordingRed);
        _windowBehind.GiveMouseBack(this);
        _windowBehind.GiveFocusBack();

        Current = this;
        _finished = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
        lock (Unfinished)
        {
            Unfinished.RemoveAll(recording => recording.IsCompleted);
            Unfinished.Add(_finished.Task);
        }

        _desktopAudioSoundSuppression = _recordDesktop ? SoundService.SuppressPlayback() : null;
        try
        {
            if (Path.GetDirectoryName(_savePath) is { Length: > 0 } saveDirectory)
                Directory.CreateDirectory(saveDirectory);
            SoundService.PlayRecordStartSound();
            _recorder?.Start(RecordingWarmupDelayMs);
            _videoRecorder?.Start(_savePath, RecordingWarmupDelayMs);
        }
        catch (Exception ex)
        {
            _desktopAudioSoundSuppression?.Dispose();
            _desktopAudioSoundSuppression = null;
            _recorder?.Dispose();
            _recorder = null;
            _videoRecorder?.Dispose();
            _videoRecorder = null;
            RecordingFailed?.Invoke(ex);
            MarkFinished();
            Close();
            return;
        }

        _tickTimer = new System.Windows.Forms.Timer { Interval = 200 };
        _tickTimer.Tick += (_, _) =>
        {
            if ((_recorder != null && !_recorder.IsRecording) || (_videoRecorder != null && !_videoRecorder.IsRecording))
            {
                StopRecording();
                return;
            }
            _controlBar?.SetStatus(GetRecordingStatus());
        };
        _tickTimer.Start();
        _controlBar?.SetStatus(GetRecordingStatus());
        Invalidate(_selection);
        PerformanceTrace.LogElapsed(
            "perf.recording.start",
            startStarted,
            $"{screenRegion.Width}x{screenRegion.Height} format={_format} fps={_fps}");
    }

    private void StopRecording()
    {
        if (_state != State.Recording) return;
        if (_recorder == null && _videoRecorder == null) return;
        if (Interlocked.Exchange(ref _recordingStopRequested, 1) != 0) return;
        _state = State.Encoding;
        _tickTimer?.Stop();

        var gifRec = _recorder; _recorder = null;
        var vidRec = _videoRecorder; _videoRecorder = null;
        Close();

        // Finalize the recording in the background after the UI closes.
        ThreadPool.QueueUserWorkItem(_ =>
        {
            var stopStarted = PerformanceTrace.Timestamp();
            Bitmap? firstFrame = gifRec?.GetFirstFrame();
            try
            {
                TryNotifyEncodingStarted();
                gifRec?.StopAndEncode(_savePath);
                if (vidRec is not null)
                {
                    vidRec.StopAndEncode(_savePath);
                    TrimFinishedVideo();
                }
                _desktopAudioSoundSuppression?.Dispose();
                _desktopAudioSoundSuppression = null;
                SoundService.PlayRecordStopSound();
                if (Trim.Start > 0 && TryCreateToastPreviewFrame(_savePath) is { } trimmedFrame)
                {
                    // The first recorded frame may have been cut off.
                    firstFrame?.Dispose();
                    firstFrame = trimmedFrame;
                }
                firstFrame ??= vidRec?.GetFirstFrame();
                firstFrame ??= TryCreateToastPreviewFrame(_savePath);
                if (vidRec?.EndedEarly == true)
                    RecordingEndedEarly?.Invoke(vidRec.CardFailed);
                RecordingCompleted?.Invoke(_savePath, firstFrame);
                PerformanceTrace.LogElapsed(
                    "perf.recording.stop",
                    stopStarted,
                    $"{Path.GetFileName(_savePath)}");
            }
            catch (Exception ex)
            {
                firstFrame?.Dispose();
                TryDeleteZeroByteRecordingOutput(_savePath);

                RecordingFailed?.Invoke(ex);
                PerformanceTrace.LogElapsed(
                    "perf.recording.stop",
                    stopStarted,
                    $"failed {Path.GetFileName(_savePath)}");
            }
            finally
            {
                _desktopAudioSoundSuppression?.Dispose();
                _desktopAudioSoundSuppression = null;
                gifRec?.Dispose();
                vidRec?.Dispose();
                MarkFinished();
            }
        });
    }

    private void TrimFinishedVideo()
    {
        if (Trim is { Start: <= 0, End: <= 0 })
            return;

        try
        {
            if (RecordingTrimmer.GetDuration(_savePath) is { } duration &&
                RecordingTrimmer.GetAutomaticRange(duration, Trim.Start, Trim.End) is { } kept)
                RecordingTrimmer.Trim(_savePath, _savePath, kept.Start, kept.Length);
        }
        catch (Exception ex)
        {
            // The whole recording is better than none.
            AppDiagnostics.LogWarning("recording.trim", ex.Message, ex);
        }
    }

    private void TryNotifyEncodingStarted()
    {
        try
        {
            EncodingStarted?.Invoke();
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("recording.encoding-started-notify", ex.Message, ex);
        }
    }

    private void DiscardRecording()
    {
        if (_state == State.Recording && Interlocked.Exchange(ref _recordingStopRequested, 1) != 0)
            return;

        _tickTimer?.Stop();
        if (_recorder != null) { _recorder.Discard(); _recorder.Dispose(); _recorder = null; }
        if (_videoRecorder != null) { _videoRecorder.Discard(); _videoRecorder.Dispose(); _videoRecorder = null; }
        _desktopAudioSoundSuppression?.Dispose();
        _desktopAudioSoundSuppression = null;
        RecordingCancelled?.Invoke();
        MarkFinished();
        Close();
    }

    private void MarkFinished() => _finished?.TrySetResult();

    private void TransitionToRecordingSurface(Rectangle screenRegion)
    {
        // Hide the style flip into transparent mode so the user does not see
        // the fullscreen surface blink before the recording chrome repaints.
        // The darkness around the area is ready before the picture goes, so the screen does not get light in between.
        _surroundings ??= new RecordingSurroundings(screenRegion);
        Visible = false;
        _surroundings.Appear();
        _selectionAdorner?.Hide();
        Opacity = 1;

        // The selection screenshot is only needed before recording starts.
        _backgroundBlit.Dispose();
        _screenshot?.Dispose();
        _screenshot = null;

        BackColor = TransKey;
        TransparencyKey = TransKey;
        ShowRecordingBorder(screenRegion);
        Invalidate();
        Visible = true;
        _surroundings.StayBelow(Handle);
    }

    private void ShowRecordingBorder(Rectangle screenRegion)
    {
        if (screenRegion.Width <= 0 || screenRegion.Height <= 0)
            return;

        _recordingBorder ??= new RecordingBorder(screenRegion, UiChrome.RecordingRed);
        _recordingBorder.Show(this);
    }

    /// <summary>One bar for resizing the area, the countdown and the recording, so it stays where it was dragged.</summary>
    private void ShowControlBar(string status, CaptureBarButton[] buttons, Color? indicator)
    {
        if (_controlBar is null)
            _controlBar = new CaptureControlBar(ScreenSelection, status, buttons, indicator);
        else
            _controlBar.SetContent(status, buttons, indicator);
        if (!_controlBar.Visible)
            _controlBar.Show(this);
    }

    private CaptureBarButton PauseButton => new("pause", "Pause", null, Primary: false, TogglePause, Labeled: false);
    private CaptureBarButton ResumeButton => new("play", "Resume", null, Primary: false, TogglePause, Labeled: false);

    public bool IsPaused => _recorder?.IsPaused ?? _videoRecorder?.IsPaused ?? false;

    private void TogglePause()
    {
        if (_state != State.Recording)
            return;

        bool pause = !IsPaused;
        _recorder?.SetPaused(pause);
        _videoRecorder?.SetPaused(pause);
        _controlBar?.SetButton(1, pause ? ResumeButton : PauseButton, pause ? UiChrome.SurfaceTextMuted : UiChrome.RecordingRed);
        _controlBar?.SetStatus(GetRecordingStatus());
    }

    /// <summary>External pause or resume (called from tray menu).</summary>
    public void RequestTogglePause()
    {
        if (_state == State.Recording)
            BeginInvoke(new Action(TogglePause));
    }

    /// <summary>External stop (called from tray menu).</summary>
    public void RequestStop()
    {
        if (_state == State.Recording)
            BeginInvoke(new Action(StopRecording));
    }

    private static Bitmap? TryCreateToastPreviewFrame(string path)
    {
        try
        {
            var ext = Path.GetExtension(path);
            if (ext.Equals(".gif", StringComparison.OrdinalIgnoreCase))
            {
                using var image = Image.FromFile(path);
                return new Bitmap(image);
            }

            var ffmpeg = VideoRecorder.FindFfmpeg();
            if (ffmpeg == null)
                return null;

            var tempPath = Path.Combine(Path.GetTempPath(), $"oddsnap_media_preview_{Guid.NewGuid():N}.jpg");
            try
            {
                using var proc = System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo
                {
                    FileName = ffmpeg,
                    Arguments = $"-y -ss {VideoPreviewSeekOffset} -i \"{path}\" -vf \"scale=480:-1\" -frames:v 1 \"{tempPath}\"",
                    UseShellExecute = false,
                    CreateNoWindow = true,
                    RedirectStandardError = true
                });

                if (proc is null)
                    return null;

                if (!proc.WaitForExit(8000))
                {
                    TryKillRecordingPreviewProcess(proc);
                    return null;
                }

                try { proc.WaitForExit(500); } catch { }
                if (proc.ExitCode != 0 || !File.Exists(tempPath))
                    return null;

                using var frame = Image.FromFile(tempPath);
                return new Bitmap(frame);
            }
            finally
            {
                TryDeleteRecordingPreviewTempFile(tempPath);
            }
        }
        catch
        {
            return null;
        }
    }

    private static void TryKillRecordingPreviewProcess(System.Diagnostics.Process process)
    {
        try
        {
            if (!process.HasExited)
                process.Kill(entireProcessTree: true);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("recording.preview-process-timeout", $"Failed to stop timed-out recording preview process: {ex.Message}", ex);
        }

        try { process.WaitForExit(2000); } catch { }
    }

    private static void TryDeleteZeroByteRecordingOutput(string path)
    {
        try
        {
            // Don't leave a zero-byte / partial file if encoding failed early.
            if (File.Exists(path) && new FileInfo(path).Length == 0)
                File.Delete(path);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning(
                "recording.output-cleanup",
                $"Failed to delete failed recording output {Path.GetFileName(path)}: {ex.Message}",
                ex);
        }
    }

    private static void TryDeleteRecordingPreviewTempFile(string tempPath)
    {
        try
        {
            if (File.Exists(tempPath))
                File.Delete(tempPath);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning(
                "recording.preview-temp-cleanup",
                $"Failed to delete temporary recording preview file {Path.GetFileName(tempPath)}: {ex.Message}",
                ex);
        }
    }
}
