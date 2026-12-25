using System.IO;
using NAudio.Wave;

namespace OddSnap.Capture;

/// <summary>
/// The sound of a recording, kept in step with its picture. Windows sends nothing while a PC is silent, so without
/// filling those gaps everything after one would play too early.
/// </summary>
internal sealed class RecordedSound(Stream output, WaveFormat format) : IDisposable
{
    /// <summary>Sound arrives up to a tenth of a second late; more than that is missing.</summary>
    private static readonly TimeSpan Tolerance = TimeSpan.FromMilliseconds(150);

    private readonly object _gate = new();
    private readonly WaveFileWriter _writer = new(output, format);
    private bool _disposed;

    public RecordedSound(string path, WaveFormat format)
        : this(new FileStream(path, FileMode.Create, FileAccess.ReadWrite, FileShare.Read), format)
    {
    }

    /// <param name="recorded">How long the recording is at the end of this piece of sound.</param>
    public void Write(byte[] buffer, int count, TimeSpan recorded)
    {
        lock (_gate)
        {
            if (_disposed)
                return;

            WriteSilence(GetMissingBytes(_writer.Length, count, recorded, _writer.WaveFormat));
            _writer.Write(buffer, 0, count);
        }
    }

    internal static long GetMissingBytes(long written, int count, TimeSpan recorded, WaveFormat format)
    {
        long expected = (long)(recorded.TotalSeconds * format.AverageBytesPerSecond);
        long missing = expected - written - count;
        // A device begins a moment after the picture. Its first piece holds everything since then, so what is missing
        // before it is known exactly, and leaving it out would keep the sound early to the end.
        if (written == 0 && missing > 0)
            return missing / format.BlockAlign * format.BlockAlign;
        return missing > Tolerance.TotalSeconds * format.AverageBytesPerSecond
            ? missing / format.BlockAlign * format.BlockAlign
            : 0;
    }

    private void WriteSilence(long bytes)
    {
        var silence = new byte[(int)Math.Min(bytes, 1 << 16)];
        for (; bytes > 0; bytes -= silence.Length)
            _writer.Write(silence, 0, (int)Math.Min(bytes, silence.Length));
    }

    public void Dispose()
    {
        lock (_gate)
        {
            _disposed = true;
            _writer.Dispose();
        }
    }
}
