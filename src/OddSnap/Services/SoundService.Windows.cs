using System.IO;
using System.Media;
using System.Collections.Concurrent;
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

    private static void PlayAndWait(byte[] wav)
    {
        using var stream = new MemoryStream(wav);
        using var player = new SoundPlayer(stream);
        player.PlaySync();
    }
}
