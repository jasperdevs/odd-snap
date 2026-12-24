using System.Collections.Concurrent;
using System.IO;
using System.Runtime.InteropServices;
using NAudio.Wave;
using OddSnap.Services;

namespace OddSnap.Platform.Mac;

/// <summary>What the Mac plays, for a recording. It comes with the pictures of the screen, which the user already allowed.</summary>
internal sealed unsafe class MacDesktopSound : ISoundStream
{
    private readonly BlockingCollection<byte[]> _parts = new(200);
    private readonly IDisposable _stream;
    private byte[] _current = [];
    private int _used;

    public MacDesktopSound(WaveFormat format)
    {
        int channels = format.Channels;
        _stream = MacScreen.OpenSound(format.SampleRate, (left, right, count) =>
        {
            var part = new byte[count * channels * 2];
            var samples = MemoryMarshal.Cast<byte, short>(part);
            float* first = (float*)left, second = (float*)right;
            for (int i = 0; i < count; i++)
                for (int channel = 0; channel < channels; channel++)
                    samples[i * channels + channel] = (short)Math.Clamp((channel == 0 ? first : second)[i] * 32767f, short.MinValue, short.MaxValue);
            _parts.TryAdd(part);
        });
    }

    public void Read(byte[] buffer)
    {
        for (int done = 0; done < buffer.Length;)
        {
            if (_used == _current.Length)
            {
                if (!_parts.TryTake(out var next, TimeSpan.FromSeconds(3)))
                    throw new IOException("The sound of the Mac stopped.");
                (_current, _used) = (next, 0);
            }

            int count = Math.Min(buffer.Length - done, _current.Length - _used);
            Array.Copy(_current, _used, buffer, done, count);
            done += count;
            _used += count;
        }
    }

    public void Write(byte[] buffer, int count) => throw new NotSupportedException();
    public void Drain() { }
    public void Clear() { }
    public void Dispose() => _stream.Dispose();

    /// <summary>The speakers or microphones that are connected.</summary>
    public static List<AudioService.AudioDevice> List(bool input)
    {
        const uint system = 1, devices = 0x64657623, streams = 0x73746D23, name = 0x6C6E616D, id = 0x75696420, global = 0x676C6F62;
        uint scope = input ? 0x696E7074u : 0x6F757470u;
        var all = new Address(devices, global, 0);
        if (AudioObjectGetPropertyDataSize(system, &all, 0, 0, out uint size) != 0)
            return [];
        var found = new uint[size / 4];
        fixed (uint* first = found)
            if (AudioObjectGetPropertyData(system, &all, 0, 0, ref size, first) != 0)
                return [];

        var list = new List<AudioService.AudioDevice>();
        foreach (uint device in found)
        {
            var itsStreams = new Address(streams, scope, 0);
            if (AudioObjectGetPropertyDataSize(device, &itsStreams, 0, 0, out uint count) == 0 && count > 0 && Read(device, id) is { } unique)
                list.Add(new AudioService.AudioDevice(unique, Read(device, name) ?? unique, input));
        }

        return list;

        static string? Read(uint device, uint property)
        {
            var address = new Address(property, global, 0);
            nint text = 0;
            uint length = (uint)sizeof(nint);
            if (AudioObjectGetPropertyData(device, &address, 0, 0, ref length, &text) != 0 || text == 0)
                return null;
            nint found = text;
            string? value = ObjC.Pool(() => ObjC.Text(found));
            ObjC.Release(found);
            return value;
        }
    }

    [StructLayout(LayoutKind.Sequential)]
    private record struct Address(uint Property, uint Scope, uint Element);

    private const string CoreAudio = "/System/Library/Frameworks/CoreAudio.framework/CoreAudio";
    [DllImport(CoreAudio)] private static extern int AudioObjectGetPropertyDataSize(uint target, Address* address, uint qualifierSize, nint qualifier, out uint size);
    [DllImport(CoreAudio)] private static extern int AudioObjectGetPropertyData(uint target, Address* address, uint qualifierSize, nint qualifier, ref uint size, void* data);
}
