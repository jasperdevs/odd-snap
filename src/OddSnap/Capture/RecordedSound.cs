using System.IO;
using NAudio.Wave;

namespace OddSnap.Capture;

/// <summary>
/// The sound of a recording, kept in step with its picture. Windows sends nothing while a PC is silent, so without
/// filling those gaps everything after one would play too early.
/// </summary>
internal sealed class RecordedSound : IDisposable
{
    /// <summary>Sound arrives up to a tenth of a second late; more than that is missing.</summary>
    private static readonly TimeSpan Tolerance = TimeSpan.FromMilliseconds(150);

    private readonly object _gate = new();
    private readonly WaveFileWriter _writer;
    private long _taken;
    private bool _disposed;

    // Without a buffer, so that everything that was written can be read back at once.
    public RecordedSound(string path, WaveFormat format)
        : this(new FileStream(path, FileMode.Create, FileAccess.ReadWrite, FileShare.Read, bufferSize: 0), format)
    {
    }

    public RecordedSound(Stream output, WaveFormat format)
    {
        _writer = new WaveFileWriter(output, format);
        Format = format;
        DataStart = output.Position;
    }

    public WaveFormat Format { get; }

    /// <summary>Where the sound begins in the file.</summary>
    public long DataStart { get; }

    /// <summary>How many bytes of sound there are so far.</summary>
    public long Length
    {
        get { lock (_gate) return _writer.Length; }
    }

    /// <summary>True when there was sound after all where <see cref="Take"/> had found none.</summary>
    public bool CameTooLate { get; private set; }

    /// <summary>
    /// Says how much of the sound until there can be read back. The reader takes the rest of it for silence.
    /// </summary>
    public long Take(long until)
    {
        lock (_gate)
        {
            _taken = Math.Max(_taken, until);
            return Math.Min(_writer.Length, until);
        }
    }

    /// <param name="recorded">How long the recording is at the end of this piece of sound.</param>
    public void Write(byte[] buffer, int count, TimeSpan recorded)
    {
        lock (_gate)
        {
            if (_disposed)
                return;

            WriteSilence(GetMissingBytes(_writer.Length, count, recorded, _writer.WaveFormat));
            CameTooLate |= _writer.Length < _taken;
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
