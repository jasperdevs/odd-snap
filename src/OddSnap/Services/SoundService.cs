using System.IO;
using System.Runtime.InteropServices;
using NAudio.Wave;
using OddSnap.Models;

namespace OddSnap.Services;

public static partial class SoundService
{
    private const int SampleRate = 44_100;
    private static readonly SoundQueue Queue = new((wav, nextIsWaiting) => Play(AtVolume(wav, Volume), nextIsWaiting), () => Volatile.Read(ref _suppressionDepth) > 0);
    private static int _suppressionDepth;

    public static bool Muted { get; set; }

    /// <summary>From 0 to 100, for every sound, also those that wait already.</summary>
    public static int Volume { get; set; } = 100;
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
    private static int _customCaptureLoads;
    private static readonly object CustomCaptureGate = new();
    internal static byte[]? CustomCaptureSound => Volatile.Read(ref _customCaptureWav);

    /// <summary>Loads the audio file the Custom pack plays for captures.</summary>
    public static void SetCustomCaptureSound(string? path) => _ = SetCustomCaptureSound(path, LoadSoundFile);

    internal static Task SetCustomCaptureSound(string? path, Func<string, byte[]> load)
    {
        int number = Interlocked.Increment(ref _customCaptureLoads);
        if (string.IsNullOrWhiteSpace(path))
        {
            Set(null);
            return Task.CompletedTask;
        }

        // Decode off the UI thread; the pack's sound plays until the file is ready.
        return Task.Run(() =>
        {
            try { Set(load(path)); }
            catch (Exception ex)
            {
                Set(null);
                AppDiagnostics.LogWarning("sound.custom-capture", $"Could not load the custom capture sound {path}.", ex);
            }
        });

        // Another file may have been chosen while this one was read.
        void Set(byte[]? wav)
        {
            lock (CustomCaptureGate)
            {
                if (number == Volatile.Read(ref _customCaptureLoads))
                    Volatile.Write(ref _customCaptureWav, wav);
            }
        }
    }

    public static void PlayCaptureSound()
    {
        var custom = CurrentPack == SoundPack.Custom ? Volatile.Read(ref _customCaptureWav) : null;
        if (custom is null)
            Play(SoundEvent.Capture);
        else if (!IsPlaybackSuppressed)
            Queue.Add(new(custom), toTheEnd: true);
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

    /// <summary>For the settings. Also when captures are silent, but not into a recording of the desktop sound.</summary>
    public static void Preview(byte[] wav) => Queue.Add(new(wav), toTheEnd: CurrentPack == SoundPack.Custom);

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

    internal static byte[] AtVolume(byte[] wav, int volume)
    {
        if (volume >= 100)
            return wav;
        using var reader = new WaveFileReader(new MemoryStream(wav));
        if (reader.WaveFormat.BitsPerSample != 16)
            return wav;
        var bytes = new byte[reader.Length];
        reader.ReadExactly(bytes);
        // As ears hear it: half as strong is not half as loud.
        double strength = Math.Pow(Math.Max(volume, 0) / 100.0, 2);
        foreach (ref short sample in MemoryMarshal.Cast<byte, short>(bytes))
            sample = (short)(sample * strength);
        using var quieter = new MemoryStream();
        using (var writer = new WaveFileWriter(quieter, reader.WaveFormat))
            writer.Write(bytes, 0, bytes.Length);
        return quieter.ToArray();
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

    /// <summary>Makes the sound of a starting recording beforehand, so that it is over in time also on a slow computer.</summary>
    public static void PrepareRecordStartSound()
    {
        var sound = _sounds[SoundEvent.RecordStart];
        if (!IsPlaybackSuppressed && !sound.IsValueCreated)
            _ = Task.Run(() => sound.Value);
    }

    private static void Play(SoundEvent sound)
    {
        if (!IsPlaybackSuppressed)
            Queue.Add(_sounds.Next(sound));
    }

    /// <summary>Every event sound for the current pack (used by tests).</summary>
    internal static IReadOnlyList<byte[]> GenerateAllEventSounds() => [.. Enum.GetValues<SoundEvent>().Select(sound => _sounds[sound].Value)];

    /// <summary>Also ends what is playing and forgets what waits: a recording of the desktop sound would hear it.</summary>
    public static IDisposable SuppressPlayback()
    {
        Interlocked.Increment(ref _suppressionDepth);
        Queue.Silence(TimeSpan.FromMilliseconds(150));
        return new PlaybackSuppressionHandle();
    }

    public static void Shutdown() => Queue.Close(TimeSpan.FromMilliseconds(750));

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
