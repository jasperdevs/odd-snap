using System.Drawing;
using System.Drawing.Imaging;
using System.Numerics;
using System.Runtime.InteropServices;
using OddSnap.Native;

namespace OddSnap.Capture;

/// <summary>
/// Copies a piece of the screen into memory of its own, and from there into a bitmap.
/// Drawing the screen straight onto a bitmap that can be see-through goes wrong: to tell where something was
/// drawn, GDI+ first fills the bitmap with one marker color, #0D0B0C. Every screen pixel of exactly that color
/// then counts as not drawn and stays see-through, which showed as light dots in dark pictures.
/// </summary>
internal sealed class GdiScreenReader : IDisposable
{
    private readonly Size _size;
    private readonly IntPtr _dc;
    private readonly IntPtr _picture;
    private readonly IntPtr _previous;
    private readonly IntPtr _pixels;

    public GdiScreenReader(Size size)
    {
        _size = size;
        // A negative height puts the first row at the top, like a bitmap.
        var header = new Gdi32.BITMAPINFOHEADER
        {
            biSize = Marshal.SizeOf<Gdi32.BITMAPINFOHEADER>(),
            biWidth = size.Width,
            biHeight = -size.Height,
            biPlanes = 1,
            biBitCount = 32,
        };
        _dc = Gdi32.CreateCompatibleDC(IntPtr.Zero);
        _picture = Gdi32.CreateDIBSection(IntPtr.Zero, ref header, 0, out _pixels, IntPtr.Zero, 0);
        if (_dc == IntPtr.Zero || _picture == IntPtr.Zero)
        {
            Dispose();
            throw new InvalidOperationException("Screen capture failed (no memory for the picture).");
        }

        _previous = Gdi32.SelectObject(_dc, _picture);
    }

    /// <summary>The memory picture, for drawing more onto it, like the pointer.</summary>
    public IntPtr Dc => _dc;

    /// <summary>Reads the screen at <paramref name="from"/>. <paramref name="source"/> is the screen's DC.</summary>
    public void Read(IntPtr source, Point from, int rasterOperation)
    {
        if (!Gdi32.BitBlt(_dc, 0, 0, _size.Width, _size.Height, source, from.X, from.Y, rasterOperation))
            throw new InvalidOperationException("Screen capture failed (BitBlt returned false).");
    }

    /// <summary>Every pixel as it was read, and none of them see-through: the screen has no transparency.</summary>
    public unsafe void CopyTo(Bitmap bitmap)
    {
        var data = bitmap.LockBits(new Rectangle(Point.Empty, _size), ImageLockMode.WriteOnly, PixelFormat.Format32bppArgb);
        try
        {
            for (int row = 0; row < _size.Height; row++)
            {
                var from = new ReadOnlySpan<uint>((uint*)_pixels + (long)row * _size.Width, _size.Width);
                var to = new Span<uint>((byte*)data.Scan0 + (long)row * data.Stride, _size.Width);
                MakeOpaque(from, to);
            }
        }
        finally
        {
            bitmap.UnlockBits(data);
        }
    }

    private static void MakeOpaque(ReadOnlySpan<uint> from, Span<uint> to)
    {
        var opaque = new Vector<uint>(0xFF000000);
        int x = 0;
        for (; x <= from.Length - Vector<uint>.Count; x += Vector<uint>.Count)
            (new Vector<uint>(from[x..]) | opaque).CopyTo(to[x..]);
        for (; x < from.Length; x++)
            to[x] = from[x] | 0xFF000000;
    }

    public void Dispose()
    {
        if (_dc != IntPtr.Zero)
        {
            if (_previous != IntPtr.Zero)
                Gdi32.SelectObject(_dc, _previous);
            Gdi32.DeleteDC(_dc);
        }

        if (_picture != IntPtr.Zero)
            Gdi32.DeleteObject(_picture);
    }
}
