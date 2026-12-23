using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Drawing.Text;
using System.Windows.Forms;
using OddSnap.Helpers;

namespace OddSnap.Capture;

public sealed class PickerMagnifierForm : ScreenPixelForm
{
    public static int LensSize => UiChrome.ScaleInt(112);
    public const int Pad = 2; // for the smooth edge
    public static int TotalW => LensSize + Pad * 2;

    private static int InfoGap => UiChrome.ScaleInt(8);
    private static int InfoH => UiChrome.ScaleInt(48);

    private Bitmap? _surface;
    private Graphics? _surfaceGraphics;
    private bool _showInfo = true;

    private Bitmap? _magnifier;
    private string _hex = "000000";
    private string _rgb = "0, 0, 0";
    private Color _picked = Color.Black;
    private Size _lastSurfaceSize = Size.Empty;
    private bool _lastShowInfo = true;
    private Bitmap? _lastMagnifier;
    private Point _lastCursor = Point.Empty;
    private string _lastHex = "";
    private string _lastRgb = "";
    private int _lastPickedArgb;

    // Cached GDI objects
    private static Font _hexFont => UiChrome.SharedFont(UiChrome.BodyText, FontStyle.Bold);
    private static Font _rgbFont => UiChrome.SharedFont(UiChrome.SmallText);
    private readonly SolidBrush _labelBrush = new(UiChrome.SurfaceTextPrimary);

    /// <summary>Magnified pixels on the standard capture surface, with a crosshair in the middle.</summary>
    internal static void DrawLens(Graphics g, Rectangle lensRect, Bitmap? pixels)
    {
        float radius = WindowsDockRenderer.SurfaceRadius;
        WindowsDockRenderer.PaintSurface(g, lensRect, radius);
        if (pixels is not null)
        {
            using var lensPath = WindowsDockRenderer.RoundedRect(lensRect, radius);
            var state = g.Save();
            g.SetClip(lensPath);
            g.InterpolationMode = InterpolationMode.NearestNeighbor;
            g.PixelOffsetMode = PixelOffsetMode.Half;
            g.DrawImage(pixels, lensRect);
            g.Restore(state);
        }

        // Cover the clip's hard edge with the surface color.
        using var framePath = WindowsDockRenderer.RoundedRect(RectangleF.Inflate(lensRect, -1f, -1f), radius - 1f);
        using var frame = new Pen(UiChrome.SurfacePill, 3f);
        g.DrawPath(frame, framePath);
        DrawMagnifierCrosshair(g, lensRect.X + lensRect.Width / 2, lensRect.Y + lensRect.Height / 2);
    }

    internal static void DrawMagnifierCrosshair(Graphics graphics, float x, float y)
    {
        var pen = SketchRenderer.GetRoundCapPen(UiChrome.SystemAccent, UiChrome.ScaleFloat(2f));
        float near = UiChrome.ScaleFloat(3f), far = UiChrome.ScaleFloat(10f);
        graphics.DrawLine(pen, x - far, y, x - near, y);
        graphics.DrawLine(pen, x + near, y, x + far, y);
        graphics.DrawLine(pen, x, y - far, x, y - near);
        graphics.DrawLine(pen, x, y + near, x, y + far);
    }

    public PickerMagnifierForm()
    {
        FormBorderStyle = FormBorderStyle.None;
        ShowInTaskbar = false;
        StartPosition = FormStartPosition.Manual;
        Size = new Size(TotalW, GetTotalHeight(true));
        SetStyle(ControlStyles.AllPaintingInWmPaint |
                 ControlStyles.UserPaint |
                 ControlStyles.OptimizedDoubleBuffer, true);
    }

    protected override bool StaysOnTop => true;

    protected override CreateParams CreateParams
    {
        get
        {
            var cp = base.CreateParams;
            cp.ExStyle |= 0x80;       // WS_EX_TOOLWINDOW
            cp.ExStyle |= 0x08000000; // WS_EX_NOACTIVATE
            cp.ExStyle |= 0x00080000; // WS_EX_LAYERED
            return cp;
        }
    }

    protected override void OnHandleCreated(EventArgs e)
    {
        base.OnHandleCreated(e);
        CaptureWindowExclusion.Apply(this);
    }

    protected override void WndProc(ref Message m)
    {
        const int WM_NCHITTEST = 0x0084;
        const int HTTRANSPARENT = -1;

        if (m.Msg == WM_NCHITTEST)
        {
            m.Result = (IntPtr)HTTRANSPARENT;
            return;
        }

        base.WndProc(ref m);
    }

    public void UpdateMagnifier(Bitmap magnifier, Point cursor, Color picked, string hex, string rgb, bool showInfo = true)
    {
        var targetSize = new Size(TotalW, GetTotalHeight(showInfo));
        if (_lastSurfaceSize == targetSize &&
            _lastShowInfo == showInfo &&
            ReferenceEquals(_lastMagnifier, magnifier) &&
            _lastCursor == cursor &&
            _lastPickedArgb == picked.ToArgb() &&
            string.Equals(_lastHex, hex, StringComparison.Ordinal) &&
            string.Equals(_lastRgb, rgb, StringComparison.Ordinal))
        {
            return;
        }

        _magnifier = magnifier;
        _picked = picked;
        _hex = hex;
        _rgb = rgb;
        _showInfo = showInfo;
        if (Size != targetSize)
            Size = targetSize;
        UpdateSurface();
        _lastSurfaceSize = targetSize;
        _lastShowInfo = showInfo;
        _lastMagnifier = magnifier;
        _lastCursor = cursor;
        _lastPickedArgb = picked.ToArgb();
        _lastHex = hex;
        _lastRgb = rgb;
    }

    internal void WarmSurface(bool showInfo = false)
    {
        var oldLeft = Left;
        var oldTop = Top;
        var oldShowInfo = _showInfo;
        try
        {
            Left = -32000;
            Top = -32000;
            _showInfo = showInfo;
            var targetSize = new Size(TotalW, GetTotalHeight(showInfo));
            if (Size != targetSize)
                Size = targetSize;
            UpdateSurface();
        }
        finally
        {
            Left = oldLeft;
            Top = oldTop;
            _showInfo = oldShowInfo;
        }
    }

    protected override void OnShown(EventArgs e)
    {
        base.OnShown(e);
        UpdateSurface();
    }

    private void UpdateSurface()
    {
        var sz = Size;
        if (sz.Width <= 0 || sz.Height <= 0) return;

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
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.InterpolationMode = System.Drawing.Drawing2D.InterpolationMode.HighQualityBicubic;
        g.PixelOffsetMode = System.Drawing.Drawing2D.PixelOffsetMode.HighQuality;
        g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;

        var lensRect = new Rectangle(Pad, Pad, LensSize, LensSize);
        DrawLens(g, lensRect, _magnifier);

        if (_showInfo)
        {
            // Color values below the lens, as wide as the lens.
            string hexLabel = $"#{_hex}";
            var info = new RectangleF(lensRect.X, lensRect.Bottom + InfoGap, lensRect.Width, InfoH);
            WindowsDockRenderer.PaintSurface(g, info);
            using var centered = new StringFormat { Alignment = StringAlignment.Center, FormatFlags = StringFormatFlags.NoWrap };
            g.DrawString(hexLabel, _hexFont, _labelBrush, new RectangleF(info.X, info.Y + UiChrome.ScaleInt(5), info.Width, UiChrome.ScaleInt(20)), centered);
            g.DrawString(_rgb, _rgbFont, _labelBrush, new RectangleF(info.X, info.Y + UiChrome.ScaleInt(25), info.Width, UiChrome.ScaleInt(18)), centered);
        }

        g.Flush(FlushIntention.Sync);

        LayeredWindowSurface.Update(Handle, _surface!, new Rectangle(Left, Top, sz.Width, sz.Height));
    }

    public static int GetTotalHeight(bool showInfo)
        => LensSize + Pad * 2 + (showInfo ? InfoGap + InfoH : 0);

    protected override void Dispose(bool disposing)
    {
        if (disposing)
        {
            if (IsHandleCreated)
                CaptureWindowExclusion.Unregister(Handle);
            _lastMagnifier = null;
            _surfaceGraphics?.Dispose();
            _surface?.Dispose();
            _labelBrush.Dispose();
        }
        base.Dispose(disposing);
    }
}
