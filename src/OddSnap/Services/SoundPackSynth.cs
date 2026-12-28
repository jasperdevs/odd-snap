using System.IO;
using NAudio.Wave;
using OddSnap.Models;

namespace OddSnap.Services;

internal enum SoundEvent { Capture, Color, Text, Scan, RecordStart, RecordStop, UploadStart, UploadDone, Error }

/// <summary>
/// Every sound of the app. Each pack is one instrument, built from the way the real thing vibrates, and plays every event
/// on it in a small shared room. They are heard a hundred times a day, so they are short, clear and quiet, a touch more than a
/// tune, and no two in a row are quite the same. What rings lies between 400 and 2000 Hz where it can: button
/// sounds are most pleasant and confirm best there (Altinsoy 2020, doi 10.1250/ast.41.173). Below it they are muddy, above it only a
/// short edge is welcome. Only the shutter is recorded: a real camera, and pieces of it for the other events.
/// </summary>
internal static class SoundPackSynth
{
    private const int SampleRate = 44_100;

    /// <summary>A recording starts 260 ms after its sound does. Longer than this, a microphone would hear the end of it.</summary>
    internal const double RecordStartLength = 0.22;

    /// <summary>One strike: when, how high (semitones above the pack's own pitch) and how hard.</summary>
    private readonly record struct Hit(double Time, double Pitch, double Force);

    /// <summary>One way an object rings: frequency, loudness and how long it lasts (seconds to fade to a third).</summary>
    private readonly record struct Mode(double Frequency, double Level, double Decay);

    /// <param name="Length">Seconds, including the room.</param>
    /// <param name="Room">How much of the room is heard.</param>
    private sealed record Instrument(double Length, double Room, double Loudness, Action<Track, Hit> Strike);

    /// <param name="take">The same sound played once more: a hair higher or lower, harder or softer. The first is as written.</param>
    public static byte[] Render(SoundPack pack, SoundEvent sound, int take = 0)
    {
        var hand = new Random(take);
        double Vary(double amount) => take == 0 ? 0 : (hand.NextDouble() * 2 - 1) * amount;
        var instrument = GetInstrument(pack);
        double length = sound == SoundEvent.RecordStart ? RecordStartLength : instrument.Length;
        var track = new Track((int)(length * SampleRate));
        var strike = instrument.Strike;
        double speed = 1 + Vary(0.06);
        if (pack == SoundPack.Shutter && GetRecording(sound) is { } recording)
        {
            track.AddRecording(LoadRecording(recording), 0, speed, 1);
            strike = StrikeCameraBody;
        }
        foreach (var hit in GetHits(pack, sound))
            strike(track, new(hit.Time / speed, hit.Pitch + Vary(0.35), hit.Force * (1 + Vary(0.1))));
        track.AddRoom(instrument.Room);
        // What is heard most is a little quieter, and an upload that starts is only a hint.
        return track.ToWav(instrument.Loudness * (sound switch { SoundEvent.Capture => 0.845, SoundEvent.UploadStart => 0.72, _ => 1 }));
    }

    /// <summary>Starting to record opens the shutter, stopping closes it.</summary>
    private static string? GetRecording(SoundEvent sound) => sound switch
    {
        SoundEvent.Capture => "shutter.wav",
        SoundEvent.RecordStart => "shutter-open.wav",
        SoundEvent.RecordStop => "shutter-close.wav",
        _ => null,
    };

    private static float[] LoadRecording(string name)
    {
        using var stream = typeof(SoundPackSynth).Assembly.GetManifestResourceStream(name) ?? throw new FileNotFoundException(name);
        using var reader = new WaveFileReader(stream);
        var samples = new List<float>();
        while (reader.ReadNextSampleFrame() is { } frame)
            samples.Add(frame.Average());

        // The camera is silent for a moment before it clicks.
        float peak = samples.Max(Math.Abs);
        int start = Math.Max(0, samples.FindIndex(sample => Math.Abs(sample) > peak * 0.15f) - SampleRate / 1000);
        return [.. samples.Skip(start).Select(sample => sample / peak)];
    }

    private static Instrument GetInstrument(SoundPack pack) => pack switch
    {
        SoundPack.Default or SoundPack.Custom => new(0.20, 0, 1.0, StrikeTap),
        SoundPack.Soft => new(0.42, 0.08, 0.8, StrikeMarimba),
        SoundPack.Retro => new(0.42, 0.06, 0.95, StrikeElectricPiano),
        SoundPack.Shutter => new(0.30, 0.04, 1.0, StrikeShutter),
        SoundPack.Chime => new(0.48, 0.11, 0.9, StrikeGlass),
        SoundPack.Pop => new(0.28, 0.06, 1.0, StrikeDroplet),
        SoundPack.Click => new(0.24, 0.04, 1.0, StrikeKey),
        SoundPack.Arcade => new(0.32, 0.04, 1.05, StrikeChip),
        _ => throw new ArgumentOutOfRangeException(nameof(pack)),
    };

    private static Hit[] GetHits(SoundPack pack, SoundEvent sound) => (pack, sound) switch
    {
        // Under the recording: the weight of the camera body, higher when it opens than when it closes, and exactly on its clicks.
        (SoundPack.Shutter, SoundEvent.Capture) => [new(0, 1, 0.10), new(0.022, 0, 0.16), new(0.082, -3, 0.34)],
        (SoundPack.Shutter, SoundEvent.RecordStart) => [new(0, 0, 0.12), new(0.024, 4, 0.36)],
        (SoundPack.Shutter, SoundEvent.RecordStop) => [new(0, -1, 0.12), new(0.042, -7, 0.4)],
        // The other events are the camera's small parts: a dial, a lever, a button.
        (SoundPack.Shutter, SoundEvent.Color) => [new(0, 5, 0.8)],
        (SoundPack.Shutter, SoundEvent.Text) => [new(0, 0, 0.7), new(0.07, 4, 0.9)],
        (SoundPack.Shutter, SoundEvent.Scan) => [new(0, 2, 0.6), new(0.06, 4, 0.75), new(0.12, 7, 0.9)],
        (SoundPack.Shutter, SoundEvent.UploadStart) => [new(0, 0, 0.7)],
        (SoundPack.Shutter, SoundEvent.UploadDone) => [new(0, 0, 0.7), new(0.09, 5, 0.9)],
        (SoundPack.Shutter, SoundEvent.Error) => [new(0, -6, 0.9), new(0.12, -9, 0.9)],

        // A key going down and coming back up.
        (SoundPack.Click, SoundEvent.Capture) => [new(0, 0, 1), new(0.062, 5, 0.28)],
        (SoundPack.Click, SoundEvent.RecordStart) => [new(0, 0, 0.8), new(0.07, 5, 1)],
        (SoundPack.Click, SoundEvent.RecordStop) => [new(0, 5, 0.8), new(0.085, 0, 1)],
        (SoundPack.Click, SoundEvent.Scan) => [new(0, 3, 0.6), new(0.055, 5, 0.7), new(0.11, 8, 0.9)],
        (SoundPack.Click, SoundEvent.Error) => [new(0, -5, 1), new(0.1, -6, 0.9)],

        (SoundPack.Pop, SoundEvent.Capture) => [new(0, 0, 1), new(0.055, 5, 0.28)],
        (SoundPack.Pop, SoundEvent.Scan) => [new(0, 0, 0.7), new(0.05, 4, 0.8), new(0.1, 9, 0.9)],

        (SoundPack.Arcade, SoundEvent.Capture) => [new(0, 0, 1), new(0.045, 7, 0.55)],
        (SoundPack.Arcade, SoundEvent.UploadDone) => [new(0, 0, 0.8), new(0.05, 4, 0.85), new(0.1, 7, 0.9), new(0.15, 12, 1)],

        (SoundPack.Default or SoundPack.Custom, SoundEvent.Capture) => [new(0, 0, 1)],
        (SoundPack.Default or SoundPack.Custom, SoundEvent.RecordStart) => [new(0, -5, 0.8), new(0.07, 2, 1)],
        (SoundPack.Default or SoundPack.Custom, SoundEvent.RecordStop) => [new(0, 2, 0.8), new(0.1, -5, 1)],
        (SoundPack.Default or SoundPack.Custom, SoundEvent.UploadStart) => [new(0, 4, 0.6)],
        (SoundPack.Default or SoundPack.Custom, SoundEvent.UploadDone) => [new(0, 4, 0.7), new(0.085, 9, 1)],
        (SoundPack.Default or SoundPack.Custom, SoundEvent.Error) => [new(0, -4, 0.9), new(0.11, -7, 1)],

        // One touch, not a tune: the octave only brightens the first.
        (_, SoundEvent.Capture) => [new(0, 0, 1), new(0.01, 12, 0.25)],

        (_, SoundEvent.Color) => [new(0, 7, 0.8)],
        (_, SoundEvent.Text) => [new(0, 0, 0.7), new(0.055, 5, 0.75)],
        (_, SoundEvent.Scan) => [new(0, 0, 0.6), new(0.055, 5, 0.7), new(0.11, 9, 0.75)],
        (_, SoundEvent.RecordStart) => [new(0, 0, 0.8), new(0.07, 7, 1)],
        (_, SoundEvent.RecordStop) => [new(0, 7, 0.8), new(0.1, 0, 1)],
        // The note an upload starts with is where its end begins.
        (_, SoundEvent.UploadStart) => [new(0, 7, 0.6)],
        (_, SoundEvent.UploadDone) => [new(0, 7, 0.7), new(0.085, 12, 1)],
        (_, SoundEvent.Error) => [new(0, -2, 0.9), new(0.11, -5, 1)],
        _ => throw new ArgumentOutOfRangeException(nameof(sound)),
    };

    private static double Pitch(double frequency, double semitones) => frequency * Math.Pow(2, semitones / 12);

    // Default: a soft tap with a tiny tick on its edge. Its note settles a hair lower, over an octave above and a short hollow below.
    private static void StrikeTap(Track track, Hit hit)
    {
        double size = Pitch(1, hit.Pitch);
        var tick = new Random(42);
        track.Add(hit.Time, 0.2, (t, side) =>
        {
            if (t == 0)
                tick = new(42); // the same on both sides
            double f = (720 + 20 * Math.Exp(-t * 80)) * size;
            double sample = (tick.NextDouble() * 2 - 1) * Math.Exp(-t * 400) * 0.06
                + Math.Sin(2 * Math.PI * f * t) * Rise(t, 0.004) * Math.Exp(-t * 32) * 0.30
                + Math.Sin(4 * Math.PI * f * t) * Rise(t, 0.004) * Math.Exp(-t * 55) * 0.107
                + Math.Sin(2 * Math.PI * 260 * size * t) * Rise(t, 0.006) * Math.Exp(-t * 25) * 0.12;
            return hit.Force * Math.Tanh(sample * 1.2);
        });

        static double Rise(double t, double attack) => t < attack ? Math.Sin(Math.PI / 2 * t / attack) : 1;
    }

    // Soft: a wooden marimba bar (tuned 1 : 3.9 : 9.2) and a felt mallet. Harder hits are brighter.
    private static void StrikeMarimba(Track track, Hit hit)
    {
        double f = Pitch(523.25, hit.Pitch);
        track.Ring(hit.Time, hit.Force, 0.002, 0.08, 0.08,
            new(f, 1, 0.075), new(f * 3.93, 0.18 * hit.Force, 0.028), new(f * 9.2, 0.05 * hit.Force, 0.010));
        track.Noise(hit.Time, hit.Force * 0.2, 0.004, 900, 6000);
    }

    // Retro: an 80s electric piano. A sine bends the phase of another, with a short bell on the attack.
    private static void StrikeElectricPiano(Track track, Hit hit)
    {
        double f = Pitch(466, hit.Pitch);
        track.Add(hit.Time, 0.40, (t, side) =>
        {
            double phase = 2 * Math.PI * f * (1 + side * 0.0016) * t; // two sides slightly apart: a chorus
            double body = Math.Sin(phase + Math.Sin(phase) * (0.25 + 1.2 * hit.Force * Math.Exp(-t / 0.07)));
            double tine = Math.Sin(phase + Math.Sin(phase * 14) * 0.45 * Math.Exp(-t / 0.03)) - Math.Sin(phase);
            return hit.Force * Fade(t, 0.002) * Math.Exp(-t / 0.10) * (body + tine * 0.6);
        });
    }

    // Chime: a glass bar. Every partial is a close pair, so it shimmers instead of standing still.
    private static void StrikeGlass(Track track, Hit hit)
    {
        double f = Pitch(880, hit.Pitch);
        track.Ring(hit.Time, hit.Force, 0.0015, 0.2, 0,
            new(f * 0.9993, 0.6, 0.13), new(f * 1.0007, 0.6, 0.12), new(f * 0.5, 0.1, 0.03),
            new(f * 2.756, 0.17, 0.06), new(f * 2.761, 0.14, 0.055), new(f * 5.404, 0.06, 0.022));
        track.Noise(hit.Time, hit.Force * 0.12, 0.002, 2500, 9000);
    }

    // Pop: an air bubble closing in water. Its note rises as it shrinks.
    private static void StrikeDroplet(Track track, Hit hit)
    {
        double f = Pitch(480, hit.Pitch);
        track.Add(hit.Time, 0.16, (t, _) =>
        {
            double phase = 2 * Math.PI * f * (t + 4.5 * t * t);
            double tone = Math.Sin(phase) + 0.12 * Math.Sin(2 * phase) * Math.Exp(-t / 0.01);
            return hit.Force * Fade(t, 0.0012) * Math.Exp(-t / 0.026) * tone;
        });
        track.Noise(hit.Time, hit.Force * 0.2, 0.0025, 1500, 7000);
    }

    // Click: a keyboard key. The case gives the low "thock", the cap and switch the ticks above it.
    private static void StrikeKey(Track track, Hit hit)
    {
        double size = Pitch(1, hit.Pitch * 0.6);
        track.Ring(hit.Time, hit.Force, 0.0006, 0.1, 0.3,
            new(168 * size, 0.4, 0.018), new(391 * size, 0.5, 0.012), new(742 * size, 0.55, 0.010),
            new(1580 * size, 0.4, 0.007), new(2870 * size, 0.3, 0.005), new(4630 * size, 0.14, 0.003));
        track.Noise(hit.Time, hit.Force * 0.45, 0.003, 1200, 8000);
    }

    // Shutter: one click of the recorded camera, played slower for a larger part and faster for a smaller one.
    private static void StrikeShutter(Track track, Hit hit)
    {
        var click = LoadRecording("shutter-open.wav").AsSpan((int)(0.0217 * SampleRate)).ToArray();
        track.AddRecording(click, hit.Time, Pitch(1, hit.Pitch * 0.6), hit.Force);
        StrikeCameraBody(track, hit with { Force = hit.Force * 0.3 });
    }

    private static void StrikeCameraBody(Track track, Hit hit)
    {
        double size = Pitch(1, hit.Pitch * 0.5);
        track.Ring(hit.Time, hit.Force, 0.0008, 0.08, 0.4,
            new(137 * size, 0.12, 0.018), new(286 * size, 0.2, 0.012), new(655 * size, 0.6, 0.010), new(1180 * size, 0.45, 0.007));
    }

    // Arcade: a console's pulse wave with its stepped volume, built from harmonics so it never squeals.
    private static void StrikeChip(Track track, Hit hit)
    {
        double f = Pitch(659.26, hit.Pitch);
        int harmonics = Math.Min(16, (int)(10_000 / f));
        track.Add(hit.Time, 0.28, (t, _) =>
        {
            double step = Math.Floor(t * 60) / 60;
            double volume = Math.Round(15 * Math.Exp(-step / 0.055)) / 15;
            double duty = step < 0.03 ? 0.5 : 0.25;
            double wave = 0;
            for (int n = 1; n <= harmonics; n++)
                wave += Math.Sin(Math.PI * n * duty) / Math.Pow(n, 1.2) * Math.Cos(2 * Math.PI * n * f * t);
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

        /// <summary>A recording, with its sharpest treble turned down a little: a camera at arm's length, not at the ear.</summary>
        public void AddRecording(float[] recording, double start, double speed, double force)
        {
            double keep = 1 - Math.Exp(-2 * Math.PI * 4500 / SampleRate), low = 0;
            Add(start, (recording.Length - 1) / speed / SampleRate, (t, _) =>
            {
                if (t == 0)
                    low = 0;
                double at = t * SampleRate * speed;
                int i = Math.Min((int)at, recording.Length - 2);
                double sample = recording[i] + (recording[i + 1] - recording[i]) * (at - i);
                low += (sample - low) * keep;
                return force * Fade(t, 0.0005) * (low + (sample - low) * 0.4);
            });
        }

        /// <param name="width">How far apart the partials sit between left and right.</param>
        /// <param name="punch">How much higher the first few milliseconds are: what is struck hard gives a little, then settles.</param>
        public void Ring(double start, double force, double attack, double width, double punch, params Mode[] modes)
        {
            for (int m = 0; m < modes.Length; m++)
            {
                var mode = modes[m];
                double balance = (m % 2 == 0 ? 1 : -1) * width * Math.Min(m, 2) / 2;
                Add(start, Math.Min(0.6, mode.Decay * 8 + 0.01), (t, side) =>
                    force * mode.Level * (1 + balance * side) * Fade(t, attack) * Math.Exp(-t / mode.Decay) * Math.Sin(2 * Math.PI * mode.Frequency * (t + punch * 0.006 * (1 - Math.Exp(-t / 0.006)))));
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
                foreach (int delay in (int[])[487, 577, 673, 757, 853, 967, 1069, 1201])
                    AddEchoes(dry, wet, delay + side * 29);
                foreach (int delay in (int[])[337, 241, 149, 83])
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
                line[i % delay] = input[i] + dark * 0.66;
                output[i] += echo * 0.75;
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

        /// <summary>Evens out how loud packs and events sound, and ends in silence.</summary>
        public byte[] ToWav(double loudness)
        {
            const double targetLevel = 0.030, highestPeak = 0.5;
            // Ears add up about a fifth of a second.
            int window = Math.Min(length, SampleRate / 5);
            double peak = 1e-9, energy = 0, loudest = 1e-9;
            var heard = _sides.Select(AsHeard).ToArray();
            for (int i = 0; i < length; i++)
            {
                peak = Math.Max(peak, Math.Max(Math.Abs(_sides[0][i]), Math.Abs(_sides[1][i])));
                energy += heard[0][i] * heard[0][i] + heard[1][i] * heard[1][i];
                if (i >= window)
                    energy -= heard[0][i - window] * heard[0][i - window] + heard[1][i - window] * heard[1][i - window];
                loudest = Math.Max(loudest, energy);
            }

            double gain = Math.Min(targetLevel * loudness / Math.Sqrt(loudest / (2 * SampleRate / 5)), highestPeak / peak);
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

        /// <summary>The K weighting of ITU-R BS.1770 at 44.1 kHz: treble sounds louder than it measures, bass less loud.</summary>
        private static double[] AsHeard(double[] samples)
            => Filter(Filter(samples, 1.5308412300498355, -2.6509799951536985, 1.1690790799210682, -1.6636551132560204, 0.7125954280732254),
                1, -2, 1, -1.9891696736297957, 0.9891990357870394);

        private static double[] Filter(double[] input, double b0, double b1, double b2, double a1, double a2)
        {
            var output = new double[input.Length];
            double z1 = 0, z2 = 0;
            for (int i = 0; i < input.Length; i++)
            {
                double x = input[i], y = b0 * x + z1;
                z1 = b1 * x - a1 * y + z2;
                z2 = b2 * x - a2 * y;
                output[i] = y;
            }
            return output;
        }
    }
}
