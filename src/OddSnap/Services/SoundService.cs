using System.IO;
using System.Collections.Concurrent;
using NAudio.Wave;
using OddSnap.Models;

namespace OddSnap.Services;

public static partial class SoundService
{
    private const int MaxQueuedSounds = 8;
    private const int SampleRate = 44_100;
    private static readonly object PlaybackGate = new();
    private static BlockingCollection<Lazy<byte[]>>? _playbackQueue;
    private static Thread? _playbackThread;
    private static int _suppressionDepth;
    private static bool _shutdownRequested;

    public static bool Muted { get; set; }
    internal static bool IsPlaybackSuppressed => Muted || Volatile.Read(ref _suppressionDepth) > 0;

    /// <summary>A pack and its sounds, each made when it is first heard.</summary>
    private sealed class PackSounds(SoundPack pack)
    {
        private const int Takes = 5;
        private readonly Lazy<byte[]>[] _sounds = [.. Enum.GetValues<SoundEvent>().Select(sound => new Lazy<byte[]>(() => SoundPackSynth.Render(pack, sound)))];
        private readonly Lazy<byte[]>[] _captures = [.. Enumerable.Range(0, Takes).Select(take => new Lazy<byte[]>(() => SoundPackSynth.Render(pack, SoundEvent.Capture, take)))];
        private int _take = -1;

        public SoundPack Pack => pack;
        public Lazy<byte[]> this[SoundEvent sound] => _sounds[(int)sound];

        /// <summary>Captures are heard most, so they take turns: like a real button, never quite the same twice in a row.</summary>
        public Lazy<byte[]> Next(SoundEvent sound)
            => sound == SoundEvent.Capture ? _captures[(uint)Interlocked.Increment(ref _take) % Takes] : _sounds[(int)sound];
    }

    private static volatile PackSounds _sounds = new(SoundPack.Default);
    public static void SetPack(SoundPack pack) => _sounds = new(Enum.IsDefined(pack) ? pack : SoundPack.Default);
    public static SoundPack CurrentPack => _sounds.Pack;

    /// <summary>A newer sound may take over after this long: the notes of the one before were heard, and only its ring is left.</summary>
    private static readonly TimeSpan HeardEnough = TimeSpan.FromMilliseconds(180);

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

    public static void PlayCaptureSound()
    {
        var custom = CurrentPack == SoundPack.Custom ? Volatile.Read(ref _customCaptureWav) : null;
        if (custom is null)
            Play(SoundEvent.Capture);
        else if (!IsPlaybackSuppressed)
            PlayAsync(new(custom));
    }

    /// <summary>What a capture sounds like with this pack, or with this file when the pack is Custom.</summary>
    public static byte[] GetCaptureSound(string? customPath)
    {
        if (CurrentPack == SoundPack.Custom && !string.IsNullOrWhiteSpace(customPath))
        {
            try
            {
                return LoadSoundFile(customPath);
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogWarning("sound.preview", $"Could not read {customPath}.", ex);
            }
        }

        return _sounds[SoundEvent.Capture].Value;
    }

    /// <summary>For the settings. Also when captures are silent.</summary>
    public static void Preview(byte[] wav) => PlayAsync(new(wav));

    /// <summary>How loud the sound is in each of so many parts, from 0 to 1 for the loudest.</summary>
    internal static double[] GetLevels(byte[] wav, int parts)
    {
        var levels = new double[parts];
        using var reader = new WaveFileReader(new MemoryStream(wav));
        long count = reader.Length / 2;
        if (count == 0 || reader.WaveFormat.BitsPerSample != 16)
            return levels;
        var bytes = new byte[count * 2];
        reader.ReadExactly(bytes);
        for (long i = 0; i < count; i++)
        {
            int part = (int)(i * parts / count);
            levels[part] = Math.Max(levels[part], Math.Abs((double)BitConverter.ToInt16(bytes, (int)i * 2)));
        }

        double loudest = levels.Max();
        // As ears hear it: half as strong is not half as loud.
        return loudest == 0 ? levels : [.. levels.Select(level => Math.Pow(level / loudest, 0.7))];
    }

    public static TimeSpan GetLength(byte[] wav)
    {
        using var reader = new WaveFileReader(new MemoryStream(wav));
        return reader.TotalTime;
    }

    public static void PlayColorSound() => Play(SoundEvent.Color);
    public static void PlayTextSound() => Play(SoundEvent.Text);
    public static void PlayScanSound() => Play(SoundEvent.Scan);
    public static void PlayRecordStartSound() => Play(SoundEvent.RecordStart);
    public static void PlayRecordStopSound() => Play(SoundEvent.RecordStop);
    public static void PlayUploadStartSound() => Play(SoundEvent.UploadStart);
    public static void PlayUploadDoneSound() => Play(SoundEvent.UploadDone);
    public static void PlayErrorSound() => Play(SoundEvent.Error);

    private static void Play(SoundEvent sound)
    {
        if (!IsPlaybackSuppressed)
            PlayAsync(_sounds.Next(sound));
    }

    /// <summary>Every event sound for the current pack (used by tests).</summary>
    internal static IReadOnlyList<byte[]> GenerateAllEventSounds() => [.. Enum.GetValues<SoundEvent>().Select(sound => _sounds[sound].Value)];

    public static IDisposable SuppressPlayback()
    {
        Interlocked.Increment(ref _suppressionDepth);
        return new PlaybackSuppressionHandle();
    }

    private static void PlayAsync(Lazy<byte[]> wav)
    {
        var queue = EnsurePlaybackWorker();
        if (queue is null || queue.IsAddingCompleted)
            return;

        try { queue.TryAdd(wav); }
        catch (InvalidOperationException) { }
    }

    private static BlockingCollection<Lazy<byte[]>>? EnsurePlaybackWorker()
    {
        lock (PlaybackGate)
        {
            if (_shutdownRequested)
                return null;

            if (_playbackQueue is not null && _playbackThread?.IsAlive == true)
                return _playbackQueue;

            _playbackQueue?.Dispose();
            _playbackQueue = new BlockingCollection<Lazy<byte[]>>(MaxQueuedSounds);
            var queue = _playbackQueue;
            _playbackThread = new Thread(() =>
            {
                foreach (var queuedWav in queue.GetConsumingEnumerable())
                {
                    try
                    {
                        Play(queuedWav.Value, () => queue.Count > 0);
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
        BlockingCollection<Lazy<byte[]>>? queue;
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
