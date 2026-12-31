using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using NAudio.Wave;
using OddSnap.Capture;

namespace OddSnap.Services;

/// <summary>Sound going to a speaker or coming from a microphone. One per system.</summary>
internal interface ISoundStream : IDisposable
{
    /// <summary>Waits until the buffer is full.</summary>
    void Read(byte[] buffer);
    void Write(byte[] buffer, int count);

    /// <summary>Waits until everything was heard.</summary>
    void Drain();

    /// <summary>Forgets what was not heard yet.</summary>
    void Clear();
}

internal enum SoundSource { Speaker, Microphone, Desktop }

/// <summary>Lists audio devices and provides capture streams for recording.</summary>
public static class AudioService
{
    public sealed record AudioDevice(string Id, string Name, bool IsInput);

    internal static ISoundStream Open(SoundSource source, WaveFormat format, string? device = null)
        => OperatingSystem.IsMacOS() ? Platform.Mac.MacSound.Open(source, format, device) : new Platform.Linux.PulseSound(source, format, device);

    public static List<AudioDevice> GetMicrophones() => List(input: true);
    public static List<AudioDevice> GetDesktopAudioDevices() => List(input: false);

    private static List<AudioDevice> List(bool input)
    {
        try
        {
            return OperatingSystem.IsMacOS() ? Platform.Mac.MacSound.List(input) : Platform.Linux.PulseSound.List(input);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("audio.enumerate", ex.Message, ex);
            return [];
        }
    }

    // Asking for no device in particular gives the default one, also after it changes.
    public static string? GetDefaultMicrophoneId() => null;
    public static string? GetDefaultDesktopAudioId() => null;

    public static IWaveIn CaptureMicrophone(string? id) => new Recorder(SoundSource.Microphone, id);
    public static IWaveIn CaptureDesktop(string? id) => new Recorder(SoundSource.Desktop, id);
    public static IWavePlayer CreatePlayer() => new Player();

    private sealed class Recorder(SoundSource source, string? device) : IWaveIn
    {
        private Thread? _thread;
        private volatile bool _stop;

        public WaveFormat WaveFormat { get; set; } = new(48000, 16, 2);
        public event EventHandler<WaveInEventArgs>? DataAvailable;
        public event EventHandler<StoppedEventArgs>? RecordingStopped;

        public void StartRecording()
        {
            var stream = Open(source, WaveFormat, device);
            _thread = new Thread(() =>
            {
                Exception? problem = null;
                try
                {
                    using (stream)
                    {
                        var buffer = new byte[WaveFormat.AverageBytesPerSecond / 50 / WaveFormat.BlockAlign * WaveFormat.BlockAlign];
                        while (!_stop)
                        {
                            stream.Read(buffer);
                            DataAvailable?.Invoke(this, new WaveInEventArgs(buffer, buffer.Length));
                        }
                    }
                }
                catch (Exception ex)
                {
                    problem = ex;
                }

                RecordingStopped?.Invoke(this, new StoppedEventArgs(problem));
            })
            { IsBackground = true, Name = "Sound " + source };
            _thread.Start();
        }

        public void StopRecording()
        {
            _stop = true;
            if (_thread is not { IsAlive: true })
                RecordingStopped?.Invoke(this, new StoppedEventArgs());
        }

        public void Dispose()
        {
            _stop = true;
            _thread?.Join(1000);
        }
    }

    private sealed class Player : IWavePlayer
    {
        private readonly AutoResetEvent _changed = new(false);
        private IWaveProvider? _source;
        private Thread? _thread;
        private volatile bool _closed;
        private volatile PlaybackState _state = PlaybackState.Stopped;

        public float Volume { get; set; } = 1;
        public PlaybackState PlaybackState => _state;
        public WaveFormat OutputWaveFormat => _source!.WaveFormat;
        public event EventHandler<StoppedEventArgs>? PlaybackStopped;

        public void Init(IWaveProvider waveProvider) => _source = waveProvider;

        public void Play()
        {
            _state = PlaybackState.Playing;
            if (_thread is null)
            {
                var stream = Open(SoundSource.Speaker, OutputWaveFormat);
                _thread = new Thread(() => Run(stream)) { IsBackground = true, Name = "Sound playback" };
                _thread.Start();
            }

            _changed.Set();
        }

        public void Pause() => _state = PlaybackState.Paused;
        public void Stop() => _state = PlaybackState.Stopped;

        private void Run(ISoundStream stream)
        {
            Exception? problem = null;
            try
            {
                using (stream)
                {
                    var buffer = new byte[OutputWaveFormat.AverageBytesPerSecond / 25 / OutputWaveFormat.BlockAlign * OutputWaveFormat.BlockAlign];
                    while (!_closed)
                    {
                        if (_state != PlaybackState.Playing)
                        {
                            stream.Clear();
                            _changed.WaitOne(200);
                            continue;
                        }

                        int read = _source!.Read(buffer, 0, buffer.Length);
                        if (read > 0)
                            stream.Write(buffer, read);
                        else
                            _state = PlaybackState.Stopped;
                    }
                }
            }
            catch (Exception ex)
            {
                problem = ex;
            }

            _state = PlaybackState.Stopped;
            PlaybackStopped?.Invoke(this, new StoppedEventArgs(problem));
        }

        public void Dispose()
        {
            _closed = true;
            _changed.Set();
            _thread?.Join(1000);
        }
    }
}

public static partial class SoundService
{
    /// <summary>
    /// Decodes an audio file into a short 16-bit PCM WAV that the sound player can play. Throws when the file cannot be read.
    /// </summary>
    public static byte[] LoadSoundFile(string path)
    {
        if (VideoRecorder.FindFfmpeg() is { } ffmpeg)
        {
            var output = Path.Combine(Path.GetTempPath(), $"oddsnap-sound-{Guid.NewGuid():N}.wav");
            try
            {
                var result = ProcessRunner.RunAsync(ffmpeg,
                    ["-hide_banner", "-loglevel", "error", "-nostdin", "-y", "-i", path, "-t", MaxCustomSoundLength.TotalSeconds.ToString("0"), "-ar", SampleRate.ToString(), "-ac", "2", "-c:a", "pcm_s16le", output],
                    CancellationToken.None).GetAwaiter().GetResult();
                if (result.ExitCode != 0 || new FileInfo(output) is not { Exists: true, Length: > 100 })
                    throw new InvalidDataException(ProcessRunner.GetFailureMessage(result, "The audio file has no sound."));
                return File.ReadAllBytes(output);
            }
            finally
            {
                File.Delete(output);
            }
        }

        // Without FFmpeg, only what needs no decoding.
        using var reader = new WaveFileReader(path);
        if (reader.WaveFormat is not { Encoding: WaveFormatEncoding.Pcm, BitsPerSample: 16 })
            throw new InvalidDataException("This audio file needs FFmpeg to be read.");
        int length = (int)Math.Min(reader.Length, (long)(MaxCustomSoundLength.TotalSeconds * reader.WaveFormat.AverageBytesPerSecond));
        length -= length % reader.WaveFormat.BlockAlign;
        if (length == 0)
            throw new InvalidDataException("The audio file has no sound.");
        var sound = new byte[length];
        reader.ReadExactly(sound);
        using var wav = new MemoryStream();
        using (var writer = new WaveFileWriter(wav, reader.WaveFormat))
            writer.Write(sound, 0, sound.Length);
        return wav.ToArray();
    }

    /// <summary>Plays the sound to its end, or until the next one is waiting and enough of it was heard.</summary>
    private static void Play(byte[] wav, Func<bool> nextIsWaiting)
    {
        using var reader = new WaveFileReader(new MemoryStream(wav));
        using var stream = AudioService.Open(SoundSource.Speaker, reader.WaveFormat);
        var buffer = new byte[reader.WaveFormat.BlockAlign * 2048];
        var playing = Stopwatch.StartNew();
        bool Enough() => Queue.MustStop || playing.Elapsed > HeardEnough && nextIsWaiting();
        for (int read; !Enough() && (read = reader.Read(buffer, 0, buffer.Length)) > 0;)
            stream.Write(buffer, read);
        while (!Enough() && playing.Elapsed < reader.TotalTime)
            Thread.Sleep(10);
        if (Enough())
            stream.Clear();
        else
            stream.Drain();
    }
}
