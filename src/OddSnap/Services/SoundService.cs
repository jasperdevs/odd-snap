using System.IO;
using System.Media;
using System.Collections.Concurrent;
using NAudio.Wave;
using NAudio.Wave.SampleProviders;
using OddSnap.Models;

namespace OddSnap.Services;

public static class SoundService
{
    private const int MaxQueuedSounds = 8;
    private const int SampleRate = 44_100;
    private static byte[]? _captureWav;
    private static byte[]? _colorWav;
    private static byte[]? _textWav;
    private static byte[]? _scanWav;
    private static byte[]? _recordStartWav;
    private static byte[]? _recordStopWav;
    private static byte[]? _uploadStartWav;
    private static byte[]? _uploadDoneWav;
    private static byte[]? _errorWav;
    private static readonly object PlaybackGate = new();
    private static BlockingCollection<byte[]>? _playbackQueue;
    private static Thread? _playbackThread;
    private static int _suppressionDepth;
    private static bool _shutdownRequested;

    public static bool Muted { get; set; }
    internal static bool IsPlaybackSuppressed => Muted || Volatile.Read(ref _suppressionDepth) > 0;

    private static SoundPack _currentPack = SoundPack.Default;
    public static void SetPack(SoundPack pack) { _currentPack = Enum.IsDefined(pack) ? pack : SoundPack.Default; ClearCache(); }
    public static SoundPack CurrentPack => _currentPack;

    /// <summary>Longest custom sound that is played; longer files are cut off.</summary>
    public static readonly TimeSpan MaxCustomSoundLength = TimeSpan.FromSeconds(5);
    private static byte[]? _customCaptureWav;

    /// <summary>Loads the audio file the Custom pack plays for captures.</summary>
    public static void SetCustomCaptureSound(string? path)
    {
        if (string.IsNullOrWhiteSpace(path))
        {
            Volatile.Write(ref _customCaptureWav, null);
            return;
        }

        // Decode off the UI thread; the pack's sound plays until the file is ready.
        _ = Task.Run(() =>
        {
            try { Volatile.Write(ref _customCaptureWav, LoadSoundFile(path)); }
            catch (Exception ex)
            {
                Volatile.Write(ref _customCaptureWav, null);
                AppDiagnostics.LogWarning("sound.custom-capture", $"Could not load the custom capture sound {path}.", ex);
            }
        });
    }

    /// <summary>
    /// Decodes an audio file (WAV, MP3, M4A, WMA, FLAC...) into a short 16-bit PCM WAV that
    /// the sound player can play. Throws when the file cannot be read.
    /// </summary>
    public static byte[] LoadSoundFile(string path)
    {
        using var reader = new MediaFoundationReader(path);
        int channels = Math.Clamp(reader.WaveFormat.Channels, 1, 2);
        using var resampler = new MediaFoundationResampler(reader, new WaveFormat(SampleRate, 16, channels)) { ResamplerQuality = 60 };
        var clipped = resampler.ToSampleProvider().Take(MaxCustomSoundLength);
        using var output = new MemoryStream();
        WaveFileWriter.WriteWavFileToStream(output, clipped.ToWaveProvider16());
        if (output.Length <= 44)
            throw new InvalidDataException("The audio file has no sound.");
        return output.ToArray();
    }

    // The default tones: volume, and how much of the brighter overtones is heard.
    private const double ToneVolume = 0.28, ToneBrightness = 0.45;

    /// <summary>Default and Custom use the tones below; every other pack has its own instrument.</summary>
    private static byte[] Generate(SoundEvent sound, Func<byte[]> defaultTone)
        => _currentPack is SoundPack.Default or SoundPack.Custom ? defaultTone() : SoundPackSynth.Render(_currentPack, sound);

    private static void ClearCache()
    {
        _captureWav = _colorWav = _textWav = _scanWav = null;
        _recordStartWav = _recordStopWav = _uploadStartWav = _uploadDoneWav = _errorWav = null;
    }

    public static void PlayCaptureSound()
    {
        if (IsPlaybackSuppressed) return;
        var custom = _currentPack == SoundPack.Custom ? Volatile.Read(ref _customCaptureWav) : null;
        PlayAsync(custom ?? (_captureWav ??= Generate(SoundEvent.Capture, GenerateTapCaptureWav)));
    }

    /// <summary>Plays a sound file once (settings preview). Returns false when it cannot be read.</summary>
    public static bool TryPreviewSoundFile(string path)
    {
        try
        {
            PlayAsync(LoadSoundFile(path));
            return true;
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("sound.preview", $"Could not play {path}.", ex);
            return false;
        }
    }
    public static void PlayColorSound() { if (!IsPlaybackSuppressed) PlayAsync(_colorWav ??= Generate(SoundEvent.Color, GenerateColorWav)); }
    public static void PlayTextSound() { if (!IsPlaybackSuppressed) PlayAsync(_textWav ??= Generate(SoundEvent.Text, GenerateTextWav)); }
    public static void PlayScanSound() { if (!IsPlaybackSuppressed) PlayAsync(_scanWav ??= Generate(SoundEvent.Scan, GenerateScanWav)); }
    public static void PlayRecordStartSound() { if (!IsPlaybackSuppressed) PlayAsync(_recordStartWav ??= Generate(SoundEvent.RecordStart, GenerateRecordStartWav)); }
    public static void PlayRecordStopSound() { if (!IsPlaybackSuppressed) PlayAsync(_recordStopWav ??= Generate(SoundEvent.RecordStop, GenerateRecordStopWav)); }
    public static void PlayUploadStartSound() { if (!IsPlaybackSuppressed) PlayAsync(_uploadStartWav ??= Generate(SoundEvent.UploadStart, GenerateUploadStartWav)); }
    public static void PlayUploadDoneSound() { if (!IsPlaybackSuppressed) PlayAsync(_uploadDoneWav ??= Generate(SoundEvent.UploadDone, GenerateUploadDoneWav)); }
    public static void PlayErrorSound() { if (!IsPlaybackSuppressed) PlayAsync(_errorWav ??= Generate(SoundEvent.Error, GenerateErrorWav)); }

    /// <summary>Every event sound for the current pack (used by tests).</summary>
    internal static IReadOnlyList<byte[]> GenerateAllEventSounds() =>
    [
        Generate(SoundEvent.Capture, GenerateTapCaptureWav), Generate(SoundEvent.Color, GenerateColorWav), Generate(SoundEvent.Text, GenerateTextWav), Generate(SoundEvent.Scan, GenerateScanWav),
        Generate(SoundEvent.RecordStart, GenerateRecordStartWav), Generate(SoundEvent.RecordStop, GenerateRecordStopWav), Generate(SoundEvent.UploadStart, GenerateUploadStartWav),
        Generate(SoundEvent.UploadDone, GenerateUploadDoneWav), Generate(SoundEvent.Error, GenerateErrorWav),
    ];

    public static IDisposable SuppressPlayback()
    {
        Interlocked.Increment(ref _suppressionDepth);
        return new PlaybackSuppressionHandle();
    }

    private static void PlayAsync(byte[] wav)
    {
        var queue = EnsurePlaybackWorker();
        if (queue is null || queue.IsAddingCompleted)
            return;

        try { queue.TryAdd(wav); }
        catch (InvalidOperationException) { }
    }

    private static BlockingCollection<byte[]>? EnsurePlaybackWorker()
    {
        lock (PlaybackGate)
        {
            if (_shutdownRequested)
                return null;

            if (_playbackQueue is not null && _playbackThread?.IsAlive == true)
                return _playbackQueue;

            _playbackQueue?.Dispose();
            _playbackQueue = new BlockingCollection<byte[]>(MaxQueuedSounds);
            var queue = _playbackQueue;
            _playbackThread = new Thread(() =>
            {
                foreach (var queuedWav in queue.GetConsumingEnumerable())
                {
                    try
                    {
                        using var ms = new MemoryStream(queuedWav);
                        using var player = new SoundPlayer(ms);
                        player.PlaySync();
                    }
                    catch (Exception ex)
                    {
                        AppDiagnostics.LogWarning("sound.playback", "Failed to play a queued OddSnap sound.", ex);
                    }
                }
            })
            {
                IsBackground = true,
                Name = "OddSnapSoundPlayback"
            };
            _playbackThread.Start();
            return queue;
        }
    }

    public static void Shutdown()
    {
        BlockingCollection<byte[]>? queue;
        Thread? thread;
        lock (PlaybackGate)
        {
            _shutdownRequested = true;
            queue = _playbackQueue;
            thread = _playbackThread;
            _playbackQueue = null;
            _playbackThread = null;
        }

        try { queue?.CompleteAdding(); } catch { }
        if (thread is not null && thread != Thread.CurrentThread)
        {
            try { thread.Join(750); } catch { }
        }

        try { queue?.Dispose(); } catch { }
    }

    // ── Helpers ───────────────────────────────────────────────────────────
    private static double SoftClip(double x)
        => Math.Tanh(x * 1.2) / Math.Tanh(1.2);

    private static double Env(double t, double attackMs, double decayRate)
    {
        double a = attackMs / 1000.0;
        double atk = t < a ? Math.Sin(Math.PI * 0.5 * t / a) : 1.0;
        return atk * Math.Exp(-t * decayRate);
    }

    // ── Capture: soft, warm tap ──────────────────────────────────────────
    private static byte[] GenerateTapCaptureWav()
    {
        const int durationMs = 90;
        int n = SampleRate * durationMs / 1000;

        using var ms = new MemoryStream();
        using var bw = new BinaryWriter(ms);
        WriteWavHeader(bw, n, SampleRate);

        var rng = new Random(42);
        for (int i = 0; i < n; i++)
        {
            double t = (double)i / SampleRate;

            // Gentle noise transient — very quiet, just adds a tiny "tick"
            double noise = (rng.NextDouble() * 2 - 1) * Math.Exp(-t * 400) * 0.06;

            // Warm fundamental with slow chirp settling
            double f0 = (720 + 20 * Math.Exp(-t * 80));
            double fund = Math.Sin(2 * Math.PI * f0 * t) * Env(t, 4, 32) * 0.30;

            // Soft harmonic
            double h2 = Math.Sin(2 * Math.PI * f0 * 2 * t) * Env(t, 4, 55) * (0.08 + ToneBrightness * 0.06);

            // Sub body
            double sub = Math.Sin(2 * Math.PI * 260 * t) * Env(t, 6, 25) * 0.12;

            double sample = SoftClip(noise + fund + h2 + sub) * ToneVolume;
            bw.Write((short)(Math.Clamp(sample, -1.0, 1.0) * short.MaxValue));
        }
        return ms.ToArray();
    }

    // ── Color pick: gentle bell dyad ─────────────────────────────────────
    private static byte[] GenerateColorWav()
    {
        const int durationMs = 120;
        int n = SampleRate * durationMs / 1000;

        using var ms = new MemoryStream();
        using var bw = new BinaryWriter(ms);
        WriteWavHeader(bw, n, SampleRate);

        for (int i = 0; i < n; i++)
        {
            double t = (double)i / SampleRate;

            // Perfect fifth: gentle, pure
            double f1 = 1050;
            double f2 = f1 * 1.5;

            double tone1 = Math.Sin(2 * Math.PI * f1 * t) * Env(t, 3, 28) * 0.30;
            double tone2 = Math.Sin(2 * Math.PI * f2 * t) * Env(t, 3, 35) * (0.16 + ToneBrightness * 0.04);
            // Faint bell overtone
            double bell = Math.Sin(2 * Math.PI * f1 * 3 * t) * Env(t, 2, 65) * 0.04;

            double sample = SoftClip(tone1 + tone2 + bell) * ToneVolume;
            bw.Write((short)(Math.Clamp(sample, -1.0, 1.0) * short.MaxValue));
        }
        return ms.ToArray();
    }

    // ── Text/OCR copy: quick soft chord ──────────────────────────────────
    private static byte[] GenerateTextWav()
    {
        const int durationMs = 90;
        int n = SampleRate * durationMs / 1000;

        using var ms = new MemoryStream();
        using var bw = new BinaryWriter(ms);
        WriteWavHeader(bw, n, SampleRate);

        for (int i = 0; i < n; i++)
        {
            double t = (double)i / SampleRate;

            double f1 = 680;
            double f2 = 880;

            double tone1 = Math.Sin(2 * Math.PI * f1 * t) * Env(t, 3, 34) * 0.28;
            double tone2 = Math.Sin(2 * Math.PI * f2 * t) * Env(t, 3, 38) * (0.14 + ToneBrightness * 0.04);

            double sample = SoftClip(tone1 + tone2) * ToneVolume;
            bw.Write((short)(Math.Clamp(sample, -1.0, 1.0) * short.MaxValue));
        }
        return ms.ToArray();
    }

    // ── QR/Barcode scan: gentle ascending triple pip ─────────────────────
    private static byte[] GenerateScanWav()
    {
        const int durationMs = 170;
        int n = SampleRate * durationMs / 1000;

        using var ms = new MemoryStream();
        using var bw = new BinaryWriter(ms);
        WriteWavHeader(bw, n, SampleRate);

        double dur = durationMs / 1000.0;
        double pipLen = dur / 4.5;
        for (int i = 0; i < n; i++)
        {
            double t = (double)i / SampleRate;
            double sample = 0;
            for (int b = 0; b < 3; b++)
            {
                double start = b * pipLen * 1.25;
                double local = t - start;
                if (local >= 0 && local < pipLen)
                {
                    double freq = (820 + b * 110);
                    double env = Math.Sin(Math.PI * local / pipLen);
                    double tone = Math.Sin(2 * Math.PI * freq * local) * 0.30;
                    double h = Math.Sin(2 * Math.PI * freq * 2 * local) * (0.04 + ToneBrightness * 0.03);
                    sample += (tone + h) * env;
                }
            }
            sample = SoftClip(sample) * ToneVolume;
            bw.Write((short)(Math.Clamp(sample, -1.0, 1.0) * short.MaxValue));
        }
        return ms.ToArray();
    }

    // ── Record start: gentle ascending two-note ──────────────────────────
    private static byte[] GenerateRecordStartWav() => GenerateRecordCueWav(starting: true);

    // ── Record stop: gentle descending two-note ──────────────────────────
    private static byte[] GenerateRecordStopWav() => GenerateRecordCueWav(starting: false);

    internal static byte[] GenerateRecordCueWav(bool starting)
    {
        const int durationMs = 160;
        int n = SampleRate * durationMs / 1000;

        using var ms = new MemoryStream();
        using var bw = new BinaryWriter(ms);
        WriteWavHeader(bw, n, SampleRate);

        double dur = durationMs / 1000.0;
        double pipLen = dur / 3.0;
        double[] freqs = starting
            ? [480, 600]
            : [600, 480];
        for (int i = 0; i < n; i++)
        {
            double t = (double)i / SampleRate;
            double sample = 0;
            for (int b = 0; b < 2; b++)
            {
                double start = b * pipLen * 1.2;
                double local = t - start;
                if (local >= 0 && local < pipLen)
                {
                    double env = Math.Sin(Math.PI * local / pipLen);
                    double tone = Math.Sin(2 * Math.PI * freqs[b] * local) * 0.28;
                    double h = Math.Sin(2 * Math.PI * freqs[b] * 2 * local) * (0.06 + ToneBrightness * 0.03);
                    sample += (tone + h) * env;
                }
            }
            sample = SoftClip(sample) * ToneVolume;
            bw.Write((short)(Math.Clamp(sample, -1.0, 1.0) * short.MaxValue));
        }
        return ms.ToArray();
    }

    // ── Upload start: soft anticipatory tone ─────────────────────────────
    private static byte[] GenerateUploadStartWav()
    {
        const int durationMs = 80;
        int n = SampleRate * durationMs / 1000;

        using var ms = new MemoryStream();
        using var bw = new BinaryWriter(ms);
        WriteWavHeader(bw, n, SampleRate);

        for (int i = 0; i < n; i++)
        {
            double t = (double)i / SampleRate;
            double f = (680 + 100 * Math.Exp(-t * 60)); // gentle upward chirp
            double tone = Math.Sin(2 * Math.PI * f * t) * Env(t, 3, 28) * 0.28;
            double h = Math.Sin(2 * Math.PI * f * 1.5 * t) * Env(t, 3, 40) * (0.08 + ToneBrightness * 0.04);

            double sample = SoftClip(tone + h) * ToneVolume;
            bw.Write((short)(Math.Clamp(sample, -1.0, 1.0) * short.MaxValue));
        }
        return ms.ToArray();
    }

    // ── Upload done: resolved two-note chord ─────────────────────────────
    private static byte[] GenerateUploadDoneWav()
    {
        const int durationMs = 140;
        int n = SampleRate * durationMs / 1000;

        using var ms = new MemoryStream();
        using var bw = new BinaryWriter(ms);
        WriteWavHeader(bw, n, SampleRate);

        double dur = durationMs / 1000.0;
        double pipLen = dur / 2.5;
        double[] freqs = [680, 900]; // ascending
        for (int i = 0; i < n; i++)
        {
            double t = (double)i / SampleRate;
            double sample = 0;
            for (int b = 0; b < 2; b++)
            {
                double start = b * pipLen * 1.1;
                double local = t - start;
                if (local >= 0 && local < pipLen)
                {
                    double env = Math.Sin(Math.PI * local / pipLen);
                    double tone = Math.Sin(2 * Math.PI * freqs[b] * local) * 0.26;
                    double h = Math.Sin(2 * Math.PI * freqs[b] * 2 * local) * (0.05 + ToneBrightness * 0.03);
                    sample += (tone + h) * env;
                }
            }
            sample = SoftClip(sample) * ToneVolume;
            bw.Write((short)(Math.Clamp(sample, -1.0, 1.0) * short.MaxValue));
        }
        return ms.ToArray();
    }

    // ── Error: gentle descending minor interval ──────────────────────────
    private static byte[] GenerateErrorWav()
    {
        const int durationMs = 180;
        int n = SampleRate * durationMs / 1000;

        using var ms = new MemoryStream();
        using var bw = new BinaryWriter(ms);
        WriteWavHeader(bw, n, SampleRate);

        double dur = durationMs / 1000.0;
        double pipLen = dur / 2.6;
        double[] freqs = [560, 420]; // descending minor third
        for (int i = 0; i < n; i++)
        {
            double t = (double)i / SampleRate;
            double sample = 0;
            for (int b = 0; b < 2; b++)
            {
                double start = b * pipLen * 1.15;
                double local = t - start;
                if (local >= 0 && local < pipLen)
                {
                    double env = Math.Sin(Math.PI * local / pipLen) * Math.Exp(-local * 10);
                    double tone = Math.Sin(2 * Math.PI * freqs[b] * local) * 0.30;
                    double h = Math.Sin(2 * Math.PI * freqs[b] * 1.5 * local) * Env(local, 3, 30) * 0.06;
                    sample += (tone + h) * env;
                }
            }
            sample = SoftClip(sample) * ToneVolume;
            bw.Write((short)(Math.Clamp(sample, -1.0, 1.0) * short.MaxValue));
        }
        return ms.ToArray();
    }

    private static void WriteWavHeader(BinaryWriter bw, int numSamples, int sampleRate)
    {
        int dataSize = numSamples * 2;
        bw.Write("RIFF"u8);
        bw.Write(36 + dataSize);
        bw.Write("WAVE"u8);
        bw.Write("fmt "u8);
        bw.Write(16);
        bw.Write((short)1);
        bw.Write((short)1);
        bw.Write(sampleRate);
        bw.Write(sampleRate * 2);
        bw.Write((short)2);
        bw.Write((short)16);
        bw.Write("data"u8);
        bw.Write(dataSize);
    }

    private sealed class PlaybackSuppressionHandle : IDisposable
    {
        private int _disposed;

        public void Dispose()
        {
            if (Interlocked.Exchange(ref _disposed, 1) != 0)
                return;

            Interlocked.Decrement(ref _suppressionDepth);
        }
    }
}
