using System.IO;
using System.Diagnostics;
using System.Runtime.InteropServices;
using NAudio.Wave;
using NAudio.Wave.SampleProviders;
using OddSnap.Models;

namespace OddSnap.Services;

public static partial class SoundService
{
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

    /// <summary>Plays the sound to its end, or until the next one is waiting and enough of it was heard.</summary>
    private static void Play(byte[] wav, Func<bool> nextIsWaiting)
    {
        var length = GetLength(wav);
        var memory = GCHandle.Alloc(wav, GCHandleType.Pinned); // Windows reads it while it plays
        try
        {
            if (!PlaySound(memory.AddrOfPinnedObject(), 0, SoundAsync | SoundNoDefault | SoundInMemory))
                return;
            for (var playing = Stopwatch.StartNew(); playing.Elapsed < length && !(playing.Elapsed > HeardEnough && nextIsWaiting());)
                Thread.Sleep(10);
        }
        finally
        {
            // Also after the end: the sound started a moment later than the clock.
            if (!nextIsWaiting())
                Thread.Sleep(60);
            PlaySound(0, 0, 0);
            memory.Free();
        }
    }

    private const uint SoundAsync = 0x1, SoundNoDefault = 0x2, SoundInMemory = 0x4;

    [LibraryImport("winmm.dll", EntryPoint = "PlaySoundW")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool PlaySound(nint sound, nint module, uint flags);
}
