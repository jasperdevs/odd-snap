using System.Buffers.Binary;
using System.IO;
using System.Text;

namespace OddSnap.Capture;

/// <summary>
/// Hands uncompressed pictures to FFmpeg together with the moment they belong to, as a Matroska stream. Without
/// those moments every picture that was missed had to be sent again, which cost as much as a new one: a PC that
/// could not keep up only fell further behind.
/// </summary>
internal sealed class TimedFrameWriter
{
    private static readonly byte[] UnknownSize = [0x01, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF];

    private readonly Stream _output;

    public TimedFrameWriter(Stream output, int width, int height, int fps, bool nv12 = false)
    {
        _output = output;
        output.Write(Element(0x1A45DFA3, // EBML
            Element(0x4282, Encoding.ASCII.GetBytes("matroska")),
            Element(0x4287, Number(4)),
            Element(0x4285, Number(2))));
        output.Write([0x18, 0x53, 0x80, 0x67, .. UnknownSize]); // Segment, open until the recording stops
        output.Write(Element(0x1549A966, Element(0x2AD7B1, Number(1_000_000)))); // times are in milliseconds
        output.Write(Element(0x1654AE6B, Element(0xAE, // Tracks, TrackEntry
            Element(0xD7, Number(1)),
            Element(0x73C5, Number(1)),
            Element(0x83, Number(1)), // video
            Element(0x23E383, Number(1_000_000_000 / fps)), // how long a picture lasts, for the last one
            Element(0x86, Encoding.ASCII.GetBytes("V_UNCOMPRESSED")),
            Element(0xE0,
                Element(0xB0, Number(width)),
                Element(0xBA, Number(height)),
                Element(0x2EB524, Encoding.ASCII.GetBytes(nv12 ? "NV12" : "BGRA"))))));
    }

    public void Write(ReadOnlySpan<byte> pixels, TimeSpan time)
    {
        byte[] timestamp = Element(0xE7, Number((long)Math.Round(time.TotalMilliseconds)));
        byte[] block = [0xA3, .. Size(pixels.Length + 4), 0x81, 0, 0, 0x80]; // SimpleBlock: track 1, at the cluster's time, keyframe
        _output.Write([0x1F, 0x43, 0xB6, 0x75, .. Size(timestamp.Length + block.Length + pixels.Length), .. timestamp, .. block]);
        _output.Write(pixels);
    }

    private static byte[] Element(uint id, params byte[][] content)
    {
        byte[] body = content.SelectMany(part => part).ToArray();
        return [.. Number(id), .. Size(body.Length), .. body];
    }

    /// <summary>The bytes of a number without leading zeros.</summary>
    private static byte[] Number(long value)
    {
        Span<byte> bytes = stackalloc byte[8];
        BinaryPrimitives.WriteInt64BigEndian(bytes, value);
        int start = 0;
        while (start < 7 && bytes[start] == 0)
            start++;
        return bytes[start..].ToArray();
    }

    private static byte[] Size(long value)
    {
        var bytes = new byte[8];
        BinaryPrimitives.WriteInt64BigEndian(bytes, value);
        bytes[0] = 0x01; // the size takes 8 bytes
        return bytes;
    }
}
