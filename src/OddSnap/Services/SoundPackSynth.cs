using System.IO;
using NAudio.Wave;
using OddSnap.Models;

namespace OddSnap.Services;

internal enum SoundEvent { Capture, Color, Text, Scan, RecordStart, RecordStop, UploadStart, UploadDone, Error }

/// <summary>
/// The sound packs other than Default. Each pack is one instrument, built from the way the real thing
/// vibrates, and plays every event on it in a small shared room. Only the shutter itself is a recording, of a real camera.
/// </summary>
internal static class SoundPackSynth
{
    private const int SampleRate = 44_100;

    /// <summary>One strike: when, how high (semitones above the pack's own pitch) and how hard.</summary>
    private readonly record struct Hit(double Time, double Pitch, double Force);

    /// <summary>One way an object rings: frequency, loudness and how long it lasts (seconds to fade to a third).</summary>
    private readonly record struct Mode(double Frequency, double Level, double Decay);

    /// <param name="Length">Seconds, including the room.</param>
    /// <param name="Room">How much of the room is heard.</param>
    private sealed record Instrument(double Length, double Room, double Loudness, Action<Track, Hit> Strike);

    public static byte[] Render(SoundPack pack, SoundEvent sound)
    {
        if (pack == SoundPack.Shutter && GetRecording(sound) is { } recording)
            return LoadRecording(recording);

        var instrument = GetInstrument(pack);
        var track = new Track((int)(instrument.Length * SampleRate));
        foreach (var hit in GetHits(pack, sound))
            instrument.Strike(track, hit);
        track.AddRoom(instrument.Room);
        return track.ToWav(instrument.Loudness);
    }

    /// <summary>Starting to record opens the shutter, stopping closes it.</summary>
    private static string? GetRecording(SoundEvent sound) => sound switch
    {
        SoundEvent.Capture => "shutter.wav",
        SoundEvent.RecordStart => "shutter-open.wav",
        SoundEvent.RecordStop => "shutter-close.wav",
        _ => null,
    };

    private static byte[] LoadRecording(string name)
    {
        using var stream = typeof(SoundPackSynth).Assembly.GetManifestResourceStream(name) ?? throw new FileNotFoundException(name);
        using var memory = new MemoryStream();
        stream.CopyTo(memory);
        return memory.ToArray();
    }

    private static Instrument GetInstrument(SoundPack pack) => pack switch
    {
        SoundPack.Soft => new(0.55, 0.16, 1.0, StrikeMarimba),
        SoundPack.Retro => new(0.58, 0.14, 0.9, StrikeElectricPiano),
        SoundPack.Shutter => new(0.36, 0.10, 1.0, StrikeShutterPart),
        SoundPack.Chime => new(0.6, 0.22, 0.8, StrikeGlass),
        SoundPack.Pop => new(0.34, 0.12, 1.0, StrikeDroplet),
        SoundPack.Click => new(0.26, 0.07, 1.0, StrikeKey),
        SoundPack.Arcade => new(0.42, 0.0, 0.8, StrikeChip),
        _ => throw new ArgumentOutOfRangeException(nameof(pack)),
    };

    private static Hit[] GetHits(SoundPack pack, SoundEvent sound) => (pack, sound) switch
    {
        (SoundPack.Shutter, SoundEvent.Scan) => [new(0, 12, 0.6), new(0.05, 12, 0.7), new(0.1, 14, 0.8)],
        (SoundPack.Shutter, SoundEvent.Error) => [new(0, -5, 0.9), new(0.11, -7, 0.9)],

        // A key going down and coming back up.
        (SoundPack.Click, SoundEvent.Capture) => [new(0, 0, 1), new(0.068, 7, 0.32)],
        (SoundPack.Click, SoundEvent.RecordStart) => [new(0, 0, 0.8), new(0.085, 5, 1)],
        (SoundPack.Click, SoundEvent.RecordStop) => [new(0, 5, 0.8), new(0.085, 0, 1)],
        (SoundPack.Click, SoundEvent.Scan) => [new(0, 3, 0.6), new(0.055, 5, 0.7), new(0.11, 8, 0.9)],
        (SoundPack.Click, SoundEvent.Error) => [new(0, -5, 1), new(0.1, -6, 0.9)],

        (SoundPack.Pop, SoundEvent.Capture) => [new(0, 0, 1), new(0.062, 8, 0.4)],
        (SoundPack.Pop, SoundEvent.Scan) => [new(0, 0, 0.7), new(0.05, 4, 0.8), new(0.1, 9, 0.9)],

        (SoundPack.Arcade, SoundEvent.Capture) => [new(0, 0, 0.9), new(0.06, 5, 1)],
        (SoundPack.Arcade, SoundEvent.UploadDone) => [new(0, 0, 0.8), new(0.05, 4, 0.85), new(0.1, 7, 0.9), new(0.15, 12, 1)],

        // Chords are rolled very slightly, the way a hand plays them.
        (SoundPack.Chime, SoundEvent.Capture) => [new(0, 0, 0.8), new(0.055, 7, 1)],
        (_, SoundEvent.Capture) => [new(0, 0, 1), new(0.012, 7, 0.6)],

        (_, SoundEvent.Color) => [new(0, 12, 0.8)],
        (_, SoundEvent.Text) => [new(0, 5, 0.7), new(0.06, 9, 0.8)],
        (_, SoundEvent.Scan) => [new(0, 4, 0.7), new(0.06, 7, 0.8), new(0.12, 12, 0.9)],
        (_, SoundEvent.RecordStart) => [new(0, 0, 0.8), new(0.1, 7, 1)],
        (_, SoundEvent.RecordStop) => [new(0, 7, 0.8), new(0.1, 0, 1)],
        (_, SoundEvent.UploadStart) => [new(0, 0, 0.7)],
        (_, SoundEvent.UploadDone) => [new(0, 4, 0.75), new(0.085, 12, 1)],
        (_, SoundEvent.Error) => [new(0, -2, 0.9), new(0.11, -5, 1)],
        _ => throw new ArgumentOutOfRangeException(nameof(sound)),
    };

    private static double Pitch(double frequency, double semitones) => frequency * Math.Pow(2, semitones / 12);

    // Soft: a wooden marimba bar (tuned 1 : 3.9 : 9.2) and a felt mallet. Harder hits are brighter.
    private static void StrikeMarimba(Track track, Hit hit)
    {
        double f = Pitch(523.25, hit.Pitch);
        track.Ring(hit.Time, hit.Force, 0.003, 0.08,
            new(f, 1, 0.13), new(f * 3.93, 0.16 * hit.Force, 0.035), new(f * 9.2, 0.035 * hit.Force, 0.012));
        track.Noise(hit.Time, hit.Force * 0.10, 0.010, 250, 1400);
    }

    // Retro: an 80s electric piano. A sine bends the phase of another, with a short bell on the attack.
    private static void StrikeElectricPiano(Track track, Hit hit)
    {
        double f = Pitch(392, hit.Pitch);
        track.Add(hit.Time, 0.56, (t, side) =>
        {
            double phase = 2 * Math.PI * f * (1 + side * 0.0016) * t; // two sides slightly apart: a chorus
            double body = Math.Sin(phase + Math.Sin(phase) * (0.25 + 1.5 * hit.Force * Math.Exp(-t / 0.07)));
            double tine = Math.Sin(phase + Math.Sin(phase * 14) * 0.45 * Math.Exp(-t / 0.03)) - Math.Sin(phase);
            return hit.Force * Fade(t, 0.002) * Math.Exp(-t / 0.16) * (body + tine * 0.8);
        });
    }

    // Chime: a glass bar. Every partial is a close pair, so it shimmers instead of standing still.
    private static void StrikeGlass(Track track, Hit hit)
    {
        double f = Pitch(1046.5, hit.Pitch);
        track.Ring(hit.Time, hit.Force, 0.0015, 0.2,
            new(f * 0.9993, 0.6, 0.20), new(f * 1.0007, 0.6, 0.18),
            new(f * 2.756, 0.22, 0.09), new(f * 2.761, 0.18, 0.08),
            new(f * 5.404, 0.07, 0.035), new(f * 8.93, 0.03, 0.012));
        track.Noise(hit.Time, hit.Force * 0.05, 0.003, 3000, 9000);
    }

    // Pop: an air bubble closing in water. Its note rises as it shrinks.
    private static void StrikeDroplet(Track track, Hit hit)
    {
        double f = Pitch(480, hit.Pitch);
        track.Add(hit.Time, 0.16, (t, _) =>
        {
            double phase = 2 * Math.PI * f * (t + 5.5 * t * t);
            double tone = Math.Sin(phase) + 0.12 * Math.Sin(2 * phase) * Math.Exp(-t / 0.01);
            return hit.Force * Fade(t, 0.0012) * Math.Exp(-t / 0.026) * tone;
        });
        track.Noise(hit.Time, hit.Force * 0.08, 0.004, 500, 2500);
    }

    // Click: a keyboard key. The case gives the low "thock", the cap and switch the ticks above it.
    private static void StrikeKey(Track track, Hit hit)
    {
        double size = Pitch(1, hit.Pitch * 0.6);
        track.Ring(hit.Time, hit.Force, 0.0006, 0.1,
            new(168 * size, 0.55, 0.022), new(391 * size, 0.8, 0.016), new(742 * size, 0.5, 0.010),
            new(1580 * size, 0.28, 0.006), new(2870 * size, 0.18, 0.004), new(4630 * size, 0.08, 0.0025));
        track.Noise(hit.Time, hit.Force * 0.35, 0.0035, 700, 5200);
    }

    // Shutter: low hits are the mirror on its foam stop, high ones the metal curtain blades.
    private static void StrikeShutterPart(Track track, Hit hit)
    {
        double size = Pitch(1, Math.Clamp(hit.Pitch, -7, 4) * 0.5);
        if (hit.Pitch < 8)
        {
            track.Ring(hit.Time, hit.Force, 0.0008, 0.08,
                new(137 * size, 0.42, 0.018), new(286 * size, 0.42, 0.013), new(655 * size, 0.32, 0.008), new(1490 * size, 0.2, 0.005));
            track.Noise(hit.Time, hit.Force * 1.1, 0.008, 500, 6000);
            return;
        }

        double blade = Pitch(1, (hit.Pitch - 12) * 0.7);
        track.Ring(hit.Time, hit.Force, 0.0004, 0.25,
            new(1820 * blade, 0.22, 0.007), new(3140 * blade, 0.2, 0.005), new(5270 * blade, 0.14, 0.004));
        track.Noise(hit.Time, hit.Force * 0.8, 0.006, 1600, 9000);
        track.Noise(hit.Time + 0.006, hit.Force * 0.35, 0.010, 2200, 7000); // the blades sliding
    }

    // Arcade: a console's pulse wave with its stepped volume, built from harmonics so it never squeals.
    private static void StrikeChip(Track track, Hit hit)
    {
        double f = Pitch(783.99, hit.Pitch);
        int harmonics = Math.Min(24, (int)(15_000 / f));
        track.Add(hit.Time, 0.28, (t, _) =>
        {
            double step = Math.Floor(t * 60) / 60;
            double volume = Math.Round(15 * Math.Exp(-step / 0.075)) / 15;
            double duty = step < 0.03 ? 0.5 : 0.25;
            double wave = 0;
            for (int n = 1; n <= harmonics; n++)
                wave += Math.Sin(Math.PI * n * duty) / n * Math.Cos(2 * Math.PI * n * f * t);
            return hit.Force * Fade(t, 0.001) * volume * wave;
        }, choke: true);
    }

    private static double Fade(double t, double attack) => t >= attack ? 1 : 0.5 - 0.5 * Math.Cos(Math.PI * t / attack);

    /// <summary>A stereo sound being built up.</summary>
    private sealed class Track(int length)
    {
        private readonly double[][] _sides = [new double[length], new double[length]];
        private readonly Random _random = new(20); // the same sound every time

        /// <param name="sampleAt">Time since the start, and the side: -1 left, 1 right.</param>
        /// <param name="choke">Cuts off what was playing, for an instrument with a single voice.</param>
        public void Add(double start, double seconds, Func<double, double, double> sampleAt, bool choke = false)
        {
            int first = (int)(start * SampleRate), count = Math.Min((int)(seconds * SampleRate), length - first);
            for (int side = 0; side < 2; side++)
            {
                var samples = _sides[side];
                for (int i = 0; i < count; i++)
                {
                    double t = (double)i / SampleRate;
                    double ending = Math.Min(1, (seconds - t) / 0.01);
                    double before = choke ? samples[first + i] * Math.Max(0, 1 - t / 0.002) : samples[first + i];
                    samples[first + i] = before + sampleAt(t, side * 2 - 1) * ending;
                }
                if (choke)
                    Array.Clear(samples, first + count, length - first - count);
            }
        }

        /// <param name="width">How far apart the partials sit between left and right.</param>
        public void Ring(double start, double force, double attack, double width, params Mode[] modes)
        {
            for (int m = 0; m < modes.Length; m++)
            {
                var mode = modes[m];
                double balance = (m % 2 == 0 ? 1 : -1) * width * Math.Min(m, 2) / 2;
                Add(start, Math.Min(0.6, mode.Decay * 8 + 0.01), (t, side) =>
                    force * mode.Level * (1 + balance * side) * Fade(t, attack) * Math.Exp(-t / mode.Decay) * Math.Sin(2 * Math.PI * mode.Frequency * t));
            }
        }

        /// <summary>A short burst of contact noise between two frequencies.</summary>
        public void Noise(double start, double force, double decay, double low, double high)
        {
            double highPass = 1 - Math.Exp(-2 * Math.PI * low / SampleRate), lowPass = 1 - Math.Exp(-2 * Math.PI * high / SampleRate);
            double rumble = 0, smooth = 0, smoother = 0;
            Add(start, decay * 8 + 0.01, (t, side) =>
            {
                if (t == 0)
                    rumble = smooth = smoother = 0;
                double white = _random.NextDouble() * 2 - 1;
                smooth += (white - smooth) * lowPass;
                smoother += (smooth - smoother) * lowPass;
                rumble += (smoother - rumble) * highPass;
                return force * 2 * Fade(t, 0.0004) * Math.Exp(-t / decay) * (smoother - rumble);
            });
        }

        /// <summary>A small room: echoes too close together to hear apart, darker the longer they last.</summary>
        public void AddRoom(double amount)
        {
            if (amount <= 0)
                return;

            var dry = new double[length];
            for (int i = 0; i < length; i++)
                dry[i] = (_sides[0][i] + _sides[1][i]) / 2;

            for (int side = 0; side < 2; side++)
            {
                var wet = new double[length];
                foreach (int delay in (int[])[683, 811, 937, 1069, 1213])
                    AddEchoes(dry, wet, delay + side * 29);
                foreach (int delay in (int[])[241, 83])
                    Blur(wet, delay + side * 11);
                for (int i = 0; i < length; i++)
                    _sides[side][i] += wet[i] * amount;
            }
        }

        private static void AddEchoes(double[] input, double[] output, int delay)
        {
            var line = new double[delay];
            double dark = 0;
            for (int i = 0; i < input.Length; i++)
            {
                double echo = line[i % delay];
                dark += (echo - dark) * 0.45;
                line[i % delay] = input[i] + dark * 0.74;
                output[i] += echo;
            }
        }

        private static void Blur(double[] samples, int delay)
        {
            var line = new double[delay];
            for (int i = 0; i < samples.Length; i++)
            {
                double delayed = line[i % delay], value = samples[i] + delayed * 0.5;
                line[i % delay] = value;
                samples[i] = delayed - value * 0.5;
            }
        }

        /// <summary>Evens out the loudness between packs and events, and ends in silence.</summary>
        public byte[] ToWav(double loudness)
        {
            const double targetLevel = 0.05, highestPeak = 0.5;
            int window = SampleRate / 20;
            double peak = 1e-9, energy = 0, loudest = 1e-9;
            for (int i = 0; i < length; i++)
            {
                double left = _sides[0][i], right = _sides[1][i];
                peak = Math.Max(peak, Math.Max(Math.Abs(left), Math.Abs(right)));
                energy += left * left + right * right;
                if (i >= window)
                    energy -= _sides[0][i - window] * _sides[0][i - window] + _sides[1][i - window] * _sides[1][i - window];
                loudest = Math.Max(loudest, energy);
            }

            double gain = Math.Min(targetLevel * loudness / Math.Sqrt(loudest / (2 * window)), highestPeak / peak);
            using var output = new MemoryStream();
            using (var writer = new WaveFileWriter(output, new WaveFormat(SampleRate, 16, 2)))
            {
                double ending = length * 0.5; // long enough that the ringing dies away instead of being cut off
                for (int i = 0; i < length; i++)
                {
                    double left = Math.Min(1, (length - 1 - i) / ending), fade = left * left * (3 - 2 * left);
                    writer.WriteSample((float)(_sides[0][i] * gain * fade));
                    writer.WriteSample((float)(_sides[1][i] * gain * fade));
                }
            }
            return output.ToArray();
        }
    }
}
