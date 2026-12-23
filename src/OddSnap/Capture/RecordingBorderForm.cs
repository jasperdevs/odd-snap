using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Windows.Forms;
using OddSnap.Helpers;
using OddSnap.Native;

namespace OddSnap.Capture;

internal sealed class RecordingBorderForm : ScreenPixelForm
{
    private readonly Rectangle _recordingScreenBounds;
    private readonly int _pad;
    private readonly Color _color;
    private Bitmap? _surface;
    private Graphics? _surfaceGraphics;

    /// <param name="color">Red while recording, white while collecting scrolling frames.</param>
    public RecordingBorderForm(Rectangle recordingScreenBounds, Color color)
    {
        _color = color;
        _recordingScreenBounds = recordingScreenBounds;
        _pad = UiChrome.ScaleInt(10);
        FormBorderStyle = FormBorderStyle.None;
        ShowInTaskbar = false;
        StartPosition = FormStartPosition.Manual;
        Bounds = Rectangle.Inflate(recordingScreenBounds, _pad, _pad);
    }

    protected override bool StaysOnTop => true;

    protected override CreateParams CreateParams
    {
        get
        {
            var cp = base.CreateParams;
            cp.ExStyle |= User32.WS_EX_TOOLWINDOW;
            cp.ExStyle |= User32.WS_EX_NOACTIVATE;
            cp.ExStyle |= User32.WS_EX_LAYERED;
            cp.ExStyle |= User32.WS_EX_TRANSPARENT;
            return cp;
        }
    }

    protected override bool ShowWithoutActivation => true;

    protected override void OnHandleCreated(EventArgs e)
    {
        base.OnHandleCreated(e);
        CaptureWindowExclusion.Apply(this);
    }

    public void UpdateSurface()
    {
        var sz = Size;
        if (sz.Width <= 0 || sz.Height <= 0 || IsDisposed || !IsHandleCreated)
            return;

        if (_surface == null || _surface.Width != sz.Width || _surface.Height != sz.Height)
        {
            _surfaceGraphics?.Dispose();
            _surface?.Dispose();
            _surface = new Bitmap(sz.Width, sz.Height, PixelFormat.Format32bppPArgb);
            _surfaceGraphics = Graphics.FromImage(_surface);
        }

        var g = _surfaceGraphics!;
        g.Clear(Color.Transparent);
        g.CompositingMode = CompositingMode.SourceOver;

        // A whole-pixel frame outside the captured area, so the color stays solid.
        int line = UiChrome.ScaleInt(2);
        var region = new Rectangle(_pad, _pad, _recordingScreenBounds.Width, _recordingScreenBounds.Height);
        g.SmoothingMode = SmoothingMode.None;
        g.PixelOffsetMode = PixelOffsetMode.None;
        FillFrame(g, Rectangle.Inflate(region, line + 2, line + 2), 1, SelectionFrameRenderer.EdgeColor);
        FillFrame(g, Rectangle.Inflate(region, line + 1, line + 1), line, _color);

        g.Flush(FlushIntention.Sync);
        UpdateLayeredWindowSurface(sz);
    }

    private static void FillFrame(Graphics g, Rectangle outer, int thickness, Color color)
    {
        using var brush = new SolidBrush(color);
        g.CompositingMode = CompositingMode.SourceCopy;
        g.FillRectangle(brush, outer.X, outer.Y, outer.Width, thickness);
        g.FillRectangle(brush, outer.X, outer.Bottom - thickness, outer.Width, thickness);
        g.FillRectangle(brush, outer.X, outer.Y + thickness, thickness, outer.Height - thickness * 2);
        g.FillRectangle(brush, outer.Right - thickness, outer.Y + thickness, thickness, outer.Height - thickness * 2);
    }

    private void UpdateLayeredWindowSurface(Size sz)
    {
        LayeredWindowSurface.Update(Handle, _surface!, new Rectangle(Left, Top, sz.Width, sz.Height));
    }

    protected override void Dispose(bool disposing)
    {
        if (disposing)
        {
            if (IsHandleCreated)
                CaptureWindowExclusion.Unregister(Handle);
            _surfaceGraphics?.Dispose();
            _surface?.Dispose();
        }

        base.Dispose(disposing);
    }
}
