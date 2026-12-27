using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Drawing.Text;
using System.Runtime.InteropServices;
using System.Windows.Forms;
using OddSnap.Helpers;
using OddSnap.Models;
using OddSnap.Native;
using OddSnap.Services;

namespace OddSnap.Capture;

/// <summary>
/// Two-phase scrolling capture:
/// 1. User selects a region on a fullscreen overlay.
/// 2. Overlay hides, capturing starts and the shared control bar appears. The user
///    scrolls the content in any direction, or holds an arrow key and OddSnap scrolls it. Automatic mode
///    takes a picture every tenth of a second, and more often while the page moves; manual mode only when the user presses the
///    frame button. User clicks Finish (or presses Enter) when done. Escape always cancels.
/// 3. Each picture is added where it fits, see <see cref="ScrollStitcher"/>.
/// </summary>
public sealed partial class ScrollingCaptureForm : ScreenPixelForm
{
    internal enum CaptureCommand { None, Finish, Cancel, CaptureFrame, Scroll }

    public event Action<Bitmap>? CaptureCompleted;
    public event Action? CaptureCancelled;
    public event Action<string>? CaptureFailed;

    private enum State { Selecting, Capturing, Stitching, Done }

    private Bitmap? _screenshot;
    private readonly GdiBlitSource _backgroundBlit = new();
    private readonly Rectangle _virtualBounds;
    private readonly bool _showCursor;
    private readonly ScrollingCaptureMode _captureMode;
    private State _state = State.Selecting;

    // Selection
    private bool _isDragging;
    private Point _dragStart;
    private Point _selectionCursor;
    private Rectangle _selection;

    // Capture
    private Rectangle _screenRegion;
    private const int CaptureIntervalMs = 100, MovingIntervalMs = 40;
    private int _initialCaptureFailures;
    private string? _initialCaptureFailureMessage;
    private readonly CancellationTokenSource _captureCts = new();

    // Control bar
    private CaptureControlBar? _controlBar;
    private RecordingBorder? _captureBorder;
    private RecordingSurroundings? _surroundings;
    private System.Windows.Forms.Timer? _captureTimer;
    private CaptureEscapeKeyHook? _escapeHook;
    private IDisposable? _commandKeys;

    private const string SelectionHint = "Drag to select scrolling area";

    // Magnifier
    private readonly bool _showMagnifier;
    private readonly CaptureMagnifierHelper? _magHelper;
    private LiveSelectionAdornerForm? _selectionAdorner;

    // Cached GDI objects for selection overlay
    private readonly Font _readoutFont = UiChrome.ChromeFont(UiChrome.SmallText, FontStyle.Bold);
    private readonly Font _hintFont = CaptureHint.CreateFont();

    public ScrollingCaptureForm(Bitmap? screenshot, Rectangle virtualBounds, bool showCursor = false,
                                bool showMagnifier = false,
                                ScrollingCaptureMode captureMode = ScrollingCaptureMode.Automatic)
    {
        Theme.Refresh();
        _screenshot = screenshot;
        _virtualBounds = virtualBounds;
        _showCursor = showCursor;
        _captureMode = Enum.IsDefined(captureMode) ? captureMode : ScrollingCaptureMode.Automatic;
        _showMagnifier = showMagnifier;
        if (_showMagnifier && screenshot is not null)
        {
            _magHelper = new CaptureMagnifierHelper();
            _magHelper.CachePixelData(screenshot);
        }

        FormBorderStyle = FormBorderStyle.None;
        ShowInTaskbar = false;
        TopMost = true;
        StartPosition = FormStartPosition.Manual;
        Bounds = new Rectangle(virtualBounds.X, virtualBounds.Y, virtualBounds.Width, virtualBounds.Height);
        Cursor = Cursors.Cross;
        BackColor = UiChrome.SurfaceWindowBackground;
        if (screenshot is null)
        {
            Opacity = 0.01;
            _selectionAdorner = new LiveSelectionAdornerForm(_virtualBounds, SelectionHint);
        }
        KeyPreview = true;
        SetStyle(ControlStyles.AllPaintingInWmPaint | ControlStyles.UserPaint |
                 ControlStyles.OptimizedDoubleBuffer | ControlStyles.Opaque, true);
    }

    protected override CreateParams CreateParams
    {
        get
        {
            var cp = base.CreateParams;
            cp.ExStyle |= 0x80; // WS_EX_TOOLWINDOW
            return cp;
        }
    }

    protected override void OnLoad(EventArgs e)
    {
        base.OnLoad(e);
        Dwm.TrySetCloak(Handle, true); // not on the screen before it has a picture
    }

    protected override void OnShown(EventArgs e)
    {
        Update();
        Dwm.TrySetCloak(Handle, false);
        base.OnShown(e);
        CaptureWindowExclusion.Apply(this);
        User32.SetWindowPos(Handle, User32.HWND_TOPMOST, 0, 0, 0, 0,
            User32.SWP_NOMOVE | User32.SWP_NOSIZE | User32.SWP_SHOWWINDOW);
        User32.SetForegroundWindow(Handle);
        Activate();
        Focus();
        _escapeHook = CaptureEscapeKeyHook.Install(this, Cancel);
        _selectionAdorner?.Show(this);
    }

    // ─── Input ───────────────────────────────────────────────────────

    protected override bool ProcessCmdKey(ref Message msg, Keys keyData)
    {
        if (TryHandleCaptureCommand(keyData))
        {
            return true;
        }
        return base.ProcessCmdKey(ref msg, keyData);
    }

    protected override void OnKeyDown(KeyEventArgs e)
    {
        if (TryHandleCaptureCommand(e.KeyData))
        {
            e.Handled = true;
            e.SuppressKeyPress = true;
            return;
        }

        base.OnKeyDown(e);
    }

    private bool TryHandleCaptureCommand(Keys keyData)
    {
        var command = ResolveCaptureCommand(keyData, _captureMode);
        switch (command)
        {
            case CaptureCommand.Cancel:
                Cancel();
                return true;
            case CaptureCommand.Finish when _state == State.Capturing:
                StopCapturing();
                return true;
            case CaptureCommand.CaptureFrame when _state == State.Capturing:
                CaptureFrame(waitForLast: true);
                return true;
            case CaptureCommand.Scroll when _state == State.Capturing:
                StartHoldScrolling(keyData & Keys.KeyCode);
                return true;
            default:
                return false;
        }
    }

    internal static CaptureCommand ResolveCaptureCommand(Keys keyData, ScrollingCaptureMode mode)
    {
        return (keyData & Keys.KeyCode) switch
        {
            Keys.Escape => CaptureCommand.Cancel,
            Keys.Enter => CaptureCommand.Finish,
            Keys.Space when mode == ScrollingCaptureMode.Manual => CaptureCommand.CaptureFrame,
            Keys.Down or Keys.Up or Keys.Left or Keys.Right => CaptureCommand.Scroll,
            _ => CaptureCommand.None
        };
    }

    /// <summary>What to do before anything was collected, then progress. The buttons say how to finish.</summary>
    internal static string FormatCaptureStatus(ScrollingCaptureMode mode, int frameCount)
    {
        if (frameCount > 1)
            return string.Format(LocalizationService.Translate("{0} frames"), frameCount);

        return LocalizationService.Translate(mode == ScrollingCaptureMode.Manual
            ? "Scroll, then capture a frame"
            : Native.User32.CanScrollWheel ? "Hold \u2191\u2193\u2190\u2192 to scroll, or scroll slowly" : "Scroll slowly");
    }

    protected override void OnMouseDown(MouseEventArgs e)
    {
        if (_state == State.Selecting && e.Button == MouseButtons.Left)
        {
            _isDragging = true;
            _dragStart = e.Location;
            _selectionCursor = e.Location;
            _selection = Rectangle.Empty;
            UpdateLiveSelectionAdorner();
        }
    }

    protected override void OnMouseMove(MouseEventArgs e)
    {
        if (_state == State.Selecting)
        {
            if (_isDragging)
            {
                var oldSelection = _selection;
                var oldCursor = _selectionCursor;
                _selection = SelectionWithin(_dragStart, e.Location, ClientRectangle);
                _selectionCursor = e.Location;
                UpdateLiveSelectionAdorner();
                InvalidateSelectionChrome(oldSelection, oldCursor, _selection, e.Location);
            }
            _magHelper?.Update(e.Location, this, _virtualBounds, _isDragging ? _selection : Rectangle.Empty, _isDragging ? GetReadoutBounds(e.Location) : Rectangle.Empty);
        }
    }

    protected override void OnMouseUp(MouseEventArgs e)
    {
        if (_state == State.Selecting && _isDragging && e.Button == MouseButtons.Left)
        {
            _isDragging = false;
            _selection = SelectionWithin(_dragStart, e.Location, ClientRectangle);
            _selectionCursor = e.Location;
            UpdateLiveSelectionAdorner();
            if (_selection.Width > 20 && _selection.Height > 20)
                ShowControlBar();
            else
                Invalidate();
        }
    }

    // ─── Control bar — starts capturing instantly (same as recording) ──

    private static readonly Color TransKey = Color.FromArgb(1, 2, 3);

    private void ShowControlBar()
    {
        _screenRegion = new Rectangle(
            _selection.X + _virtualBounds.X,
            _selection.Y + _virtualBounds.Y,
            _selection.Width, _selection.Height);
        // Ready before the picture goes, so the screen does not get light in between. And before the bar, which has to stay above it.
        _surroundings = new RecordingSurroundings(_screenRegion);
        Visible = false;
        _surroundings.Appear();
        _magHelper?.Close();
        _selectionAdorner?.Close();
        _selectionAdorner?.Dispose();
        _selectionAdorner = null;
        ReleaseSelectionPreview();

        // Keep the fullscreen selector hidden while capturing so it cannot flash over the page.
        Opacity = 1;
        BackColor = TransKey;
        TransparencyKey = TransKey;

        var buttons = new List<CaptureBarButton>
        {
            new("check", "Finish", "Enter", Primary: true, StopCapturing),
            new("close", "Cancel", "Esc", Primary: false, Cancel)
        };
        if (_captureMode == ScrollingCaptureMode.Manual)
            buttons.Insert(0, new("scrollCapture", "Capture frame", "Space", Primary: false, () => CaptureFrame(waitForLast: true)));
        _commandKeys = CaptureEscapeKeyHook.InstallKeys(this, [Keys.Enter, Keys.Down, Keys.Up, Keys.Left, Keys.Right, .. _captureMode == ScrollingCaptureMode.Manual ? [Keys.Space] : Array.Empty<Keys>()], key => TryHandleCaptureCommand(key));
        _controlBar = new CaptureControlBar(
            _screenRegion,
            FormatCaptureStatus(_captureMode, 0),
            buttons,
            activates: _commandKeys is null)
        {
            CommandKey = TryHandleCaptureCommand
        };
        _controlBar.Show();
        _surroundings.StayBelow(_controlBar.Handle);

        _captureBorder = new RecordingBorder(_screenRegion, SelectionFrameRenderer.LineColor);
        _captureBorder.Show();

        _state = State.Capturing;
        Services.SoundService.PlayRecordStartSound();

        CaptureFrame(waitForLast: true);
        if (_captureMode == ScrollingCaptureMode.Automatic)
            StartAutomaticTimer();
    }

    private void StartAutomaticTimer()
    {
        if (_captureTimer is not null)
            return;

        _captureTimer = new System.Windows.Forms.Timer { Interval = CaptureIntervalMs };
        _captureTimer.Tick += (_, _) => CaptureFrame(waitForLast: false);
        _captureTimer.Start();
    }

    private void StopAutomaticTimer()
    {
        _captureTimer?.Stop();
        _captureTimer?.Dispose();
        _captureTimer = null;
    }

    private void StopCapturing()
    {
        try
        {
            StopAutomaticTimer();
            Services.SoundService.PlayRecordStopSound();

            _state = State.Stitching;
            FinishCapture();
        }
        catch (Exception ex)
        {
            Fail(string.IsNullOrWhiteSpace(ex.Message) ? "Scrolling capture failed while stitching." : ex.Message);
        }
    }

    private void Fail(string message)
    {
        if (_state == State.Done) return;
        _captureCts.Cancel();

        RunFailureCleanup("stop-timer", StopAutomaticTimer);
        RunFailureCleanup("close-capture-border", CloseCaptureBorder);
        RunFailureCleanup("close-control-bar", () => _controlBar?.Close());
        RunFailureCleanup("dispose-control-bar", () => _controlBar?.Dispose());
        _controlBar = null;

        ReleaseCaptureBitmaps();

        RunFailureCleanup("notify-failed", () => CaptureFailed?.Invoke(message));
        RunFailureCleanup("notify-cancelled", () => CaptureCancelled?.Invoke());
        _state = State.Done;
        RunFailureCleanup("close-overlay", Close);
    }

    private static void RunFailureCleanup(string operation, Action cleanup)
    {
        try
        {
            cleanup();
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning(
                $"scrolling-capture.failure-cleanup.{operation}",
                $"Failed to {operation.Replace('-', ' ')} after a scrolling capture error.",
                ex);
        }
    }

    private void Cancel()
    {
        CloseCaptureBorder();
        _captureCts.Cancel();
        StopAutomaticTimer();
        _controlBar?.Close();
        _controlBar?.Dispose();
        _controlBar = null;
        ReleaseCaptureBitmaps();
        CaptureCancelled?.Invoke();
        _state = State.Done;
        Close();
    }

    // ─── Paint ───────────────────────────────────────────────────────

    protected override void OnPaint(PaintEventArgs e)
    {
        if (_state == State.Selecting)
            PaintSelectionPhase(e.Graphics, e.ClipRectangle);
        else
            e.Graphics.Clear(TransKey);
    }

    private void PaintSelectionPhase(Graphics g, Rectangle clip)
    {
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.CompositingMode = CompositingMode.SourceOver;
        g.CompositingQuality = CompositingQuality.AssumeLinear;
        g.InterpolationMode = InterpolationMode.NearestNeighbor;
        g.PixelOffsetMode = PixelOffsetMode.None;
        g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;

        if (_screenshot is null)
            g.Clear(UiChrome.SurfaceWindowBackground);
        else if (ClientSize == _screenshot.Size)
            _backgroundBlit.Blit(g, _screenshot, clip);
        else
            g.DrawImage(_screenshot, ClientRectangle,
                new Rectangle(0, 0, _screenshot.Width, _screenshot.Height),
                GraphicsUnit.Pixel);

        var chosen = _selection is { Width: > 2, Height: > 2 } ? _selection : Rectangle.Empty;
        if (!chosen.IsEmpty)
        {
            SelectionFrameRenderer.DimAround(g, chosen, clip);
            SelectionFrameRenderer.DrawFrame(g, chosen, ClientRectangle);
            SelectionSizeReadout.Draw(g, PointToClient(Cursor.Position), _selection, _readoutFont, ClientRectangle);
        }
        else
        {
            CaptureHint.Draw(g, SelectionHint, _hintFont, CaptureHint.GetBounds(SelectionHint, _hintFont, _virtualBounds));
        }

    }

    private void UpdateLiveSelectionAdorner()
    {
        if (_selectionAdorner is null)
            return;

        _selectionAdorner.SetSelection(_selection, PointToClient(Cursor.Position));
    }

    private Rectangle GetReadoutBounds(Point cursor) => SelectionSizeReadout.GetBounds(
            cursor,
            _selection,
            _readoutFont,
            ClientRectangle);

    private void InvalidateSelectionChrome(Rectangle oldSelection, Point oldCursor, Rectangle newSelection, Point newCursor)
    {
        // The first or last bit of a selection changes the whole screen: it gets dark around it, or light again.
        if (SelectionFrameRenderer.IsShown(oldSelection) != SelectionFrameRenderer.IsShown(newSelection))
        {
            Invalidate();
            return;
        }

        var oldDirty = GetSelectionChromeBounds(oldSelection, oldCursor);
        var newDirty = GetSelectionChromeBounds(newSelection, newCursor);

        if (!oldDirty.IsEmpty && !newDirty.IsEmpty)
            Invalidate(Rectangle.Union(oldDirty, newDirty));
        else if (!oldDirty.IsEmpty)
            Invalidate(oldDirty);
        else if (!newDirty.IsEmpty)
            Invalidate(newDirty);
    }

    private Rectangle GetSelectionChromeBounds(Rectangle selection, Point cursor)
    {
        if (selection.Width <= 2 || selection.Height <= 2)
            return Rectangle.Empty;

        var dirty = InflateForRepaint(selection, 16);
        var readoutBounds = SelectionSizeReadout.GetBounds(
            cursor,
            selection,
            _readoutFont,
            ClientRectangle);
        if (!readoutBounds.IsEmpty)
            dirty = Rectangle.Union(dirty, InflateForRepaint(readoutBounds, 10));

        return dirty;
    }

    internal static Rectangle SelectionWithin(Point start, Point end, Rectangle client) =>
        Rectangle.Intersect(client, NormRect(start, end));

    private static Rectangle NormRect(Point a, Point b)
    {
        int x = Math.Min(a.X, b.X), y = Math.Min(a.Y, b.Y);
        return new Rectangle(x, y, Math.Abs(a.X - b.X), Math.Abs(a.Y - b.Y));
    }

    private static Rectangle InflateForRepaint(Rectangle rect, int pad = 8)
    {
        if (rect.Width <= 0 || rect.Height <= 0) return Rectangle.Empty;
        rect.Inflate(pad, pad);
        return rect;
    }

    private void ReleaseSelectionPreview()
    {
        _backgroundBlit.Dispose();
        _screenshot?.Dispose();
        _screenshot = null;
    }

    protected override void Dispose(bool disposing)
    {
        if (disposing)
        {
            if (IsHandleCreated)
                User32.ShowWindow(Handle, User32.SW_HIDE); // before its picture is gone
            CloseCaptureBorder();
            if (IsHandleCreated)
                CaptureWindowExclusion.Unregister(Handle);
            _captureCts.Cancel();
            _magHelper?.Dispose();
            _commandKeys?.Dispose();
            _escapeHook?.Dispose();
            _escapeHook = null;
            _selectionAdorner?.Dispose();
            _selectionAdorner = null;
            _captureTimer?.Stop();
            _captureTimer?.Dispose();
            _controlBar?.Dispose();
            ReleaseCaptureBitmaps();
            ReleaseSelectionPreview();
            _readoutFont.Dispose();
            _hintFont.Dispose();
            _captureCts.Dispose();
        }
        base.Dispose(disposing);
    }

    private void CloseCaptureBorder()
    {
        var border = _captureBorder;
        _captureBorder = null;
        border?.Dispose();
        _surroundings?.Dispose();
        _surroundings = null;
    }
}
