using System.IO;
using System.Runtime.InteropServices;
using System.Text.Json;
using NAudio.Wave;
using OddSnap.Services;

namespace OddSnap.Platform.Linux;

/// <summary>Sound on Linux. PipeWire, which most have by now, answers to PulseAudio's library too.</summary>
internal sealed class PulseSound : ISoundStream
{
    private IntPtr _stream;

    public PulseSound(SoundSource source, WaveFormat format, string? device)
    {
        bool plays = source == SoundSource.Speaker;
        // What a speaker plays can be listened to at its monitor.
        string? from = source == SoundSource.Desktop ? device ?? "@DEFAULT_MONITOR@" : device;
        var sample = new SampleSpec { Format = format.BitsPerSample == 16 ? 3 : throw new NotSupportedException(), Rate = (uint)format.SampleRate, Channels = (byte)format.Channels };
        uint delay = (uint)(format.AverageBytesPerSecond / 25);
        var buffering = new BufferAttributes { MaxLength = uint.MaxValue, TargetLength = plays ? delay * 3 : uint.MaxValue, PreBuffer = uint.MaxValue, MinRequest = uint.MaxValue, FragmentSize = plays ? uint.MaxValue : delay / 2 };
        _stream = pa_simple_new(null, "OddSnap", plays ? 1 : 2, from, plays ? "Sounds" : "Recording", ref sample, IntPtr.Zero, ref buffering, out int error);
        if (_stream == 0)
            throw Problem(error);
    }

    private static IOException Problem(int error) => new(Marshal.PtrToStringUTF8(pa_strerror(error)) ?? $"PulseAudio error {error}.");

    public unsafe void Read(byte[] buffer)
    {
        fixed (byte* data = buffer)
            if (pa_simple_read(_stream, data, (nuint)buffer.Length, out int error) < 0)
                throw Problem(error);
    }

    public unsafe void Write(byte[] buffer, int count)
    {
        fixed (byte* data = buffer)
            if (pa_simple_write(_stream, data, (nuint)count, out int error) < 0)
                throw Problem(error);
    }

    public void Drain() => pa_simple_drain(_stream, out _);
    public void Clear() => pa_simple_flush(_stream, out _);

    public void Dispose()
    {
        if (_stream != 0)
            pa_simple_free(_stream);
        _stream = 0;
    }

    /// <summary>The library has no simple way to ask for these. The tool that comes with it has.</summary>
    public static List<AudioService.AudioDevice> List(bool input)
    {
        var devices = new List<AudioService.AudioDevice>();
        if (Programs.Find("pactl") is not { } pactl)
            return devices;
        var result = ProcessRunner.RunAsync(pactl, ["-f", "json", "list", input ? "sources" : "sinks"], CancellationToken.None).GetAwaiter().GetResult();
        if (result.ExitCode != 0)
            return devices;
        using var json = JsonDocument.Parse(result.StdOut);
        foreach (var device in json.RootElement.EnumerateArray())
        {
            string name = device.GetProperty("name").GetString() ?? "", description = device.GetProperty("description").GetString() ?? name;
            if (input && name.EndsWith(".monitor", StringComparison.Ordinal))
                continue;
            devices.Add(new AudioService.AudioDevice(input ? name : name + ".monitor", description, input));
        }

        return devices;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct SampleSpec
    {
        public int Format;
        public uint Rate;
        public byte Channels;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct BufferAttributes
    {
        public uint MaxLength, TargetLength, PreBuffer, MinRequest, FragmentSize;
    }

    private const string Simple = "libpulse-simple.so.0", Pulse = "libpulse.so.0";
    [DllImport(Simple)] private static extern IntPtr pa_simple_new([MarshalAs(UnmanagedType.LPUTF8Str)] string? server, [MarshalAs(UnmanagedType.LPUTF8Str)] string name, int direction, [MarshalAs(UnmanagedType.LPUTF8Str)] string? device, [MarshalAs(UnmanagedType.LPUTF8Str)] string stream, ref SampleSpec sample, IntPtr channels, ref BufferAttributes buffering, out int error);
    [DllImport(Simple)] private static extern unsafe int pa_simple_read(IntPtr stream, byte* data, nuint length, out int error);
    [DllImport(Simple)] private static extern unsafe int pa_simple_write(IntPtr stream, byte* data, nuint length, out int error);
    [DllImport(Simple)] private static extern int pa_simple_drain(IntPtr stream, out int error);
    [DllImport(Simple)] private static extern int pa_simple_flush(IntPtr stream, out int error);
    [DllImport(Simple)] private static extern void pa_simple_free(IntPtr stream);
    [DllImport(Pulse)] private static extern IntPtr pa_strerror(int error);
}
