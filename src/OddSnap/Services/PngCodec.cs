using System.Buffers.Binary;
using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using System.IO.Compression;

namespace OddSnap.Services;

/// <summary>
/// Writes PNG pictures two to three times as fast as Windows' own drawing code, which every copy and preview of a
/// screenshot waits for. Nothing is lost: it is the same picture, only packed differently.
/// </summary>
internal static class PngCodec
{
    private static readonly byte[] Signature = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];

    /// <summary>What Windows writes too: ordinary screen colors (sRGB, gAMA).</summary>
    private static readonly byte[] ScreenColors = Convert.FromHexString(
        "0000000173524742" + "00AECE1CE9" +
        "0000000467414D41" + "0000B18F0BFC6105");

    /// <param name="keepInches">Write how many pixels of this picture go in an inch. Otherwise that is always 96, so that
    /// a program that goes by it pastes the picture at the usual size.</param>
    public static void Write(Bitmap bitmap, Stream output, bool keepInches = false)
    {
        var (across, down) = keepInches ? (bitmap.HorizontalResolution, bitmap.VerticalResolution) : (96f, 96f);
        var data = bitmap.LockBits(new Rectangle(0, 0, bitmap.Width, bitmap.Height), ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
        try
        {
            var (seeThrough, flat) = Inspect(data);
            int size = seeThrough ? 4 : 3;
            // Each processor packs a part of the rows. The parts simply follow each other in the file.
            int count = Math.Clamp(Math.Min(Environment.ProcessorCount, data.Height / 64), 1, 12);
            var parts = new Part[count];
            // Windows and text pack best as they are; for photos, video and games, the difference between
            // neighboring pixels packs to half the size.
            Parallel.For(0, count, i => parts[i] = Pack(data, data.Height * i / count, data.Height * (i + 1) / count, size, difference: !flat, last: i == count - 1));

            Span<byte> header = stackalloc byte[4 + 13];
            "IHDR"u8.CopyTo(header);
            BinaryPrimitives.WriteInt32BigEndian(header[4..], data.Width);
            BinaryPrimitives.WriteInt32BigEndian(header[8..], data.Height);
            header[12] = 8;
            header[13] = (byte)(seeThrough ? 6 : 2);

            output.Write(Signature);
            WriteChunk(output, header);
            output.Write(ScreenColors);
            Span<byte> inches = stackalloc byte[4 + 9];
            "pHYs"u8.CopyTo(inches);
            BinaryPrimitives.WriteInt32BigEndian(inches[4..], (int)Math.Round(across / 0.0254));
            BinaryPrimitives.WriteInt32BigEndian(inches[8..], (int)Math.Round(down / 0.0254));
            inches[12] = 1; // to the meter
            WriteChunk(output, inches);
            uint sum = 1;
            foreach (var part in parts)
            {
                WriteChunk(output, part.Chunk, part.Check);
                sum = Join(sum, part.Sum, part.Bytes);
            }

            Span<byte> end = stackalloc byte[4 + 4];
            "IDAT"u8.CopyTo(end);
            BinaryPrimitives.WriteUInt32BigEndian(end[4..], sum);
            WriteChunk(output, end);
            WriteChunk(output, "IEND"u8);
        }
        finally
        {
            bitmap.UnlockBits(data);
        }
    }

    /// <param name="Chunk">"IDAT" and the packed rows.</param>
    /// <param name="Check">The check number of the chunk.</param>
    /// <param name="Sum">The check sum (Adler-32) of the rows before they were packed, as if nothing came before them.</param>
    private readonly record struct Part(ArraySegment<byte> Chunk, uint Check, uint Sum, long Bytes);

    /// <summary>Packs some of the rows. Each starts with how it is written, then come its pixels, red first.</summary>
    /// <param name="difference">Write how each pixel differs from the one before it (PNG's "Sub").</param>
    private static unsafe Part Pack(BitmapData data, int top, int bottom, int size, bool difference, bool last)
    {
        var packed = new MemoryStream();
        packed.Write("IDAT"u8);
        if (top == 0)
            packed.Write([0x78, 0x01]); // what packed data starts with

        var row = new byte[1 + data.Width * size];
        row[0] = (byte)(difference ? 1 : 0);
        uint sum = 1;
        int length;
        using (var zip = new DeflateStream(packed, new ZLibCompressionOptions { CompressionLevel = difference ? 2 : 3 }, leaveOpen: true))
        {
            fixed (byte* start = row)
            {
                for (int y = top; y < bottom; y++)
                {
                    byte* from = (byte*)data.Scan0 + (long)y * data.Stride, to = start + 1;
                    byte red = 0, green = 0, blue = 0, solid = 0;
                    for (int x = 0; x < data.Width; x++, from += 4, to += size)
                    {
                        to[0] = (byte)(from[2] - red);
                        to[1] = (byte)(from[1] - green);
                        to[2] = (byte)(from[0] - blue);
                        if (size == 4)
                            to[3] = (byte)(from[3] - solid);
                        if (difference)
                            (red, green, blue, solid) = (from[2], from[1], from[0], from[3]);
                    }

                    sum = Add(sum, row);
                    zip.Write(row);
                }
            }

            zip.Flush(); // ends on a whole byte, so that the next part can follow
            length = (int)packed.Length;
        }

        // Closing it wrote the mark that nothing follows, which is only true for the last part.
        var chunk = new ArraySegment<byte>(packed.GetBuffer(), 0, last ? (int)packed.Length : length);
        return new Part(chunk, Check(chunk), sum, (long)row.Length * (bottom - top));
    }

    private const uint SumBase = 65521;

    private static uint Add(uint sum, ReadOnlySpan<byte> bytes)
    {
        uint low = sum & 0xFFFF, high = sum >> 16;
        while (!bytes.IsEmpty)
        {
            var some = bytes[..Math.Min(bytes.Length, 5552)]; // more could overflow
            foreach (byte value in some)
                high += low += value;
            low %= SumBase;
            high %= SumBase;
            bytes = bytes[some.Length..];
        }

        return high << 16 | low;
    }

    /// <summary>The check sum of two parts that follow each other.</summary>
    private static uint Join(uint first, uint second, long secondBytes)
    {
        ulong bytes = (ulong)(secondBytes % SumBase), low = first & 0xFFFF;
        ulong joinedLow = (low + (second & 0xFFFF) + SumBase - 1) % SumBase;
        ulong joinedHigh = ((first >> 16) + (second >> 16) + bytes * low + SumBase * 2 - bytes) % SumBase;
        return (uint)(joinedHigh << 16 | joinedLow);
    }

    /// <param name="nameAndData">Its four letters, and what follows them.</param>
    private static void WriteChunk(Stream output, ReadOnlySpan<byte> nameAndData) => WriteChunk(output, nameAndData, Check(nameAndData));

    private static void WriteChunk(Stream output, ReadOnlySpan<byte> nameAndData, uint check)
    {
        Span<byte> number = stackalloc byte[4];
        BinaryPrimitives.WriteInt32BigEndian(number, nameAndData.Length - 4);
        output.Write(number);
        output.Write(nameAndData);
        BinaryPrimitives.WriteUInt32BigEndian(number, check);
        output.Write(number);
    }

    /// <summary>The check number (CRC-32) at the end of each part, four bytes at a time.</summary>
    private static uint Check(ReadOnlySpan<byte> bytes)
    {
        uint check = uint.MaxValue;
        for (; bytes.Length >= 4; bytes = bytes[4..])
        {
            check ^= BinaryPrimitives.ReadUInt32LittleEndian(bytes);
            check = CheckTable[768 + (check & 255)] ^ CheckTable[512 + (check >> 8 & 255)] ^ CheckTable[256 + (check >> 16 & 255)] ^ CheckTable[check >> 24];
        }

        foreach (byte value in bytes)
            check = CheckTable[(check ^ value) & 255] ^ check >> 8;
        return ~check;
    }

    private static readonly uint[] CheckTable = MakeCheckTable();

    private static uint[] MakeCheckTable()
    {
        var table = new uint[4 * 256];
        for (uint i = 0; i < table.Length; i++)
        {
            uint value = i < 256 ? i : table[i - 256];
            for (int bit = 0; bit < 8; bit++)
                value = (value & 1) != 0 ? 0xEDB88320 ^ value >> 1 : value >> 1;
            table[i] = value;
        }

        return table;
    }

    /// <summary>Whether any pixel is see-through, and whether most pixels are the same as the one next to them.</summary>
    private static unsafe (bool SeeThrough, bool Flat) Inspect(BitmapData data)
    {
        const uint opaque = 0xFF000000;
        bool seeThrough = false;
        long same = 0, compared = 0;
        for (int y = 0; y < data.Height; y++)
        {
            var row = new ReadOnlySpan<uint>((byte*)data.Scan0 + (long)y * data.Stride, data.Width);
            if (!seeThrough)
            {
                uint all = opaque;
                foreach (var pixel in row)
                    all &= pixel;
                seeThrough = all != opaque;
            }

            if (y % 16 != 0)
                continue;
            for (int x = 1; x < row.Length; x++)
                if (row[x] == row[x - 1])
                    same++;
            compared += row.Length - 1;
        }

        return (seeThrough, same * 2 >= compared);
    }
}
