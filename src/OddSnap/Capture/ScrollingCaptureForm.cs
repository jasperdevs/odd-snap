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
///    scrolls the content. Automatic mode captures useful stable scroll deltas;
///    manual mode captures only when the user presses the frame button.
///    User clicks Finish (or presses Enter) when done. Escape always cancels.
/// 3. Captured frames are stitched into a single tall image via overlap detection.
/// </summary>
public sealed partial class ScrollingCaptureForm : Form
{
    internal enum CaptureCommand { None, Finish, Cancel, CaptureFrame }

    public event Action<Bitmap>? CaptureCompleted;
    public event Action? CaptureCancelled;
    public event Action<string>? CaptureFailed;

    private enum State { Selecting, Capturing, Stitching, Done }

    private Bitmap? _screenshot;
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
    private const int CaptureIntervalMs = 100;
    private const int MinimumAutoNewContentPixels = 24;
    private const double DuplicateThreshold = 0.985;
    private int _initialCaptureFailures;
    private string? _initialCaptureFailureMessage;
    private Bitmap? _pendingAutoFrame;
    private Bitmap? _stitchedResult;
    private Bitmap? _previousCapturedFrame;
    private readonly CancellationTokenSource _captureCts = new();
    private int _frameCount;
    private int _bestMatchCount;
    private int _bestMatchIndex;
    private int _bestIgnoreBottomOffset;
    private enum FrameCaptureResult { Accepted, Pending, Duplicate, Rejected, Failed }

    // Control bar
    private CaptureControlBar? _controlBar;
    private RecordingBorderForm? _captureBorder;
    private System.Windows.Forms.Timer? _captureTimer;
    private CaptureEscapeKeyHook? _escapeHook;

    private const string SelectionHint = "Drag to select scrolling area";

    // Magnifier
    private readonly bool _showMagnifier;
    private readonly CaptureMagnifierHelper? _magHelper;
    private LiveSelectionAdornerForm? _selectionAdorner;

    // Cached GDI objects for selection overlay
    private readonly Font _readoutFont = UiChrome.ChromeFont(9f, FontStyle.Bold);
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

    protected override void OnShown(EventArgs e)
    {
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
                CaptureFrame(forceAccept: true);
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
            : "Scroll down slowly");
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
                _selection = NormRect(_dragStart, e.Location);
                _selectionCursor = e.Location;
                UpdateLiveSelectionAdorner();
                InvalidateSelectionChrome(oldSelection, oldCursor, _selection, e.Location);
            }
            _magHelper?.Update(e.Location, this, _virtualBounds, _isDragging ? GetMagnifierAvoidBounds() : Rectangle.Empty);
        }
    }

    protected override void OnMouseUp(MouseEventArgs e)
    {
        if (_state == State.Selecting && _isDragging && e.Button == MouseButtons.Left)
        {
            _isDragging = false;
            _selection = NormRect(_dragStart, e.Location);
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
        Visible = false;
        _magHelper?.Close();
        _selectionAdorner?.Close();
        _selectionAdorner?.Dispose();
        _selectionAdorner = null;
        ReleaseSelectionPreview();
        _screenRegion = new Rectangle(
            _selection.X + _virtualBounds.X,
            _selection.Y + _virtualBounds.Y,
            _selection.Width, _selection.Height);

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
            buttons.Insert(0, new("scrollCapture", "Capture frame", "Space", Primary: false, () => CaptureFrame(forceAccept: true)));
        _controlBar = new CaptureControlBar(
            _screenRegion,
            FormatCaptureStatus(_captureMode, 0),
            buttons,
            activates: true)
        {
            CommandKey = TryHandleCaptureCommand
        };
        _controlBar.Show();

        _captureBorder = new RecordingBorderForm(_screenRegion, UiChrome.SystemAccent);
        _captureBorder.Show();
        _captureBorder.UpdateSurface();

        _state = State.Capturing;
        Services.SoundService.PlayRecordStartSound();

        CaptureFrame(forceAccept: true);
        if (_captureMode == ScrollingCaptureMode.Automatic)
            StartAutomaticTimer();
    }

    private void StartAutomaticTimer()
    {
        if (_captureTimer is not null)
            return;

        _captureTimer = new System.Windows.Forms.Timer { Interval = CaptureIntervalMs };
        _captureTimer.Tick += (_, _) => CaptureFrame(forceAccept: false);
        _captureTimer.Start();
    }

    private void StopAutomaticTimer()
    {
        _captureTimer?.Stop();
        _captureTimer?.Dispose();
        _captureTimer = null;
    }

    private FrameCaptureResult CaptureFrame(bool forceAccept)
    {
        Bitmap? frame = null;
        try
        {
            _captureCts.Token.ThrowIfCancellationRequested();
            frame = ScreenCapture.CaptureRegion(_screenRegion, _showCursor);

            FrameCaptureResult result;
            if (forceAccept || _captureMode == ScrollingCaptureMode.Manual)
            {
                ClearPendingAutoFrame();
                result = TryAcceptFrame(frame, forceAccept);
            }
            else
            {
                result = ProcessAutomaticFrame(frame);
            }

            frame = null;
            return result;
        }
        catch (OperationCanceledException) when (_captureCts.IsCancellationRequested)
        {
            frame?.Dispose();
            return FrameCaptureResult.Rejected;
        }
        catch (Exception ex)
        {
            frame?.Dispose();
            // Capture can fail transiently; skip this tick.
            // If we never captured a frame at all, surface a failure instead of a silent cancel.
            if (_frameCount == 0 && _state == State.Capturing)
            {
                _initialCaptureFailures++;
                if (string.IsNullOrWhiteSpace(_initialCaptureFailureMessage))
                    _initialCaptureFailureMessage = string.IsNullOrWhiteSpace(ex.Message)
                        ? "Unable to capture this region."
                        : ex.Message;

                // After a few consecutive failures, stop and report a failure to the user.
                if (_initialCaptureFailures >= 3)
                    Fail(_initialCaptureFailureMessage);
            }

            return FrameCaptureResult.Failed;
        }
    }

    private FrameCaptureResult ProcessAutomaticFrame(Bitmap frame)
    {
        // A few pixels of scrolling look like a duplicate, so keep the latest frame either way:
        // it may hold the last line of the page. See TryAcceptPendingAutoFrame.
        if (_previousCapturedFrame is not null && AreFramesDuplicate(_previousCapturedFrame, frame))
        {
            ReplacePendingAutoFrame(frame);
            return FrameCaptureResult.Duplicate;
        }

        if (ShouldKeepFrame(frame, forceAccept: false))
        {
            ClearPendingAutoFrame();
            return TryAcceptFrame(frame, forceAccept: false);
        }

        ReplacePendingAutoFrame(frame);
        return FrameCaptureResult.Pending;
    }

    private void ReplacePendingAutoFrame(Bitmap frame)
    {
        _pendingAutoFrame?.Dispose();
        _pendingAutoFrame = frame;
    }

    private FrameCaptureResult TryAcceptFrame(Bitmap frame, bool forceAccept)
    {
        if (_stitchedResult is null)
        {
            AcceptFirstFrame(frame);
            return FrameCaptureResult.Accepted;
        }

        if (_previousCapturedFrame is not null && AreFramesDuplicate(_previousCapturedFrame, frame))
        {
            frame.Dispose();
            return FrameCaptureResult.Duplicate;
        }

        var match = TryAppendScrollingFrame(_stitchedResult, frame, _bestMatchCount, _bestMatchIndex, _bestIgnoreBottomOffset, _captureCts.Token);
        if (!match.Success)
        {
            frame.Dispose();
            return FrameCaptureResult.Rejected;
        }

        int minimumNewContent = forceAccept || _captureMode == ScrollingCaptureMode.Manual
            ? 1
            : Math.Max(MinimumAutoNewContentPixels, frame.Height / 20);
        if (match.NewContentHeight < minimumNewContent)
        {
            match.Image?.Dispose();
            frame.Dispose();
            return FrameCaptureResult.Rejected;
        }

        if (!match.UsedBestGuess)
        {
            _bestMatchCount = Math.Max(_bestMatchCount, match.MatchCount);
            _bestMatchIndex = match.MatchIndex;
            _bestIgnoreBottomOffset = match.IgnoreBottomOffset;
        }

        AppendMatchedFrame(frame, match);
        return FrameCaptureResult.Accepted;
    }

    private void AppendMatchedFrame(Bitmap frame, ScrollAppendMatch match)
    {
        _stitchedResult?.Dispose();
        _stitchedResult = match.Image;
        ReplacePreviousCapturedFrame(frame);
        _frameCount++;
        _controlBar?.SetStatus(FormatCaptureStatus(_captureMode, _frameCount));
    }

    private void AcceptFirstFrame(Bitmap frame)
    {
        _stitchedResult = (Bitmap)frame.Clone();
        ReplacePreviousCapturedFrame(frame);
        _frameCount = 1;
        _controlBar?.SetStatus(FormatCaptureStatus(_captureMode, _frameCount));
    }

    private void ReplacePreviousCapturedFrame(Bitmap frame)
    {
        _previousCapturedFrame?.Dispose();
        _previousCapturedFrame = frame;
    }

    private bool ShouldKeepFrame(Bitmap frame, bool forceAccept)
    {
        if (_stitchedResult is null)
            return true;

        if (_previousCapturedFrame is not null && AreFramesDuplicate(_previousCapturedFrame, frame))
            return false;

        var match = TryFindScrollingAppend(_stitchedResult, frame, _bestMatchCount, _bestMatchIndex, _bestIgnoreBottomOffset, _captureCts.Token);
        if (!match.Success)
            return false;

        int minimumNewContent = forceAccept || _captureMode == ScrollingCaptureMode.Manual
            ? 1
            : Math.Max(MinimumAutoNewContentPixels, frame.Height / 20);
        return match.NewContentHeight >= minimumNewContent;
    }

    private void StopCapturing()
    {
        try
        {
            StopAutomaticTimer();
            TryAcceptPendingAutoFrame();
            ClearPendingAutoFrame();
            Services.SoundService.PlayRecordStopSound();

            _state = State.Stitching;
            FinishCapture();
        }
        catch (Exception ex)
        {
            Fail(string.IsNullOrWhiteSpace(ex.Message) ? "Scrolling capture failed while stitching." : ex.Message);
        }
    }

    private void FinishCapture()
    {
        CloseCaptureBorder();
        _controlBar?.Close();
        _controlBar?.Dispose();
        _controlBar = null;

        if (_stitchedResult is null)
        {
            Fail(_initialCaptureFailureMessage ?? "No frames captured.");
            return;
        }

        if (_frameCount <= 1)
        {
            var singleFrame = _stitchedResult;
            _stitchedResult = null;
            ReleaseCaptureBitmaps();
            CaptureCompleted?.Invoke(singleFrame);
            _state = State.Done;
            Close();
            return;
        }

        var stitched = _stitchedResult;
        _stitchedResult = null;
        ReleaseCaptureBitmaps();

        if (stitched != null)
        {
            CaptureCompleted?.Invoke(stitched);
        }
        else
        {
            CaptureCancelled?.Invoke();
        }
        _state = State.Done;
        Close();
    }

    private void Fail(string message)
    {
        if (_state == State.Done) return;
        _captureCts.Cancel();

        RunFailureCleanup("stop-timer", StopAutomaticTimer);
        RunFailureCleanup("close-capture-border", CloseCaptureBorder);
        RunFailureCleanup("clear-pending-frame", ClearPendingAutoFrame);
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
        ClearPendingAutoFrame();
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
            PaintSelectionPhase(e.Graphics);
        else
            e.Graphics.Clear(TransKey);
    }

    private void PaintSelectionPhase(Graphics g)
    {
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.CompositingMode = CompositingMode.SourceOver;
        g.CompositingQuality = CompositingQuality.AssumeLinear;
        g.InterpolationMode = InterpolationMode.NearestNeighbor;
        g.PixelOffsetMode = PixelOffsetMode.None;
        g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;

        if (_screenshot is null)
            g.Clear(UiChrome.SurfaceWindowBackground);
        else
            g.DrawImage(_screenshot, ClientRectangle,
                new Rectangle(0, 0, _screenshot.Width, _screenshot.Height),
                GraphicsUnit.Pixel);

        if (_selection.Width > 2 && _selection.Height > 2)
        {
            SelectionFrameRenderer.DrawRectangle(g, _selection);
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

    private Rectangle GetMagnifierAvoidBounds()
    {
        if (_selection.Width <= 2 || _selection.Height <= 2)
            return Rectangle.Empty;

        var readoutBounds = SelectionSizeReadout.GetBounds(
            PointToClient(Cursor.Position),
            _selection,
            _readoutFont,
            ClientRectangle);
        return readoutBounds.IsEmpty
            ? _selection
            : Rectangle.Union(_selection, InflateForRepaint(readoutBounds, 8));
    }

    private void InvalidateSelectionChrome(Rectangle oldSelection, Point oldCursor, Rectangle newSelection, Point newCursor)
    {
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

    private void ReleaseCaptureBitmaps()
    {
        _stitchedResult?.Dispose();
        _stitchedResult = null;
        _previousCapturedFrame?.Dispose();
        _previousCapturedFrame = null;
        _frameCount = 0;
        _bestMatchCount = 0;
        _bestMatchIndex = 0;
        _bestIgnoreBottomOffset = 0;
    }

    private void ClearPendingAutoFrame()
    {
        _pendingAutoFrame?.Dispose();
        _pendingAutoFrame = null;
    }

    /// <summary>
    /// Adds the end of the page when the last scroll was too small to be kept on its own. The frame must
    /// overlap what is already there by a good margin, so a blinking caret can't add anything.
    /// </summary>
    private void TryAcceptPendingAutoFrame()
    {
        if (_pendingAutoFrame is null || _stitchedResult is null)
            return;

        var frame = _pendingAutoFrame;
        _pendingAutoFrame = null;
        var match = TryAppendScrollingFrame(_stitchedResult, frame, 0, 0, _bestIgnoreBottomOffset, _captureCts.Token);
        if (match.Success && match.MatchCount >= frame.Height / 4)
        {
            AppendMatchedFrame(frame, match);
            return;
        }

        match.Image?.Dispose();
        frame.Dispose();
    }

    private void ReleaseSelectionPreview()
    {
        _screenshot?.Dispose();
        _screenshot = null;
    }

    protected override void Dispose(bool disposing)
    {
        if (disposing)
        {
            CloseCaptureBorder();
            if (IsHandleCreated)
                CaptureWindowExclusion.Unregister(Handle);
            _captureCts.Cancel();
            _magHelper?.Dispose();
            _escapeHook?.Dispose();
            _escapeHook = null;
            _selectionAdorner?.Dispose();
            _selectionAdorner = null;
            _captureTimer?.Stop();
            _captureTimer?.Dispose();
            _controlBar?.Dispose();
            ClearPendingAutoFrame();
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
    }
}
