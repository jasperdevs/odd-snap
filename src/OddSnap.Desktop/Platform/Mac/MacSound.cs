using System.Collections.Concurrent;
using System.IO;
using System.Runtime.InteropServices;
using NAudio.Wave;
using OddSnap.Services;

namespace OddSnap.Platform.Mac;

/// <summary>Sound on macOS, through its audio queues.</summary>
internal sealed unsafe class MacSound : ISoundStream
{
    private const int Buffers = 4;

    private readonly bool _plays;
    private readonly BlockingCollection<IntPtr> _ready = [];
    private readonly GCHandle _self;
    private readonly int _size;
    private IntPtr _queue, _current;
    private int _used;
    private bool _started;

    public static ISoundStream Open(SoundSource source, WaveFormat format, string? device)
        => source == SoundSource.Desktop ? new MacDesktopSound(format) : new MacSound(source == SoundSource.Speaker, format, device);

    private MacSound(bool plays, WaveFormat format, string? device)
    {
        _plays = plays;
        _self = GCHandle.Alloc(this);
        _size = format.AverageBytesPerSecond / 50 / format.BlockAlign * format.BlockAlign;
        const uint linearPcm = 0x6C70636D, signedPacked = 0x4 | 0x8;
        var description = new StreamDescription
        {
            SampleRate = format.SampleRate,
            FormatId = linearPcm,
            FormatFlags = signedPacked,
            BytesPerPacket = (uint)format.BlockAlign,
            FramesPerPacket = 1,
            BytesPerFrame = (uint)format.BlockAlign,
            ChannelsPerFrame = (uint)format.Channels,
            BitsPerChannel = (uint)format.BitsPerSample
        };
        Check(plays
            ? AudioQueueNewOutput(ref description, &Played, GCHandle.ToIntPtr(_self), 0, 0, 0, out _queue)
            : AudioQueueNewInput(ref description, &Recorded, GCHandle.ToIntPtr(_self), 0, 0, 0, out _queue));
        if (device is not null)
        {
            const uint currentDevice = 0x61716364; // 'aqcd'
            ObjC.Pool(() =>
            {
                var name = ObjC.Text(device);
                AudioQueueSetProperty(_queue, currentDevice, &name, (uint)sizeof(IntPtr));
            });
        }

        for (int i = 0; i < Buffers; i++)
        {
            Check(AudioQueueAllocateBuffer(_queue, (uint)_size, out var buffer));
            if (plays)
                _ready.Add(buffer);
            else
                Check(AudioQueueEnqueueBuffer(_queue, buffer, 0, 0));
        }

        if (!plays)
            Check(AudioQueueStart(_queue, 0));
    }

    private static void Check(int status)
    {
        if (status != 0)
            throw new IOException($"macOS sound error {status}.");
    }

    [UnmanagedCallersOnly]
    private static void Played(IntPtr self, IntPtr queue, IntPtr buffer) => ((MacSound)GCHandle.FromIntPtr(self).Target!)._ready.Add(buffer);

    [UnmanagedCallersOnly]
    private static void Recorded(IntPtr self, IntPtr queue, IntPtr buffer, IntPtr time, uint packets, IntPtr descriptions) => ((MacSound)GCHandle.FromIntPtr(self).Target!)._ready.Add(buffer);

    public void Read(byte[] target)
    {
        for (int done = 0; done < target.Length;)
        {
            if (_current == 0)
            {
                // Silence arrives as sound too, so a long wait means that the microphone is gone.
                if (!_ready.TryTake(out _current, TimeSpan.FromSeconds(3)))
                    throw new IOException("The microphone stopped.");
                _used = 0;
            }

            var buffer = (QueueBuffer*)_current;
            int count = Math.Min(target.Length - done, (int)buffer->Length - _used);
            Marshal.Copy(buffer->Data + _used, target, done, count);
            done += count;
            _used += count;
            if (_used >= buffer->Length)
            {
                Check(AudioQueueEnqueueBuffer(_queue, _current, 0, 0));
                _current = 0;
            }
        }
    }

    public void Write(byte[] source, int count)
    {
        for (int done = 0; done < count;)
        {
            if (!_ready.TryTake(out var next, TimeSpan.FromSeconds(3)))
                throw new IOException("The speaker stopped.");
            var buffer = (QueueBuffer*)next;
            int part = Math.Min(count - done, _size);
            Marshal.Copy(source, done, buffer->Data, part);
            buffer->Length = (uint)part;
            Check(AudioQueueEnqueueBuffer(_queue, next, 0, 0));
            done += part;
            if (!_started)
            {
                _started = true;
                Check(AudioQueueStart(_queue, 0));
            }
        }
    }

    public void Drain()
    {
        AudioQueueFlush(_queue);
        for (int waited = 0; _ready.Count < Buffers && waited < 2000; waited += 10)
            Thread.Sleep(10);
        Thread.Sleep(60); // given back means handed over, not heard
    }

    public void Clear()
    {
        if (!_started)
            return;
        _started = false;
        AudioQueueStop(_queue, 1);
    }

    public void Dispose()
    {
        if (_queue == 0)
            return;
        AudioQueueDispose(_queue, 1);
        _queue = 0;
        _self.Free();
    }

    public static List<AudioService.AudioDevice> List(bool input) => MacDesktopSound.List(input);

    [StructLayout(LayoutKind.Sequential)]
    private struct StreamDescription
    {
        public double SampleRate;
        public uint FormatId, FormatFlags, BytesPerPacket, FramesPerPacket, BytesPerFrame, ChannelsPerFrame, BitsPerChannel, Reserved;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct QueueBuffer
    {
        public uint Capacity;
        public IntPtr Data;
        public uint Length;
    }

    private const string AudioToolbox = "/System/Library/Frameworks/AudioToolbox.framework/AudioToolbox";
    [DllImport(AudioToolbox)] private static extern int AudioQueueNewOutput(ref StreamDescription format, delegate* unmanaged<IntPtr, IntPtr, IntPtr, void> callback, IntPtr data, IntPtr runLoop, IntPtr mode, uint flags, out IntPtr queue);
    [DllImport(AudioToolbox)] private static extern int AudioQueueNewInput(ref StreamDescription format, delegate* unmanaged<IntPtr, IntPtr, IntPtr, IntPtr, uint, IntPtr, void> callback, IntPtr data, IntPtr runLoop, IntPtr mode, uint flags, out IntPtr queue);
    [DllImport(AudioToolbox)] private static extern int AudioQueueAllocateBuffer(IntPtr queue, uint size, out IntPtr buffer);
    [DllImport(AudioToolbox)] private static extern int AudioQueueEnqueueBuffer(IntPtr queue, IntPtr buffer, uint count, IntPtr descriptions);
    [DllImport(AudioToolbox)] private static extern int AudioQueueStart(IntPtr queue, IntPtr time);
    [DllImport(AudioToolbox)] private static extern int AudioQueueStop(IntPtr queue, byte immediately);
    [DllImport(AudioToolbox)] private static extern int AudioQueueFlush(IntPtr queue);
    [DllImport(AudioToolbox)] private static extern int AudioQueueDispose(IntPtr queue, byte immediately);
    [DllImport(AudioToolbox)] private static extern int AudioQueueSetProperty(IntPtr queue, uint property, void* data, uint size);
}
