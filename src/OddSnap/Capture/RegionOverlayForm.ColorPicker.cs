using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Drawing.Text;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Windows.Forms;
using OddSnap.Helpers;
using OddSnap.Models;

namespace OddSnap.Capture;

public sealed partial class RegionOverlayForm
{
    private bool _pickerReady;
    private bool _pickerBusy;
    private int _lastPickedArgb;
    private int _lastRenderedPickerArgb;
    private int _lastRenderedCapturePickerArgb;
    private Point _lastRenderedPickerPoint = Point.Empty;
    private Point _lastRenderedCapturePickerPoint = Point.Empty;
    private Point _pendingPickerPoint;
    private bool _pickerUpdateQueued;
    private readonly System.Diagnostics.Stopwatch _pickerStopwatch = System.Diagnostics.Stopwatch.StartNew();
    private PickerMagnifierForm? _pickerForm;
    private Point _pendingCapturePickerPoint;
    private bool _capturePickerUpdateQueued;
    private readonly System.Diagnostics.Stopwatch _capturePickerStopwatch = System.Diagnostics.Stopwatch.StartNew();

    private void OnPickerTick(object? sender, EventArgs e)
    {
        if (_pickerBusy)
            return;

        bool didWork = false;

        if (_pickerUpdateQueued && _pickerStopwatch.ElapsedMilliseconds >= UiChrome.FrameIntervalMs)
        {
            _pickerUpdateQueued = false;
            RenderColorPickerFrame(_pendingPickerPoint);
            didWork = true;
        }

        if (_capturePickerUpdateQueued && _capturePickerStopwatch.ElapsedMilliseconds >= UiChrome.FrameIntervalMs)
        {
            _capturePickerUpdateQueued = false;
            RenderCaptureMagnifierFrame(_pendingCapturePickerPoint);
            didWork = true;
        }

        if (_captureMagnifierVisible)
        {
            var cursorPoint = PointToClient(System.Windows.Forms.Cursor.Position);
            if (!ClientRectangle.Contains(cursorPoint) || !ShouldShowCaptureMagnifierAt(cursorPoint))
            {
                CloseCaptureMagnifier();
            }
            didWork = true;
        }

        if (_emojiWarmupPending && _emojiPickerOpen)
        {
            WarmEmojiPickerCacheBatch();
            didWork = true;
        }

        if (!didWork && !_pickerUpdateQueued && !_capturePickerUpdateQueued && !_emojiWarmupPending)
            _pickerTimer.Stop();
    }

    private void EnsurePickerForm()
    {
        if (_pickerForm != null) return;
        _pickerForm = new PickerMagnifierForm();
        var _ = _pickerForm.Handle;
        WindowDetector.RegisterIgnoredWindow(_pickerForm.Handle);
    }

    internal void UpdateColorPicker(Point overlayPoint)
    {
        _pendingPickerPoint = overlayPoint;
        _pickerUpdateQueued = true;
        if (!_pickerBusy)
            RenderColorPickerFrame(overlayPoint);
    }

    private void RenderColorPickerFrame(Point overlayPoint)
    {
        if (_pickerBusy) return;
        if (_pickerReady &&
            overlayPoint == _lastRenderedPickerPoint &&
            _lastPickedArgb == _lastRenderedPickerArgb &&
            _pickerForm != null)
            return;

        _pickerBusy = true;
        try
        {
            _pickerReady = true;
            _pickerCursorPos = overlayPoint;
            BuildMagnifier();
            EnsurePickerForm();
            var pickerForm = _pickerForm;
            if (pickerForm is null)
                return;

            var place = PlaceMagnifier(_pickerCursorPos, showInfo: true);
            pickerForm.Left = place.X + _virtualBounds.X;
            pickerForm.Top = place.Y + _virtualBounds.Y;
            if (!pickerForm.Visible)
                pickerForm.Show(this);
            pickerForm.UpdateMagnifier(_magBitmap, _pickerCursorPos, _pickedColor, _hexStr, _rgbStr);
            _lastRenderedPickerPoint = overlayPoint;
            _lastRenderedPickerArgb = _lastPickedArgb;
            _pickerStopwatch.Restart();
        }
        finally
        {
            _pickerBusy = false;
        }
    }

    internal void UpdateCaptureMagnifier(Point overlayPoint)
    {
        if (!ShouldShowCaptureMagnifierAt(overlayPoint))
        {
            CloseCaptureMagnifier();
            return;
        }

        _pendingCapturePickerPoint = overlayPoint;
        _capturePickerUpdateQueued = true;
        bool isSelectingCapture = _isSelecting &&
            (_mode is CaptureMode.Rectangle or CaptureMode.Center or CaptureMode.Ocr or CaptureMode.Scan or CaptureMode.Sticker or CaptureMode.Freeform);

        if (!_pickerBusy && (!isSelectingCapture || _capturePickerStopwatch.ElapsedMilliseconds >= UiChrome.FrameIntervalMs))
        {
            RenderCaptureMagnifierFrame(overlayPoint);
        }
        else if (!_pickerTimer.Enabled)
        {
            _pickerTimer.Start();
        }
    }

    private void RenderCaptureMagnifierFrame(Point overlayPoint)
    {
        if (!ShouldShowCaptureMagnifierAt(overlayPoint))
        {
            CloseCaptureMagnifier();
            return;
        }

        if (_lastRenderedCapturePickerPoint == overlayPoint &&
            _lastPickedArgb == _lastRenderedCapturePickerArgb &&
            _captureMagnifierVisible)
            return;

        _pickerCursorPos = overlayPoint;
        BuildMagnifier();

        var oldBounds = _captureMagnifierBounds;
        _captureMagnifierBounds = PlaceCaptureMagnifier(_pickerCursorPos);
        _captureMagnifierVisible = true;
        InvalidateCaptureMagnifier(oldBounds);
        InvalidateCaptureMagnifier(_captureMagnifierBounds);
        _lastRenderedCapturePickerPoint = overlayPoint;
        _lastRenderedCapturePickerArgb = _lastPickedArgb;
        _capturePickerStopwatch.Restart();
        if (!_pickerTimer.Enabled)
            _pickerTimer.Start();
    }

    private void CloseMagWindow()
    {
        if (_pickerForm != null)
            WindowDetector.UnregisterIgnoredWindow(_pickerForm.Handle);
        _pickerForm?.Close();
        _pickerForm?.Dispose();
        _pickerForm = null;
        _pickerUpdateQueued = false;
        _pickerReady = false;
        _capturePickerUpdateQueued = false;
    }

    internal bool IsCaptureMagnifierOpen => _captureMagnifierVisible;

    private void CloseCaptureMagnifier()
    {
        if (_captureMagnifierVisible)
            InvalidateCaptureMagnifier(_captureMagnifierBounds);
        _captureMagnifierVisible = false;
        _captureMagnifierBounds = Rectangle.Empty;
        _capturePickerUpdateQueued = false;
        _lastRenderedCapturePickerPoint = Point.Empty;
        _lastMagnifierSamplePoint = new Point(-1, -1);
        _capturePickerStopwatch.Reset();
        _capturePickerStopwatch.Start();
    }

    private void InvalidateCaptureMagnifier(Rectangle bounds)
    {
        if (bounds.IsEmpty)
            return;

        Invalidate(InflateForRepaint(bounds, 10));
    }

    /// <summary>Behind the size label while selecting, so the two never cover each other or the selection.</summary>
    private Rectangle PlaceCaptureMagnifier(Point cursor)
    {
        var ruler = _isRulerDragging ? new RulerAnnotation(_rulerStart, cursor) : _isSelectResizing ? _selectPreviewAnnotation as RulerAnnotation : null;
        if (ruler is not null)
            return PlaceMagnifier(cursor, showInfo: false, NormRect(ruler.From, ruler.To), opposite: Rectangle.Round(GetRulerLabel(ruler.From, ruler.To).Bounds));

        if (!_isSelecting)
            return PlaceMagnifier(cursor, showInfo: false, GetDrawingStart() is { } start ? NormRect(start, cursor) : default);

        bool freeform = _mode == CaptureMode.Freeform;
        var selection = !freeform ? _selectionRect : ShouldFillFreeformPreview(_freeformPoints) ? GetFreeformBounds(_freeformPoints) : Rectangle.Empty;
        // Drawing around something goes in every direction, so there the labels keep to one side.
        var onScreen = freeform ? Rectangle.Empty : selection;
        var readout = SelectionSizeReadout.GetBounds(GetReadoutCursorPoint(), selection, _readoutFont, ClientRectangle,
            GetSelectionReadoutDetails(GetReadoutCursorPoint()), onScreen);
        return PlaceMagnifier(cursor, showInfo: false, onScreen, readout);
    }

    /// <summary>Where the drawing that is being pulled open began.</summary>
    private Point? GetDrawingStart() =>
        _isLineDragging ? _lineStart
        : _isArrowDragging ? _arrowStart
        : _isRectShapeDragging || _isCircleShapeDragging ? _shapeStart
        : _isHighlighting ? _highlightStart
        : _isBlurring ? _blurStart
        : _isEraserDragging ? _eraserStart
        : _isCuttingOut ? _cutOutStart
        : _isSelectResizing && _selectResizeOriginalAnnotation is { } changing && HasEnds(changing) ? Point.Round(GetHandles(changing)[1 - _selectResizeHandle])
        : null;

    /// <summary>Where the drawing ends for this pointer. With Shift, a line is straight and does not end at the pointer.</summary>
    private Point GetDrawnPoint(Point pointer) =>
        _isRulerDragging ? GetRulerEnd(pointer)
        : _isLineDragging ? Straighten(_lineStart, pointer)
        : _isArrowDragging ? Straighten(_arrowStart, pointer)
        : pointer;

    private Rectangle PlaceMagnifier(Point cursor, bool showInfo, Rectangle selection = default, Rectangle readout = default, Rectangle opposite = default) =>
        CursorLabelPlacement.Place(cursor, selection, new Size(PickerMagnifierForm.TotalW, PickerMagnifierForm.GetTotalHeight(showInfo)), ClientRectangle, 12, readout, opposite);

    /// <summary>The color under a click. The magnifier only knows the one where the mouse last moved, which may be elsewhere or nowhere yet.</summary>
    private string HexAt(Point point)
    {
        var pixel = new Rectangle(Math.Clamp(point.X, 0, _bmpW - 1), Math.Clamp(point.Y, 0, _bmpH - 1), 1, 1);
        if (ScreenshotPixelSampler.CopyArgbRegion(_screenshot, pixel, out var copied) is not { Length: > 0 } pixels || copied != pixel)
            return _hexStr;
        var color = Color.FromArgb(pixels[0]);
        return $"{color.R:X2}{color.G:X2}{color.B:X2}";
    }

    private void BuildMagnifier()
    {
        int cx = Math.Clamp(_pickerCursorPos.X, 0, _bmpW - 1);
        int cy = Math.Clamp(_pickerCursorPos.Y, 0, _bmpH - 1);
        int half = Grid / 2;
        var requestedSample = new Rectangle(cx - half, cy - half, Grid, Grid);
        var samplePixels = ScreenshotPixelSampler.CopyArgbRegion(_screenshot, requestedSample, out var copiedSample);

        int SampleAt(int sx, int sy)
        {
            if ((uint)sx >= (uint)_bmpW || (uint)sy >= (uint)_bmpH)
                return ScreenshotPixelSampler.OpaqueBlack;

            if (samplePixels.Length == 0 || !copiedSample.Contains(sx, sy))
                return ScreenshotPixelSampler.OpaqueBlack;

            return samplePixels[((sy - copiedSample.Y) * copiedSample.Width) + (sx - copiedSample.X)];
        }

        var samplePoint = new Point(cx, cy);
        int argb = SampleAt(cx, cy);
        bool colorChanged = argb != _lastPickedArgb;
        bool sampleChanged = samplePoint != _lastMagnifierSamplePoint;
        _lastPickedArgb = argb;
        _pickedColor = Color.FromArgb(argb);
        if (colorChanged)
        {
            _hexStr = $"{_pickedColor.R:X2}{_pickedColor.G:X2}{_pickedColor.B:X2}";
            _rgbStr = $"{_pickedColor.R}, {_pickedColor.G}, {_pickedColor.B}";
        }

        if (!sampleChanged)
            return;

        _lastMagnifierSamplePoint = samplePoint;

        // Fill grid pixels directly into the mag bitmap buffer
        Array.Fill(_magPixels, unchecked((int)0xFF202020));

        for (int gy = 0; gy < Grid; gy++)
        {
            int sy = cy - half + gy;
            for (int gx = 0; gx < Grid; gx++)
            {
                int sx = cx - half + gx;
                int c = SampleAt(sx, sy);

                int ox = PPad + gx * Cell;
                int oy = PPad + gy * Cell;
                for (int py = 0; py < Cell - 1; py++)
                {
                    int row = (oy + py) * PW + ox;
                    for (int px = 0; px < Cell - 1; px++)
                        _magPixels[row + px] = c;
                    _magPixels[row + Cell - 1] = Lighten(c, 15);
                }
                int bot = (oy + Cell - 1) * PW + ox;
                int gl = Lighten(c, 15);
                for (int px = 0; px < Cell; px++)
                    _magPixels[bot + px] = gl;
            }
        }

        // Center pixel border
        int bx = PPad + half * Cell, by = PPad + half * Cell;
        const int w = unchecked((int)0xFFFFFFFF);
        for (int i = -1; i <= Cell; i++)
        {
            SetMagPx(bx + i, by - 1, w); SetMagPx(bx + i, by + Cell, w);
            SetMagPx(bx - 1, by + i, w); SetMagPx(bx + Cell, by + i, w);
        }

        var bitsLock = _magBitmap.LockBits(new Rectangle(0, 0, PW, PH),
            ImageLockMode.WriteOnly, PixelFormat.Format32bppArgb);
        try
        {
            Marshal.Copy(_magPixels, 0, bitsLock.Scan0, _magPixels.Length);
        }
        finally
        {
            _magBitmap.UnlockBits(bitsLock);
        }
    }

    // Overlay no longer paints the color picker or its crosshair.

    private void SetMagPx(int x, int y, int v)
    {
        if ((uint)x < (uint)PW && (uint)y < (uint)PH)
            _magPixels[y * PW + x] = v;
    }

    private static int Lighten(int c, int amt)
    {
        int r = Math.Min(((c >> 16) & 0xFF) + amt, 255);
        int gg = Math.Min(((c >> 8) & 0xFF) + amt, 255);
        int b = Math.Min((c & 0xFF) + amt, 255);
        return unchecked((int)0xFF000000) | (r << 16) | (gg << 8) | b;
    }
}
