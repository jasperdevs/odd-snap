using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Drawing.Text;
using System.Windows.Forms;
using OddSnap.Helpers;

namespace OddSnap.Capture;

public sealed class PickerMagnifierForm : Form
{
    public const int LensSize = 110;
    public const int Pad = 5;
    public const int TotalW = LensSize + Pad * 2;

    private const int InfoGap = 10;
    private const int InfoH = 42;
    private const int LensRadius = 14;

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
    private readonly Font _hexFont = UiChrome.ChromeFont(9.5f, FontStyle.Bold);
    private readonly Font _rgbFont = UiChrome.ChromeFont(8.5f);
    private readonly SolidBrush _labelBrush = new(UiChrome.SurfaceTextPrimary);
    private readonly SolidBrush _bgBrush = new(UiChrome.SurfaceElevated);
    private readonly Pen _ringPen = new(UiChrome.SurfaceBorderStrong, 1.5f);
    private readonly Pen _outerRingPen = new(UiChrome.SurfaceBorderSubtle, 1f);
    private readonly SolidBrush _pillBg = new(UiChrome.SurfacePill);
    private readonly Pen _pillBorder = new(UiChrome.SurfaceBorderSubtle, 1f);

    // Lens shadow passes are constant — cache the brushes once.
    private static readonly (int dx, int dy, SolidBrush brush)[] LensShadowPasses =
    {
        (2, 3, new SolidBrush(Color.FromArgb(16, 0, 0, 0))),
        (1, 2, new SolidBrush(Color.FromArgb(30, 0, 0, 0))),
        (0, 1, new SolidBrush(Color.FromArgb(44, 0, 0, 0))),
    };

    internal static void DrawMagnifierCrosshair(Graphics graphics, float x, float y)
    {
        Draw(SketchRenderer.GetRoundCapPen(Color.Black, 3));
        Draw(SketchRenderer.GetRoundCapPen(Color.White, 1));

        void Draw(Pen pen)
        {
            graphics.DrawLine(pen, x - 10, y, x - 3, y);
            graphics.DrawLine(pen, x + 3, y, x + 10, y);
            graphics.DrawLine(pen, x, y - 10, x, y - 3);
            graphics.DrawLine(pen, x, y + 3, x, y + 10);
        }
    }

    public PickerMagnifierForm()
    {
        FormBorderStyle = FormBorderStyle.None;
        ShowInTaskbar = false;
        TopMost = true;
        StartPosition = FormStartPosition.Manual;
        Size = new Size(TotalW, GetTotalHeight(true));
        SetStyle(ControlStyles.AllPaintingInWmPaint |
                 ControlStyles.UserPaint |
                 ControlStyles.OptimizedDoubleBuffer, true);
    }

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
        g.CompositingQuality = System.Drawing.Drawing2D.CompositingQuality.HighQuality;
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.InterpolationMode = System.Drawing.Drawing2D.InterpolationMode.HighQualityBicubic;
        g.PixelOffsetMode = System.Drawing.Drawing2D.PixelOffsetMode.HighQuality;
        g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;

        int cx = Pad + LensSize / 2;
        int cy = Pad + LensSize / 2;
        var lensRect = new Rectangle(Pad, Pad, LensSize, LensSize);

        var shadowRect = lensRect;
        shadowRect.Inflate(1, 1);
        foreach (var (dx, dy, brush) in LensShadowPasses)
        {
            var sr = shadowRect;
            sr.Offset(dx, dy);
            using var shadowPath = RoundedRect(sr, LensRadius + 2);
            g.FillPath(brush, shadowPath);
        }

        using var lensPath = RoundedRect(lensRect, LensRadius);
        g.FillPath(_bgBrush, lensPath);

        if (_magnifier != null)
        {
            var state = g.Save();
            g.SetClip(lensPath);
            g.InterpolationMode = InterpolationMode.NearestNeighbor;
            g.PixelOffsetMode = PixelOffsetMode.Half;
            g.DrawImage(_magnifier, lensRect);
            g.Restore(state);
        }

        g.DrawPath(_outerRingPen, lensPath);
        var innerRing = lensRect;
        innerRing.Inflate(-1, -1);
        using (var innerPath = RoundedRect(innerRing, LensRadius - 1))
            g.DrawPath(_ringPen, innerPath);

        DrawMagnifierCrosshair(g, cx, cy);

        if (_showInfo)
        {
            // Info pill below circle
            string hexLabel = $"#{_hex}";
            string rgbLabel = $"R: {_picked.R}  G: {_picked.G}  B: {_picked.B}";
            var hexSize = g.MeasureString(hexLabel, _hexFont);
            var rgbSize = g.MeasureString(rgbLabel, _rgbFont);
            int pillW = (int)Math.Ceiling(Math.Max(hexSize.Width, rgbSize.Width)) + 20;
            int pillH = InfoH;
            int pillX = cx - pillW / 2;
            int pillY = lensRect.Bottom + InfoGap;
            var pillRect = new RectangleF(pillX, pillY, pillW, pillH);

            using var pillPath = RoundedPill(pillRect, pillH / 2f);
            g.FillPath(_pillBg, pillPath);
            g.DrawPath(_pillBorder, pillPath);

            var hexX = pillX + (pillW - hexSize.Width) / 2f;
            var rgbX = pillX + (pillW - rgbSize.Width) / 2f;
            g.DrawString(hexLabel, _hexFont, _labelBrush, hexX, pillY + 3);
            g.DrawString(rgbLabel, _rgbFont, _labelBrush, rgbX, pillY + 21);
        }

        g.Flush(FlushIntention.Sync);

        LayeredWindowSurface.Update(Handle, _surface!, new Rectangle(Left, Top, sz.Width, sz.Height));
    }

    private static GraphicsPath RoundedPill(RectangleF r, float radius)
        => RoundedRect(r, radius);

    private static GraphicsPath RoundedRect(RectangleF r, float radius)
    {
        var path = new GraphicsPath();
        float d = radius * 2;
        path.AddArc(r.X, r.Y, d, d, 180, 90);
        path.AddArc(r.Right - d, r.Y, d, d, 270, 90);
        path.AddArc(r.Right - d, r.Bottom - d, d, d, 0, 90);
        path.AddArc(r.X, r.Bottom - d, d, d, 90, 90);
        path.CloseFigure();
        return path;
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
            _hexFont.Dispose();
            _rgbFont.Dispose();
            _labelBrush.Dispose();
            _bgBrush.Dispose();
            _ringPen.Dispose();
            _outerRingPen.Dispose();
            _pillBg.Dispose();
            _pillBorder.Dispose();
        }
        base.Dispose(disposing);
    }
}
