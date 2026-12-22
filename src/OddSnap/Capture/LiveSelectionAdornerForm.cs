using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Drawing.Text;
using System.Windows.Forms;
using OddSnap.Helpers;

namespace OddSnap.Capture;

internal sealed class LiveSelectionAdornerForm : ScreenPixelForm
{
    private readonly Rectangle _virtualBounds;
    private readonly string _hint;
    private readonly System.Diagnostics.Stopwatch _renderStopwatch = System.Diagnostics.Stopwatch.StartNew();
    private readonly System.Windows.Forms.Timer _renderTimer = new() { Interval = UiChrome.FrameIntervalMs };

    private readonly Font _readoutFont = UiChrome.ChromeFont(9f, FontStyle.Bold);
    private readonly Font _hintFont = CaptureHint.CreateFont();

    private Bitmap? _surface;
    private Graphics? _surfaceGraphics;
    private Rectangle _contentBounds;
    private Rectangle _selection;
    private Point _cursor;
    private IReadOnlyList<string>? _readoutDetails;
    private bool _renderQueued;

    public LiveSelectionAdornerForm(Rectangle virtualBounds, string hint)
    {
        _virtualBounds = virtualBounds;
        _hint = hint;
        FormBorderStyle = FormBorderStyle.None;
        ShowInTaskbar = false;
        TopMost = true;
        StartPosition = FormStartPosition.Manual;
        Bounds = GetHintContentBounds();
        _renderTimer.Tick += (_, _) => RenderQueuedFrame();
    }

    protected override CreateParams CreateParams
    {
        get
        {
            var cp = base.CreateParams;
            cp.ExStyle |= 0x80;       // WS_EX_TOOLWINDOW
            cp.ExStyle |= 0x08000000; // WS_EX_NOACTIVATE
            cp.ExStyle |= 0x00000020; // WS_EX_TRANSPARENT
            cp.ExStyle |= 0x00080000; // WS_EX_LAYERED
            return cp;
        }
    }

    protected override void OnShown(EventArgs e)
    {
        base.OnShown(e);
        CaptureWindowExclusion.Apply(this);
        UpdateSurface();
    }

    public void SetSelection(Rectangle selection, Point cursor, IReadOnlyList<string>? readoutDetails = null)
    {
        if (_selection == selection && _cursor == cursor && ReferenceEquals(_readoutDetails, readoutDetails))
            return;

        _selection = selection;
        _cursor = cursor;
        _readoutDetails = readoutDetails;
        if (_renderStopwatch.ElapsedMilliseconds < UiChrome.FrameIntervalMs)
        {
            _renderQueued = true;
            if (!_renderTimer.Enabled)
                _renderTimer.Start();
            return;
        }

        UpdateSurface();
    }

    private void RenderQueuedFrame()
    {
        if (!_renderQueued)
        {
            _renderTimer.Stop();
            return;
        }

        if (_renderStopwatch.ElapsedMilliseconds < UiChrome.FrameIntervalMs)
            return;

        _renderQueued = false;
        UpdateSurface();
        if (!_renderQueued)
            _renderTimer.Stop();
    }

    private void UpdateSurface()
    {
        _contentBounds = GetContentBounds();
        if (_contentBounds.Width <= 0 || _contentBounds.Height <= 0)
            return;

        var screenBounds = new Rectangle(
            _virtualBounds.X + _contentBounds.X,
            _virtualBounds.Y + _contentBounds.Y,
            _contentBounds.Width,
            _contentBounds.Height);

        var size = _contentBounds.Size;
        if (_surface == null || _surface.Width != size.Width || _surface.Height != size.Height)
        {
            _surfaceGraphics?.Dispose();
            _surface?.Dispose();
            _surface = new Bitmap(size.Width, size.Height, PixelFormat.Format32bppPArgb);
            _surfaceGraphics = Graphics.FromImage(_surface);
        }

        var g = _surfaceGraphics!;
        g.CompositingMode = CompositingMode.SourceCopy;
        g.Clear(Color.Transparent);
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.CompositingMode = CompositingMode.SourceOver;
        g.InterpolationMode = InterpolationMode.NearestNeighbor;
        g.PixelOffsetMode = PixelOffsetMode.None;
        g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;
        g.TranslateTransform(-_contentBounds.X, -_contentBounds.Y);

        if (_selection.Width <= 2 || _selection.Height <= 2)
            DrawHint(g);
        else
            DrawSelection(g);

        g.ResetTransform();
        g.Flush(FlushIntention.Sync);
        UpdateLayeredWindowSurface(screenBounds);
    }

    private Rectangle GetContentBounds()
        => _selection.Width <= 2 || _selection.Height <= 2
            ? GetHintContentBounds()
            : GetSelectionContentBounds();

    private Rectangle GetHintContentBounds()
    {
        var bounds = CaptureHint.GetBounds(_hint, _hintFont, _virtualBounds);
        bounds.Inflate(WindowsDockRenderer.ShadowExtent, WindowsDockRenderer.ShadowExtent);
        return ClampToVirtualClient(bounds);
    }

    private Rectangle GetSelectionContentBounds()
    {
        var bounds = Rectangle.Inflate(_selection, 8, 8);
        var readoutBounds = SelectionSizeReadout.GetBounds(
            _cursor,
            _selection,
            _readoutFont,
            new Rectangle(0, 0, _virtualBounds.Width, _virtualBounds.Height),
            _readoutDetails);
        if (!readoutBounds.IsEmpty)
            bounds = Rectangle.Union(bounds, readoutBounds);

        bounds.Inflate(4, 4);
        return ClampToVirtualClient(bounds);
    }

    private Rectangle ClampToVirtualClient(Rectangle rect)
    {
        var client = new Rectangle(0, 0, _virtualBounds.Width, _virtualBounds.Height);
        rect.Intersect(client);
        return rect.Width <= 0 || rect.Height <= 0 ? new Rectangle(0, 0, 1, 1) : rect;
    }

    private void DrawHint(Graphics g)
        => CaptureHint.Draw(g, _hint, _hintFont,
            Rectangle.Inflate(_contentBounds, -WindowsDockRenderer.ShadowExtent, -WindowsDockRenderer.ShadowExtent));

    private void DrawSelection(Graphics g)
    {
        SelectionFrameRenderer.DrawRectangle(g, _selection);
        SelectionSizeReadout.Draw(
            g,
            _cursor,
            _selection,
            _readoutFont,
            new Rectangle(0, 0, _virtualBounds.Width, _virtualBounds.Height),
            _readoutDetails);
    }

    private void UpdateLayeredWindowSurface(Rectangle screenBounds)
    {
        if (_surface is null)
            return;

        LayeredWindowSurface.Update(Handle, _surface, screenBounds);

        _renderStopwatch.Restart();
    }

    protected override void Dispose(bool disposing)
    {
        if (disposing)
        {
            if (IsHandleCreated)
                CaptureWindowExclusion.Unregister(Handle);
            _renderTimer.Dispose();
            _surfaceGraphics?.Dispose();
            _surface?.Dispose();
            _readoutFont.Dispose();
            _hintFont.Dispose();
        }

        base.Dispose(disposing);
    }

}
