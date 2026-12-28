using System.Drawing;
using OddSnap.Native;

namespace OddSnap.Capture;

/// <summary>
/// Keeps a GDI copy of an opaque bitmap selected into a memory DC so the overlay
/// can repaint its background with BitBlt. GDI+ DrawImage converts every pixel
/// on each paint (~4-5 ms for a 2560x1440 frame); BitBlt is a plain copy (~1 ms).
/// The GDI copy is rebuilt only when the source bitmap object changes.
/// </summary>
internal sealed class GdiBlitSource : IDisposable
{
    private const int SrcCopy = 0x00CC0020;

    private Bitmap? _source;
    private IntPtr _hBitmap;
    private IntPtr _memDc;
    private IntPtr _previousObject;
    private GdiScreenReader? _screen;
    private Size _drawnSize;

    /// <summary>Copies <paramref name="rect"/> of <paramref name="source"/> onto <paramref name="g"/>.</summary>
    public void Blit(Graphics g, Bitmap source, Rectangle rect)
    {
        if (rect.Width <= 0 || rect.Height <= 0)
            return;

        if (!ReferenceEquals(source, _source) || _memDc == IntPtr.Zero)
            Rebuild(source);

        Blit(g, rect);
    }

    /// <summary>For a picture that is not a bitmap: what is drawn on this goes straight into the GDI memory. It starts as whatever was there.</summary>
    public Graphics Draw(Size size)
    {
        if (_drawnSize != size)
        {
            Release();
            _screen = new GdiScreenReader(size);
            _memDc = _screen.Dc;
            _drawnSize = size;
        }

        return Graphics.FromHdc(_memDc);
    }

    /// <summary>Copies <paramref name="rect"/> of what was drawn onto <paramref name="g"/>.</summary>
    public void Blit(Graphics g, Rectangle rect)
    {
        var hdc = g.GetHdc();
        try
        {
            Gdi32.BitBlt(hdc, rect.X, rect.Y, rect.Width, rect.Height, _memDc, rect.X, rect.Y, SrcCopy);
        }
        finally
        {
            g.ReleaseHdc(hdc);
        }
    }

    private void Rebuild(Bitmap source)
    {
        Release();
        // A fresh picture of the screen is still in the GDI memory it was read into.
        if (GdiScreenReader.TryTake(source, out var screen))
        {
            _screen = screen;
            _memDc = screen.Dc;
            _source = source;
            return;
        }

        _hBitmap = source.GetHbitmap();
        _memDc = Gdi32.CreateCompatibleDC(IntPtr.Zero);
        _previousObject = Gdi32.SelectObject(_memDc, _hBitmap);
        _source = source;
    }

    private void Release()
    {
        if (_screen is not null)
        {
            _screen.Dispose();
            _screen = null;
            _memDc = IntPtr.Zero;
        }

        if (_memDc != IntPtr.Zero)
        {
            Gdi32.SelectObject(_memDc, _previousObject);
            Gdi32.DeleteDC(_memDc);
            _memDc = IntPtr.Zero;
        }

        if (_hBitmap != IntPtr.Zero)
        {
            Gdi32.DeleteObject(_hBitmap);
            _hBitmap = IntPtr.Zero;
        }

        _source = null;
        _drawnSize = Size.Empty;
    }

    public void Dispose() => Release();
}
