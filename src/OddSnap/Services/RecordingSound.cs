using System.Diagnostics;
using System.IO;
using NAudio.Wave;
using OddSnap.Capture;

namespace OddSnap.Services;

/// <summary>Plays the sound of a recording along with a preview that jumps over cuts.</summary>
internal sealed class RecordingSound(string recording, string folder, bool hasSound) : IDisposable
{
    /// <summary>More than this apart is audible as an echo of the picture.</summary>
    private static readonly TimeSpan MaxDrift = TimeSpan.FromSeconds(0.25);

    private readonly string _file = Path.Combine(folder, "sound.wav");
    private WaveFileReader? _reader;
    private IWavePlayer? _output;
    private volatile bool _ready;
    private bool _broken;
    private CancellationTokenSource? _stopMaking;
    private Task _making = Task.CompletedTask;

    /// <summary>Copies the sound to a file that can be played from anywhere. Until it is there, the preview is silent.</summary>
    public void Prepare(CancellationToken cancellation)
    {
        if (_ready || !_making.IsCompleted || !hasSound || VideoRecorder.FindFfmpeg() is not { } ffmpeg)
            return;

        var stopMaking = _stopMaking = CancellationTokenSource.CreateLinkedTokenSource(cancellation);
        _making = Task.Run(async () =>
        {
            try
            {
                using var process = Process.Start(new ProcessStartInfo(ffmpeg, $"-hide_banner -loglevel error -nostdin -y -i \"{recording}\" -map 0:a:0 -ac 2 -ar 44100 -c:a pcm_s16le \"{_file}\"") { UseShellExecute = false, CreateNoWindow = true });
                if (process is null)
                    return;
                using var stop = stopMaking.Token.Register(() =>
                {
                    try { process.Kill(); }
                    catch (InvalidOperationException) { } // it just ended
                });
                await process.WaitForExitAsync(CancellationToken.None).ConfigureAwait(false);
                _ready = process.ExitCode == 0 && !stopMaking.IsCancellationRequested;
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogWarning("recording-editor.sound", ex.Message, ex);
            }
        }, CancellationToken.None);
    }

    internal Task Making => _making;

    /// <summary>Lets go of the recording. When the file was not finished, <see cref="Prepare"/> starts again.</summary>
    public Task StopPreparing()
    {
        _stopMaking?.Cancel();
        return _making;
    }

    /// <summary>Call again and again while playing.</summary>
    public void Follow(TimeSpan time, bool play)
    {
        if (!_ready || _broken)
            return;

        try
        {
            if (!play)
            {
                _output?.Pause();
                return;
            }

            if (_output is null)
            {
                _reader = new WaveFileReader(_file);
                _output = AudioService.CreatePlayer();
                _output.Init(_reader);
            }

            if (time >= _reader!.TotalTime)
                return;
            if (_output.PlaybackState != PlaybackState.Playing || (_reader.CurrentTime - time).Duration() > MaxDrift)
            {
                _output.Stop();
                _reader.CurrentTime = time;
                _output.Play();
            }
        }
        catch (Exception ex)
        {
            // No speakers, for example. The picture still plays.
            _broken = true;
            AppDiagnostics.LogWarning("recording-editor.play-sound", ex.Message, ex);
        }
    }

    public void Stop()
    {
        if (!_broken)
            _output?.Pause();
    }

    public void Dispose()
    {
        _output?.Dispose();
        _reader?.Dispose();
    }
}
