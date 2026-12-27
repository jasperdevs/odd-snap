using System.Drawing;
using System.Drawing.Imaging;
using OddSnap.Native;

namespace OddSnap.Capture;

/// <summary>
/// A picture that GDI+ draws on and GDI copies to the window, both from the same memory. Changing a part of it
/// costs only that part, where a bitmap would first have to be copied to GDI as a whole.
/// </summary>
internal sealed class GdiPicture : IDisposable
{
    /// <summary>GDI+ draws a part of a line or shape exactly as in the whole.</summary>
    public const bool CutsShapes = true;

    private const int SrcCopy = 0x00CC0020;
    private readonly GdiScreenReader _memory;

    public GdiPicture(Size size)
    {
        _memory = new GdiScreenReader(size);
        try
        {
            Bitmap = new Bitmap(size.Width, size.Height, size.Width * 4, PixelFormat.Format32bppPArgb, _memory.Pixels);
        }
        catch
        {
            _memory.Dispose();
            throw;
        }
    }

    /// <summary>Its memory is freed with this picture. A clone of all of it still shares that memory.</summary>
    public Bitmap Bitmap { get; }

    /// <summary>Copies <paramref name="rect"/> onto the same place of <paramref name="g"/>.</summary>
    public void Blit(Graphics g, Rectangle rect)
    {
        if (rect.Width <= 0 || rect.Height <= 0)
            return;

        var hdc = g.GetHdc();
        try
        {
            Gdi32.BitBlt(hdc, rect.X, rect.Y, rect.Width, rect.Height, _memory.Dc, rect.X, rect.Y, SrcCopy);
            // GDI may still wait with it, while GDI+ is about to draw into that memory.
            Gdi32.GdiFlush();
        }
        finally
        {
            g.ReleaseHdc(hdc);
        }
    }

    public void Dispose()
    {
        Bitmap.Dispose();
        _memory.Dispose();
    }
}
