using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Text;
using System.IO;
using System.Windows.Forms;
using OddSnap.Native;
using OddSnap.Helpers;
using OddSnap.Models;
using OddSnap.Services;

namespace OddSnap.Capture;

/// <summary>Where and how one recording is made in a given format.</summary>
public sealed record RecordingTarget(
    RecordingFormat Format, int Fps, string SavePath, bool RecordMicrophone, bool RecordDesktopAudio, WebcamOptions? Webcam);

/// <summary>
/// Two-phase form: first shows fullscreen overlay for region selection (RecordingForm.Area.cs is the end of that),
/// then stays fullscreen but transparent during recording while a separate
/// capture-excluded toolbar window provides recording controls.
/// </summary>
public sealed partial class RecordingForm : ScreenPixelForm
{
    private const int RecordingWarmupDelayMs = 260;

    /// <summary>Fires with (filePath, firstFrameBitmap). Caller must dispose the bitmap.</summary>
    public event Action<string, Bitmap?>? RecordingCompleted;
    public event Action<Exception>? RecordingFailed;
    public event Action? RecordingCancelled;
    public event Action? EncodingStarted;

    /// <summary>Static reference to the current recording form for external stop control.</summary>
    public static RecordingForm? Current { get; private set; }

    private enum State { Selecting, Adjusting, CountingDown, Recording, Encoding }

    private Bitmap? _screenshot;
    private readonly GdiBlitSource _backgroundBlit = new();
    private readonly Rectangle _virtualBounds;
    private State _state = State.Selecting;

    // Selection
    private bool _isDragging;
    private bool _hasDragged;
    private Point _dragStart;
    private Point _selectionCursor;
    private Rectangle _selection;
    private Rectangle _autoDetectRect;
    private Rectangle _clickAutoDetectRect;
    private readonly WindowDetectionMode _windowDetectionMode;

    // Recording
    private GifRecorder? _recorder;
    private VideoRecorder? _videoRecorder;
    private int _recordingStopRequested;
    private int _fps;
    private readonly int _maxDuration;
    private Models.RecordingFormat _format;
    private readonly int _maxHeight;
    private readonly bool _showCursor;
    private bool _recordMic;
    private readonly string? _micDeviceId;
    private bool _recordDesktop;
    private readonly string? _desktopDeviceId;
    private Models.WebcamOptions? _webcam;
    private readonly bool _showMagnifier;
    private readonly CaptureMagnifierHelper? _magHelper;
    private LiveSelectionAdornerForm? _selectionAdorner;
    private CaptureEscapeKeyHook? _escapeHook;
    private readonly CancellationTokenSource _windowSnapshotCts = new();
    private System.Windows.Forms.Timer? _tickTimer;
    private readonly WindowBehind _windowBehind = new();
    private System.Windows.Forms.Timer? _stayOnTopTimer;
    private string _savePath;

    /// <summary>Set when the format can still be changed while choosing the area.</summary>
    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    public Func<RecordingFormat, RecordingTarget>? TargetForFormat { get; init; }

    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    public bool ShowClicks { get; init; }

    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    public RecordingEncoder Encoder { get; init; }

    /// <summary>Which keys to show in the recording, or null for none.</summary>
    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    public RecordingKeys? ShownKeys { get; init; }

    /// <summary>Seconds to cut off the start and end of the finished recording.</summary>
    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    public (double Start, double End) Trim { get; init; }

    private RecordingInputOverlay? _inputOverlay;

    private CaptureControlBar? _controlBar;
    private RecordingBorder? _recordingBorder;
    private RecordingSurroundings? _surroundings;

    // TransparencyKey color - any color that won't appear in UI
    private static readonly Color TransKey = Color.FromArgb(1, 2, 3);

    // Cached GDI objects for paint
    private readonly Font _readoutFont = UiChrome.ChromeFont(UiChrome.SmallText, FontStyle.Bold);
    private readonly Font _hintFont = CaptureHint.CreateFont();
    private RecordingFormatBar? _formatBar;

    public RecordingForm(Bitmap? screenshot, Rectangle virtualBounds, int fps, string savePath,
                         Models.RecordingFormat format = Models.RecordingFormat.GIF, int maxHeight = 0,
                         bool showCursor = false,
                         bool recordMic = false, string? micDeviceId = null,
                         bool recordDesktop = false, string? desktopDeviceId = null,
                         bool showMagnifier = false,
                         WindowDetectionMode windowDetectionMode = WindowDetectionMode.WindowOnly,
                         Models.WebcamOptions? webcam = null)
    {
        _webcam = webcam;
        Theme.Refresh();
        _screenshot = screenshot;
        _virtualBounds = virtualBounds;
        _fps = fps;
        _maxDuration = 3600; // of a GIF, which is huge long before that
        _savePath = savePath;
        _format = format;
        _maxHeight = maxHeight;
        _showCursor = showCursor;
        _recordMic = recordMic;
        _micDeviceId = micDeviceId;
        _recordDesktop = recordDesktop;
        _desktopDeviceId = desktopDeviceId;
        _showMagnifier = showMagnifier;
        _windowDetectionMode = Enum.IsDefined(windowDetectionMode)
            ? windowDetectionMode
            : WindowDetectionMode.WindowOnly;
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
        if (TargetForFormat is not null)
            _formatBar = new RecordingFormatBar(SelectionHint, _hintFont, _virtualBounds);
        WindowDetector.RegisterIgnoredWindow(Handle);
        var pointer = PointToClient(Cursor.Position);
        if (ClientRectangle.Contains(pointer) && !IsOnFormatBar(pointer))
            UpdateAutoDetectRect(pointer);
    }

    protected override void OnShown(EventArgs e)
    {
        Update();
        Dwm.TrySetCloak(Handle, false);
        base.OnShown(e);
        // Do not apply WDA_EXCLUDEFROMCAPTURE to this full-screen surface.
        // On some Windows 10 hybrid/HDR systems it blanks the whole recording region.
        User32.SetWindowPos(Handle, User32.HWND_TOPMOST, 0, 0, 0, 0,
            User32.SWP_NOMOVE | User32.SWP_NOSIZE | User32.SWP_SHOWWINDOW);
        User32.SetForegroundWindow(Handle);
        Activate();
        Focus();
        _escapeHook = CaptureEscapeKeyHook.Install(this, CancelFromEscape);
        // The area, the bar and the border belong to this window, so they come along.
        _stayOnTopTimer = new System.Windows.Forms.Timer { Interval = 100 };
        _stayOnTopTimer.Tick += (_, _) =>
        {
            if (Visible)
                _windowBehind.KeepBelow(Handle);
        };
        _stayOnTopTimer.Start();
        _selectionAdorner?.Show(this);
        QueueWindowSnapshot();
    }

    // ─── Selection phase ──────────────────────────────────────────────

    protected override bool ProcessCmdKey(ref Message msg, Keys keyData)
    {
        if ((keyData & Keys.KeyCode) == Keys.Escape)
        {
            CancelFromEscape();
            return true;
        }
        if (HandleAreaKey(keyData))
            return true;
        if (_state == State.Selecting && TargetForFormat is not null && keyData is Keys.Tab or (Keys.Tab | Keys.Shift))
        {
            int count = RecordingFormatBar.Formats.Length;
            int current = Array.FindIndex(RecordingFormatBar.Formats, choice => choice.Format == _format);
            SwitchFormat(RecordingFormatBar.Formats[(current + (keyData == Keys.Tab ? 1 : count - 1)) % count].Format);
            return true;
        }
        return base.ProcessCmdKey(ref msg, keyData);
    }

    /// <summary>Changes the format of this recording only; the one in Settings stays.</summary>
    private void SwitchFormat(RecordingFormat format)
    {
        if (TargetForFormat is null || format == _format)
            return;

        (_format, _fps, _savePath, _recordMic, _recordDesktop, _webcam) = TargetForFormat(format);
        Invalidate();
    }

    private bool IsOnFormatBar(Point location) => _formatBar is not null && !_isDragging && _formatBar.Bounds.Contains(location);

    private void UpdateFormatBarHover(Point location)
    {
        if (_formatBar is null)
            return;

        var hovered = IsOnFormatBar(location) ? _formatBar.FormatAt(location) : null;
        Cursor = !IsOnFormatBar(location) ? Cursors.Cross : hovered is null ? Cursors.Default : Cursors.Hand;
        if (hovered == _formatBar.Hovered)
            return;

        _formatBar.Hovered = hovered;
        Invalidate(_formatBar.Bounds);
    }

    protected override void OnKeyDown(KeyEventArgs e)
    {
        if (e.KeyCode == Keys.Escape)
        {
            e.Handled = true;
            e.SuppressKeyPress = true;
            CancelFromEscape();
            return;
        }

        base.OnKeyDown(e);
    }

    private void CancelFromEscape()
    {
        // A recording is only thrown away with its own button.
        if (_state is State.Recording or State.Encoding)
            return;

        RecordingCancelled?.Invoke();
        Close();
    }

    protected override void OnMouseDown(MouseEventArgs e)
    {
        if (_state == State.Selecting && IsOnFormatBar(e.Location))
        {
            if (e.Button == MouseButtons.Left && _formatBar!.FormatAt(e.Location) is { } format)
                SwitchFormat(format);
            return;
        }

        if (_state == State.Adjusting && e.Button == MouseButtons.Left)
        {
            if (_resizer?.Begin(e.Location) == true)
                return;
            ChooseAgain();
        }

        if (_state == State.Selecting && e.Button == MouseButtons.Left)
        {
            _clickAutoDetectRect = _autoDetectRect.Contains(e.Location)
                ? _autoDetectRect
                : Rectangle.Empty;
            _autoDetectRect = Rectangle.Empty;
            _isDragging = true;
            _hasDragged = false;
            _dragStart = e.Location;
            _selectionCursor = e.Location;
            _selection = Rectangle.Empty;
            if (_formatBar is not null) // out of the way while dragging
                Invalidate(InflateForRepaint(_formatBar.Bounds, 4));
            UpdateLiveSelectionAdorner();
        }
        else if (_state == State.Recording && e.Button == MouseButtons.Left)
        {
            // Recording controls live in CaptureControlBar so they can be
            // excluded from screen/GIF capture without excluding this full-screen surface.
        }
    }

    protected override void OnMouseMove(MouseEventArgs e)
    {
        if (_state == State.Selecting)
        {
            UpdateFormatBarHover(e.Location);
            if (IsOnFormatBar(e.Location))
            {
                _magHelper?.Close();
                return;
            }

            if (_isDragging)
            {
                var oldSelection = _selection;
                var oldCursor = _selectionCursor;
                _selection = DraggedArea(e.Location);
                if (!_hasDragged)
                {
                    int dx = e.Location.X - _dragStart.X;
                    int dy = e.Location.Y - _dragStart.Y;
                    _hasDragged = ((long)dx * dx) + ((long)dy * dy) >= 9;
                }
                _selectionCursor = e.Location;
                UpdateLiveSelectionAdorner();
                InvalidateSelectionChrome(oldSelection, oldCursor, _selection, e.Location);
            }
            else
            {
                UpdateAutoDetectRect(e.Location);
            }
            _magHelper?.Update(e.Location, this, _virtualBounds, _isDragging ? _selection : Rectangle.Empty, _isDragging ? GetReadoutBounds(e.Location) : Rectangle.Empty);
            return;
        }
        if (_state == State.Adjusting)
            DragArea(e.Location);
        else
            Cursor = Cursors.Default;
    }

    protected override void OnMouseDoubleClick(MouseEventArgs e)
    {
        base.OnMouseDoubleClick(e);
        if (_state == State.Adjusting && e.Button == MouseButtons.Left && _selection.Contains(e.Location))
            StartCountdown();
    }

    protected override void OnMouseUp(MouseEventArgs e)
    {
        if (_state == State.Adjusting)
        {
            EndDraggingArea();
            return;
        }

        if (_state == State.Selecting && _isDragging && e.Button == MouseButtons.Left)
        {
            _isDragging = false;
            var detectedWindow = _hasDragged
                ? Rectangle.Empty
                : WindowDetector.ClickedWindow(_clickAutoDetectRect, e.Location);
            _selection = ResolveRecordingSelection(
                _hasDragged,
                DraggedArea(e.Location),
                detectedWindow);
            _clickAutoDetectRect = Rectangle.Empty;
            _selectionCursor = e.Location;
            UpdateLiveSelectionAdorner();
            if (_selection.Width > 10 && _selection.Height > 10)
                AreaChosen();
            else
            {
                Invalidate();
            }
        }
    }

    // ─── Paint ────────────────────────────────────────────────────────

    protected override void OnPaint(PaintEventArgs e)
    {
        var g = e.Graphics;

        if (_state is State.Selecting or State.Adjusting)
            PaintSelectionPhase(g, e.ClipRectangle);
        else
            g.Clear(TransKey);
    }

    private void PaintSelectionPhase(Graphics g, Rectangle clip)
    {
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.CompositingMode = CompositingMode.SourceOver;
        g.CompositingQuality = CompositingQuality.AssumeLinear;
        g.InterpolationMode = InterpolationMode.NearestNeighbor;
        g.PixelOffsetMode = PixelOffsetMode.None;
        g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;

        var screenshot = _screenshot;
        if (screenshot is null)
            g.Clear(UiChrome.SurfaceWindowBackground);
        else if (ClientSize == screenshot.Size)
            _backgroundBlit.Blit(g, screenshot, clip);
        else
            g.DrawImage(screenshot, ClientRectangle,
                new Rectangle(0, 0, screenshot.Width, screenshot.Height),
                GraphicsUnit.Pixel);

        var chosen = SelectionFrameRenderer.IsShown(_selection) ? _selection : _isDragging ? _clickAutoDetectRect : _autoDetectRect;
        if (!chosen.IsEmpty)
        {
            SelectionFrameRenderer.DimAround(g, chosen, clip);
            SelectionFrameRenderer.DrawFrame(g, chosen, ClientRectangle);
        }

        if (_selection.Width > 2 && _selection.Height > 2)
        {
            if (_resizer is not null)
            {
                _resizer.PaintHandles(g);
                return;
            }

            SelectionSizeReadout.Draw(
                g,
                PointToClient(Cursor.Position),
                _selection,
                _readoutFont,
                ClientRectangle,
                GetRecordingReadoutDetails());
        }
        else if (!_autoDetectRect.IsEmpty)
        {
            SelectionSizeReadout.Draw(
                g,
                PointToClient(Cursor.Position),
                _autoDetectRect,
                _readoutFont,
                ClientRectangle,
                GetRecordingReadoutDetails(),
                onScreen: Rectangle.Empty);
        }
        else if (_formatBar is null)
        {
            CaptureHint.Draw(g, SelectionHint, _hintFont, CaptureHint.GetBounds(SelectionHint, _hintFont, _virtualBounds));
        }

        if (!_isDragging)
            _formatBar?.Paint(g, _format);
    }

    private string SelectionHint => _windowDetectionMode == WindowDetectionMode.Off
        ? "Drag to select recording area"
        : "Click a window or drag to select recording area";

    private void UpdateLiveSelectionAdorner()
    {
        if (_selectionAdorner is null)
            return;

        _selectionAdorner.SetSelection(_selection, PointToClient(Cursor.Position), GetRecordingReadoutDetails());
    }

    private void QueueWindowSnapshot()
    {
        WindowDetector.ClearSnapshot();
        if (_windowDetectionMode == WindowDetectionMode.Off)
            return;

        var cancellationToken = _windowSnapshotCts.Token;
        _ = Task.Run(async () =>
        {
            try
            {
                await Task.Delay(40, cancellationToken).ConfigureAwait(false);
                cancellationToken.ThrowIfCancellationRequested();
                WindowDetector.SnapshotWindows(_virtualBounds);
            }
            catch (OperationCanceledException)
            {
            }
            catch
            {
                // Live hit testing remains available if snapshot creation fails.
            }
        });
    }

    private void UpdateAutoDetectRect(Point location) => SetAutoDetectRect(ResolveWindowRect(location));

    private void SetAutoDetectRect(Rectangle detected)
    {
        if (detected == _autoDetectRect)
            return;

        var previous = _autoDetectRect;
        _autoDetectRect = detected;
        if (previous.IsEmpty != detected.IsEmpty)
        {
            Invalidate(); // dark around it, or light again
            return;
        }

        var previousDirty = InflateForRepaint(previous, 16);
        var detectedDirty = InflateForRepaint(detected, 16);
        var dirty = previousDirty.IsEmpty
            ? detectedDirty
            : detectedDirty.IsEmpty
                ? previousDirty
                : Rectangle.Union(previousDirty, detectedDirty);
        if (!dirty.IsEmpty)
            Invalidate(dirty);
    }

    private Rectangle ResolveWindowRect(Point location)
    {
        if (_windowDetectionMode == WindowDetectionMode.Off)
            return Rectangle.Empty;

        if (WindowDetector.TryGetSnapshotDetectionRectAtPoint(
                location,
                _virtualBounds,
                _windowDetectionMode,
                out var detected))
        {
            return detected;
        }

        return WindowDetector.GetFastDetectionRectAtPoint(
            location,
            _virtualBounds,
            _windowDetectionMode);
    }

    internal static Rectangle ResolveRecordingSelection(
        bool hasDragged,
        Rectangle draggedSelection,
        Rectangle detectedWindow) =>
        hasDragged ? draggedSelection : detectedWindow;

    private string GetRecordingStatus()
    {
        var elapsed = _recorder?.Elapsed ?? _videoRecorder?.Elapsed ?? TimeSpan.Zero;
        string time = $"{(int)elapsed.TotalMinutes:D2}:{elapsed.Seconds:D2}";
        return IsPaused ? $"{LocalizationService.Translate("Paused")}  {time}" : time;
    }

    private Rectangle[]? _screenBounds;

    private Rectangle DraggedArea(Point end)
    {
        var area = NormRect(_dragStart, end);
        area.Offset(_virtualBounds.Location);
        area = ScreenEdges.Reach(area, new Point(end.X + _virtualBounds.X, end.Y + _virtualBounds.Y), _screenBounds ??= [.. Native.MonitorAreas.All().Select(monitor => monitor.Bounds)]);
        area.Offset(-_virtualBounds.X, -_virtualBounds.Y);
        return area;
    }

    private static Rectangle NormRect(Point a, Point b)
    {
        int x = Math.Min(a.X, b.X), y = Math.Min(a.Y, b.Y);
        return new Rectangle(x, y, Math.Abs(a.X - b.X), Math.Abs(a.Y - b.Y));
    }

    private static Rectangle InflateForRepaint(Rectangle rect, int pad = 8)
    {
        if (rect.Width <= 0 || rect.Height <= 0)
            return Rectangle.Empty;

        rect.Inflate(pad, pad);
        return rect;
    }

    private string GetRecordingFormatLabel()
        => Array.Find(RecordingFormatBar.Formats, choice => choice.Format == _format).Label;

    private string[] GetRecordingReadoutDetails()
        => [$"{GetRecordingFormatLabel()}  {_fps} FPS"];

    private Rectangle GetReadoutBounds(Point cursor) => SelectionSizeReadout.GetBounds(
            cursor,
            _selection,
            _readoutFont,
            ClientRectangle,
            GetRecordingReadoutDetails());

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
            ClientRectangle,
            GetRecordingReadoutDetails());
        if (!readoutBounds.IsEmpty)
            dirty = Rectangle.Union(dirty, InflateForRepaint(readoutBounds, 10));

        return dirty;
    }

    protected override void Dispose(bool disposing)
    {
        if (disposing)
        {
            Current = null;
            if (IsHandleCreated)
                User32.ShowWindow(Handle, User32.SW_HIDE); // before its picture is gone
            if (IsHandleCreated)
            {
                CaptureWindowExclusion.Unregister(Handle);
                WindowDetector.UnregisterIgnoredWindow(Handle);
            }
            _windowSnapshotCts.Cancel();
            WindowDetector.ClearSnapshot();
            _inputOverlay?.Dispose();
            _escapeHook?.Dispose();
            _escapeHook = null;
            _tickTimer?.Dispose();
            _stayOnTopTimer?.Dispose();
            EndCountdown();
            _surroundings?.Dispose();
            _controlBar?.Dispose();
            _controlBar = null;
            _recordingBorder?.Dispose();
            _recordingBorder = null;
            // Still here only when it was neither stopped nor discarded. Leaving the app would wait for it forever.
            bool abandoned = _recorder is not null || _videoRecorder is not null;
            _recorder?.Dispose();
            _videoRecorder?.Dispose();
            if (abandoned)
                MarkFinished();
            _magHelper?.Dispose();
            _selectionAdorner?.Dispose();
            _selectionAdorner = null;
            _backgroundBlit.Dispose();
            _screenshot?.Dispose();
            _screenshot = null;
            _readoutFont.Dispose();
            _hintFont.Dispose();
            _windowSnapshotCts.Dispose();
        }
        base.Dispose(disposing);
    }

}
