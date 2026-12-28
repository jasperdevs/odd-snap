using System.Drawing;
using System.Windows.Forms;
using OddSnap.Helpers;
using OddSnap.Models;

namespace OddSnap.Capture;

public sealed partial class RegionOverlayForm
{
    protected override void OnMouseDoubleClick(MouseEventArgs e)
    {
        if (e.Button != MouseButtons.Left || MapEditorMouse(e) is not { } mapped) return;
        e = mapped;
        if (_resizer is not null)
        {
            // Not right away: the mouse is still to be released on this window, which capturing closes.
            if (_selectionRect.Contains(e.Location))
                BeginInvoke(FinishAdjusting);
            return;
        }

        // Double-click inside the text being edited selects a word.
        if (_isTyping && GetActiveTextRect().Contains(e.Location))
        {
            _textSelecting = false;
            SelectWordInActiveText(e.Location);
            return;
        }
        // Double-click on any committed text to edit it (works in any mode)
        int hitIdx = HitTestText(e.Location);
        if (hitIdx >= 0)
        {
            CloseCaptureMagnifier();
            var ta = GetTextAnnotations()[hitIdx];
            _mode = CaptureMode.Text;
            BeginEditingTextAnnotation(ta);
            Invalidate();
        }
    }

    protected override void OnMouseMove(MouseEventArgs e)
    {
        if (HandleColorPickerDrag(e.Location) || HandleTextStyleSliderDrag(e.Location) || TryContinueEditorPan(e) || ContinueAdjusting(e.Location))
            return;

        e = MapEditorMouse(e) ?? e;
        if (_mode == CaptureMode.Freeform && _isSelecting)
        {
            _selectionEnd = e.Location;
            UpdateSelectionCaptureChrome(e.Location);

            if (_freeformPoints.Count == 0)
            {
                _freeformPoints.Add(e.Location);
                Invalidate(GetFreeformRepaintBounds(_freeformPoints));
            }
            else
            {
                var last = _freeformPoints[^1];
                int dx = e.Location.X - last.X;
                int dy = e.Location.Y - last.Y;
                if ((dx * dx) + (dy * dy) >= 9)
                {
                    var oldDirty = GetFreeformRepaintBounds(_freeformPoints);
                    bool wasFilled = ShouldFillFreeformPreview(_freeformPoints);
                    _freeformPoints.Add(e.Location);
                    _hasDragged = true;
                    var newDirty = GetFreeformRepaintBounds(_freeformPoints);
                    if (ShouldFillFreeformPreview(_freeformPoints) != wasFilled)
                        Invalidate(); // dark around it from here on
                    else
                        Invalidate(Rectangle.Union(oldDirty, newDirty));
                }
            }
            return;
        }

        if (_isSelecting &&
            _mode is CaptureMode.Rectangle or CaptureMode.Center or CaptureMode.Ocr or CaptureMode.Scan or CaptureMode.Sticker)
        {
            QueueSelectionDragMove(e.Location);
            return;
        }

        bool needsRepaint = false;
        bool toolbarDirty = false;

        if (UpdateToolbarAnchorForClientPoint(e.Location))
            toolbarDirty = true;

        if (_textSelecting && _isTyping && _textBox != null)
        {
            int idx = GetTextCharIndexAt(e.Location);
            int start = Math.Min(_textSelectionAnchor, idx);
            int end = Math.Max(_textSelectionAnchor, idx);
            _textBox.SelectionStart = start;
            _textBox.SelectionLength = end - start;
            Invalidate(InflateForRepaint(Rectangle.Round(GetActiveTextRect()), 16));
            return;
        }

        if (_textDragging && _isTyping)
        {
            var now = DateTime.UtcNow;
            if (_lastTextDragLocation != Point.Empty &&
                Math.Abs(e.Location.X - _lastTextDragLocation.X) < 2 &&
                Math.Abs(e.Location.Y - _lastTextDragLocation.Y) < 2)
                return;

            if (_lastTextDragFrameUtc != default &&
                (now - _lastTextDragFrameUtc).TotalMilliseconds < UiChrome.FrameIntervalMs)
                return;

            _lastTextDragLocation = e.Location;
            _lastTextDragFrameUtc = now;
            ClearCrosshairGuides();
            SetSnapGuides(false, false);
            var oldRect = Rectangle.Round(GetActiveTextRect());
            var oldToolbarRect = Rectangle.Round(GetTextToolbarBounds());
            var desiredTextPos = new Point(e.Location.X - _textDragOffset.X, e.Location.Y - _textDragOffset.Y);
            var snappedTextPos = SnapTextPositionToGlobalCenter(desiredTextPos);
            _textPos = snappedTextPos;
            InvalidateActiveTextLayout();
            var newRect = Rectangle.Round(GetActiveTextRect());
            var newToolbarRect = Rectangle.Round(GetTextToolbarBounds());
            InvalidateLiveTransform(
                Rectangle.Union(oldRect, oldToolbarRect),
                Rectangle.Union(newRect, newToolbarRect));
            return;
        }

        // Text resize drag - each handle pulls in its own direction
        if (_textResizing && _isTyping)
        {
            ClearCrosshairGuides();
            SetSnapGuides(false, false);
            var oldRect = Rectangle.Round(GetActiveTextRect());
            var oldToolbarRect = Rectangle.Round(GetTextToolbarBounds());
            float totalDx = e.Location.X - _textResizeStart.X;
            float totalDy = e.Location.Y - _textResizeStart.Y;
            float delta = _textResizeHandle switch
            {
                0 => (-totalDx - totalDy) * 0.15f,
                1 => (totalDx - totalDy) * 0.15f,
                2 => (-totalDx + totalDy) * 0.15f,
                3 => (totalDx + totalDy) * 0.15f,
                _ => 0
            };
            _textFontSize = Math.Clamp(_textResizeStartFontSize + delta, 10f, 120f);
            InvalidateActiveTextLayout();
            var newRect = Rectangle.Round(GetActiveTextRect());
            var newToolbarRect = Rectangle.Round(GetTextToolbarBounds());
            InvalidateLiveTransform(
                Rectangle.Union(oldRect, oldToolbarRect),
                Rectangle.Union(newRect, newToolbarRect));
            return;
        }

        int btn = GetToolbarButtonAt(e.Location);
        if (btn != _hoveredButton)
        {
            _hoveredButton = btn;
            toolbarDirty = true;
            UpdateToolbarTooltip(e.Location);
        }

        // Text toolbar button hover tracking
        int prevTextBtn = _hoveredTextBtn;
        _hoveredTextBtn = -1;
        if (_isTyping)
            _hoveredTextBtn = GetTextToolbarButtonAt(e.Location);
        if (_hoveredTextBtn != prevTextBtn)
        {
            UpdateTextToolbarTooltip();
            needsRepaint = true;
        }

        UpdateLineRowHover(e.Location);

        if (ContinueChangingDrawing(e.Location))
            return;

        // Cursor: show appropriate cursor for context
        System.Windows.Forms.Cursor target;
        if (_fontPickerOpen && _fontPickerRect.Contains(e.Location))
        {
            target = IsPointInFontPickerSearch(e.Location) ? Cursors.IBeam
                : IsPointInFontPickerList(e.Location) ? Cursors.Hand
                : Cursors.Default;
        }
        else if (_emojiPickerOpen && _emojiPickerRect.Contains(e.Location))
        {
            target = IsPointInEmojiPickerSearch(e.Location) ? Cursors.IBeam
                : IsPointInEmojiPickerItem(e.Location) ? Cursors.Hand
                : Cursors.Default;
        }
        else if (_colorPickerOpen && _colorPickerRect.Contains(e.Location))
            target = IsPointInColorPickerSwatch(e.Location) ? Cursors.Hand : Cursors.Default;
        else if (_toolbarRect.Contains(e.Location))
            target = btn >= 0 ? Cursors.Hand : Cursors.Default;
        else if (_textStylePopupOpen && _textStylePopupRect.Contains(e.Location))
            target = IsOnTextStyleControl(e.Location) ? Cursors.Hand : Cursors.Default;
        else if (_isTyping && _textToolbarRect.Contains(e.Location))
            target = _hoveredTextBtn >= 0 ? Cursors.Hand : Cursors.Default;
        else if (_isTyping)
        {
            int h = GetTextHandle(e.Location);
            if (h >= 0) target = h is 0 or 3 ? Cursors.SizeNWSE : Cursors.SizeNESW;
            else if (GetActiveTextRect().Contains(e.Location)) target = Cursors.IBeam;
            else if (IsOnActiveTextMoveFrame(e.Location)) target = Cursors.SizeAll;
            else target = Cursors.Default;
        }
        else if (_mode == CaptureMode.Draw && (_isSelecting ? _preserveStrokePoints : !SmoothFreehand || Native.User32.IsPenInput()))
            target = Cursors.Default;
        else if (GetSelectionCursor(e.Location) is { } forDrawing)
            target = forDrawing;
        else if (_mode == CaptureMode.Text && !_isTyping)
            target = Cursors.IBeam;
        else
            target = Cursors.Cross;

        if (!Cursor.Equals(target)) Cursor = target;

        _prevCursorPos = _lastCursorPos;
        var prevCursor = _lastCursorPos;
        var oldCursor = prevCursor == Point.Empty ? e.Location : prevCursor;
        _lastCursorPos = e.Location;

        if (_mode == CaptureMode.ColorPicker)
        {
            UpdateColorPicker(e.Location);
            return;
        }

        if (!_isSelecting && ShouldShowCaptureMagnifierAt(e.Location))
            UpdateCaptureMagnifier(GetDrawnPoint(e.Location));
        else if (IsCaptureMagnifierOpen && !ShouldShowCaptureMagnifierAt(e.Location))
            CloseCaptureMagnifier();

        switch (_mode)
        {
            case CaptureMode.Rectangle when !_isSelecting:
            case CaptureMode.Center when !_isSelecting:
            case CaptureMode.Ocr when !_isSelecting:
            case CaptureMode.Scan when !_isSelecting:
            case CaptureMode.Sticker when !_isSelecting:
                if (_mode == CaptureMode.Center)
                {
                    var oldDetect = _autoDetectRect;
                    ResetAutoDetectUpdateQueue();
                    _autoDetectRect = Rectangle.Empty;
                    _autoDetectActive = false;
                    InvalidateAutoDetectChrome(oldDetect, Rectangle.Empty);
                }
                else if (IsPointInOverlayUi(e.Location))
                {
                    // The screen stays as it is on the way to a button, instead of getting light and dark again.
                    ResetAutoDetectUpdateQueue();
                }
                else
                {
                    QueueAutoDetectRectUpdate(e.Location);
                }
                break;
            case CaptureMode.CutOut when _isCuttingOut:
                InvalidateLivePreview(GetCutOutBand(_cutOutStart, oldCursor, out _), GetCutOutBand(_cutOutStart, e.Location, out _), 4);
                break;
            case CaptureMode.Highlight when _isHighlighting:
                InvalidateLivePreview(NormRect(_highlightStart, oldCursor), NormRect(_highlightStart, e.Location), 18);
                break;
            case CaptureMode.RectShape when _isRectShapeDragging:
            case CaptureMode.CircleShape when _isCircleShapeDragging:
            case CaptureMode.Line when _isLineDragging:
            case CaptureMode.Arrow when _isArrowDragging:
                InvalidateLivePreview(GetDrawingInProgressExtent(oldCursor), GetDrawingInProgressExtent(e.Location), 0);
                break;
            case CaptureMode.Ruler when _isRulerDragging:
                InvalidateLivePreview(GetRulerPaintBounds(_rulerStart, GetRulerEnd(oldCursor)), GetRulerPaintBounds(_rulerStart, GetRulerEnd(e.Location)), 0);
                break;
            case CaptureMode.Blur or CaptureMode.Blackout or CaptureMode.Spotlight when _isBlurring:
                InvalidateLivePreview(NormRect(_blurStart, oldCursor), NormRect(_blurStart, e.Location), 18);
                break;
            case CaptureMode.Eraser when _isEraserDragging:
                InvalidateLivePreview(NormRect(_eraserStart, oldCursor), NormRect(_eraserStart, e.Location), 18);
                break;
            case CaptureMode.Magnifier:
                InvalidateLivePreview(GetMagnifierPreviewRect(oldCursor), GetMagnifierPreviewRect(e.Location), 10);
                break;
            case CaptureMode.Emoji when _isPlacingEmoji:
                InvalidateLivePreview(GetEmojiPreviewRect(oldCursor), GetEmojiPreviewRect(e.Location), 10);
                break;
            case CaptureMode.Draw when _isSelecting:
                if (_currentStroke is { Count: > 0 })
                {
                    if ((ModifierKeys & Keys.Shift) != 0)
                    {
                        var oldDirty = GetDrawingInProgressExtent(e.Location);
                        var start = _currentStroke[0];
                        var constrained = GetConstrainedDrawPoint(e.Location);
                        _currentStroke.Clear();
                        _currentStroke.Add(start);
                        _currentStroke.Add(constrained);
                        InvalidateLivePreview(oldDirty, GetDrawingInProgressExtent(e.Location), 0);
                    }
                    else
                    {
                        Invalidate(AddToCurrentStroke(_currentStroke, e.Location));
                    }
                }
                break;
            case CaptureMode.CurvedArrow when _isCurvedArrowDragging:
                var oldCurve = GetDrawingInProgressExtent(e.Location);
                _currentCurvedArrow?.Add(e.Location);
                InvalidateLivePreview(oldCurve, GetDrawingInProgressExtent(e.Location), 0);
                break;
        }

        // Font picker hover
        if (_fontPickerOpen)
        {
            int itemH = FontPickerItemHeight, pad = FontPickerPad, searchBarH = FontPickerSearchHeight;
            int listY = _fontPickerRect.Y + pad + searchBarH + pad;
            int relY = e.Location.Y - listY;
            int idx = _fontPickerScroll + relY / itemH;
            int newHover = (relY >= 0 && idx < GetFilteredFonts().Length) ? idx : -1;
            if (newHover != _fontPickerHovered) { _fontPickerHovered = newHover; toolbarDirty = true; }
        }

        // Emoji picker hover
        if (_emojiPickerOpen)
        {
            var filtered = GetFilteredEmojiPalette();
            int cols = EmojiPickerColumns, emojiSize = EmojiPickerIconSize, pad = EmojiPickerPadding;
            int searchBarH = EmojiPickerSearchBarHeight;
            int gridY = _emojiPickerRect.Y + pad + searchBarH + pad;
            int relX = e.Location.X - _emojiPickerRect.X - pad;
            int relY = e.Location.Y - gridY;
            int col = relX / (emojiSize + pad);
            int row = relY / (emojiSize + pad);
            int idx = (_emojiScrollOffset + row) * cols + col;
            int newHover = (col >= 0 && col < cols && relY >= 0 && idx < filtered.Length) ? idx : -1;
            if (newHover != _emojiHovered) { _emojiHovered = newHover; toolbarDirty = true; }
        }

        if (_textSelecting || _textDragging || _textResizing || _isSelectDragging || _isSelectResizing
            || (_mode == CaptureMode.Draw && target == Cursors.Default))
            ClearCrosshairGuides();
        else
            UpdateCrosshairGuides(_lastCursorPos);

        if (needsRepaint)
            Invalidate();

        if (toolbarDirty)
            RefreshToolbar();
    }

    /// <summary>Adds a point and returns what looks different now, with the thickness and shadow of the line.</summary>
    private Rectangle AddToCurrentStroke(List<Point> stroke, Point point)
    {
        var change = Rectangle.Round(SketchRenderer.AddFreehandPoint(stroke, point, _preserveStrokePoints));
        int reach = 20 + (int)(6 * _lineWeight);
        return Rectangle.Inflate(change, reach, reach);
    }

    private void InvalidateLiveTransform(Rectangle oldBounds, Rectangle newBounds)
    {
        var oldDirty = InflateForRepaint(oldBounds, 28);
        var newDirty = InflateForRepaint(newBounds, 28);

        if (!oldDirty.IsEmpty && !newDirty.IsEmpty)
            Invalidate(Rectangle.Union(oldDirty, newDirty));
        else if (!oldDirty.IsEmpty)
            Invalidate(oldDirty);
        else if (!newDirty.IsEmpty)
            Invalidate(newDirty);
        else
            Invalidate();
    }

    private void UpdateSelectionCaptureChrome(Point location)
    {
        UpdateCrosshairGuides(location);

        if (ShowCaptureMagnifier && ShouldShowCaptureMagnifierAt(location))
            UpdateCaptureMagnifier(location);
        else if (IsCaptureMagnifierOpen)
            CloseCaptureMagnifier();
    }

    private static bool IsRegionSelectionDragMode(CaptureMode mode) =>
        mode is CaptureMode.Rectangle or CaptureMode.Center or CaptureMode.Ocr or CaptureMode.Scan or CaptureMode.Sticker;

    private void QueueSelectionDragMove(Point location)
    {
        _pendingSelectionMovePoint = location;

        var now = Environment.TickCount64;
        if (_lastSelectionMoveFrameMs == 0 ||
            now - _lastSelectionMoveFrameMs >= UiChrome.FrameIntervalMs)
        {
            _selectionMoveQueued = false;
            _selectionMoveTimer.Stop();
            ProcessSelectionDragMove(location);
            _lastSelectionMoveFrameMs = now;
            return;
        }

        _selectionMoveQueued = true;
        if (_selectionMoveTimer.Enabled)
            return;

        var remaining = UiChrome.FrameIntervalMs - (int)Math.Min(int.MaxValue, now - _lastSelectionMoveFrameMs);
        _selectionMoveTimer.Interval = Math.Max(1, remaining);
        _selectionMoveTimer.Start();
    }

    private void FlushPendingSelectionDragMove()
    {
        _selectionMoveTimer.Stop();
        if (!_selectionMoveQueued)
            return;

        _selectionMoveQueued = false;
        if (!_isSelecting || !IsRegionSelectionDragMode(_mode))
            return;

        ProcessSelectionDragMove(_pendingSelectionMovePoint);
        _lastSelectionMoveFrameMs = Environment.TickCount64;
    }

    private void ResetSelectionDragMoveQueue()
    {
        _selectionMoveTimer.Stop();
        _selectionMoveQueued = false;
        _pendingSelectionMovePoint = Point.Empty;
        _lastSelectionMoveFrameMs = 0;
    }

    private Rectangle ReachScreenEdges(Rectangle area, Point end)
    {
        if (IsEditor)
            return area;
        area.Offset(_virtualBounds.Location);
        area = ScreenEdges.Reach(area, new Point(end.X + _virtualBounds.X, end.Y + _virtualBounds.Y), _screenBounds ??= [.. Native.MonitorAreas.All().Select(monitor => monitor.Bounds)]);
        area.Offset(-_virtualBounds.X, -_virtualBounds.Y);
        return area;
    }

    private void ProcessSelectionDragMove(Point location)
    {
        if (!_isSelecting || !IsRegionSelectionDragMode(_mode))
            return;

        _autoDetectActive = false;
        ResetAutoDetectUpdateQueue();

        var oldSelectionRect = _selectionRect;
        var oldSelectionCursor = _selectionEnd;
        var nextSelectionEnd = location;
        var nextSelectionRect = _mode == CaptureMode.Center
            ? GetCenterSelectionRect(_selectionStart, nextSelectionEnd)
            : _mode == CaptureMode.Rectangle && (ModifierKeys & Keys.Shift) != 0
            ? GetSquareSelectionRect(_selectionStart, nextSelectionEnd)
            : ReachScreenEdges(NormRect(_selectionStart, nextSelectionEnd), nextSelectionEnd);

        if (nextSelectionEnd == oldSelectionCursor && nextSelectionRect == oldSelectionRect)
            return;

        _selectionEnd = nextSelectionEnd;
        _selectionRect = nextSelectionRect;
        if (_selectionRect.Width > 3 || _selectionRect.Height > 3)
            _hasDragged = true;
        _hasSelection = _selectionRect.Width > 2 && _selectionRect.Height > 2;
        InvalidateSelectionChrome(oldSelectionRect, oldSelectionCursor, _selectionRect, _selectionEnd);
        UpdateSelectionCaptureChrome(location);
    }

    private void InvalidateLivePreview(Rectangle oldBounds, Rectangle newBounds, int pad)
    {
        var oldDirty = InflateForRepaint(oldBounds, pad);
        var newDirty = InflateForRepaint(newBounds, pad);

        // Smear-proofing: always re-invalidate whatever the previous frame painted,
        // so any pixels a tool drew outside its declared bounds still get cleared.
        var prevPaint = _lastLivePreviewPaintExtent;
        _lastLivePreviewPaintExtent = Rectangle.Empty;

        Rectangle union = Rectangle.Empty;
        static Rectangle Add(Rectangle u, Rectangle r)
        {
            if (r.Width <= 0 || r.Height <= 0) return u;
            if (u.Width <= 0 || u.Height <= 0) return r;
            return Rectangle.Union(u, r);
        }
        union = Add(union, oldDirty);
        union = Add(union, newDirty);
        union = Add(union, prevPaint);

        if (union.Width > 0 && union.Height > 0)
            Invalidate(union);
    }

    private static float GetPathLength(List<Point> points)
    {
        float length = 0f;
        for (int i = 1; i < points.Count; i++)
        {
            float dx = points[i].X - points[i - 1].X;
            float dy = points[i].Y - points[i - 1].Y;
            length += MathF.Sqrt(dx * dx + dy * dy);
        }
        return length;
    }

    protected override void OnMouseUp(MouseEventArgs e)
    {
        if (_cancelOnRightUp)
        {
            if (e.Button == MouseButtons.Right) Cancel();
            return;
        }

        if (TryEndEditorPan() || e.Button != MouseButtons.Left) return;
        if (EndColorPickerDrag() || EndTextStyleSliderDrag() || EndAdjusting()) return;
        e = MapEditorMouse(e) ?? e;
        if (_isSelecting && IsRegionSelectionDragMode(_mode))
        {
            _pendingSelectionMovePoint = e.Location;
            _selectionMoveQueued = true;
            FlushPendingSelectionDragMove();
        }
        SetSnapGuides(false, false);

        if (EndChangingDrawing()) return;
        // End text move/resize
        if (_textSelecting) { _textSelecting = false; return; }
        if (_textDragging) { _textDragging = false; RefreshOverlayUiChrome(); return; }
        if (_textResizing) { _textResizing = false; _textResizeHandle = -1; RefreshOverlayUiChrome(); return; }
        switch (_mode)
        {
            case CaptureMode.CutOut when _isCuttingOut:
                FinishCutOut(e.Location);
                break;
            case CaptureMode.Highlight when _isHighlighting:
                _isHighlighting = false;
                var hlRect = NormRect(_highlightStart, e.Location);
                if (hlRect.Width > 2 && hlRect.Height > 2)
                    AddAnnotation(new HighlightAnnotation(hlRect, DefaultHighlightColor));
                Invalidate(InflateForRepaint(hlRect));
                break;
            case CaptureMode.RectShape when _isRectShapeDragging:
                _isRectShapeDragging = false;
                var rectShape = GetShapeRect(e.Location);
                if (rectShape.Width > 2 && rectShape.Height > 2)
                    AddAnnotation(new RectShapeAnnotation(rectShape, _toolColor, _fillShapes));
                Invalidate(InflateForRepaint(rectShape));
                break;
            case CaptureMode.CircleShape when _isCircleShapeDragging:
                _isCircleShapeDragging = false;
                var circleShape = GetShapeRect(e.Location);
                if (circleShape.Width > 2 && circleShape.Height > 2)
                    AddAnnotation(new CircleShapeAnnotation(circleShape, _toolColor, _fillShapes));
                Invalidate(InflateForRepaint(circleShape));
                break;
            case CaptureMode.Magnifier:
                if (_isPlacingMagnifier && ShowsMagnifierPreview(e.Location))
                {
                    AddAnnotation(CreateMagnifier(e.Location));
                    Invalidate(GetMagnifierPreviewRect(e.Location));
                }

                _isPlacingMagnifier = false;
                break;
            case CaptureMode.Draw when _isSelecting:
                _isSelecting = false;
                if (_preserveStrokePoints && _currentStroke is { Count: > 0 } points && points[^1] != e.Location)
                    points.Add(e.Location);
                if (_currentStroke is not null && _currentStroke.Count >= (_preserveStrokePoints ? 1 : 2))
                {
                    if ((ModifierKeys & Keys.Shift) != 0)
                    {
                        var start = _currentStroke[0];
                        var constrainedEnd = GetConstrainedDrawPoint(e.Location);
                        _currentStroke.Clear();
                        _currentStroke.Add(start);
                        _currentStroke.Add(constrainedEnd);
                    }
                    AddAnnotation(new DrawStroke(_currentStroke, _toolColor) { PreservePoints = _preserveStrokePoints });
                    Invalidate(InflateForRepaint(BoundsOfPoints(_currentStroke, 6)));
                }
                _currentStroke = null;
                break;
            case CaptureMode.Line when _isLineDragging:
                _isLineDragging = false;
                var lineEnd = Straighten(_lineStart, e.Location);
                float ldx = lineEnd.X - _lineStart.X;
                float ldy = lineEnd.Y - _lineStart.Y;
                if (MathF.Sqrt(ldx * ldx + ldy * ldy) > 5)
                    AddAnnotation(new LineAnnotation(_lineStart, lineEnd, _toolColor));
                Invalidate(InflateForRepaint(RectFromPoints(_lineStart, lineEnd, 1)));
                break;
            case CaptureMode.Ruler when _isRulerDragging:
                _isRulerDragging = false;
                var rulerEnd = GetRulerEnd(e.Location);
                float rdx = rulerEnd.X - _rulerStart.X;
                float rdy = rulerEnd.Y - _rulerStart.Y;
                if (MathF.Sqrt(rdx * rdx + rdy * rdy) > 3)
                    AddAnnotation(new RulerAnnotation(_rulerStart, rulerEnd));
                Invalidate(Rectangle.Union(GetRulerPaintBounds(_rulerStart, rulerEnd), _lastLivePreviewPaintExtent.Width > 0 ? _lastLivePreviewPaintExtent : GetRulerPaintBounds(_rulerStart, rulerEnd)));
                _lastLivePreviewPaintExtent = Rectangle.Empty;
                break;
            case CaptureMode.Arrow when _isArrowDragging:
                _isArrowDragging = false;
                var end = Straighten(_arrowStart, e.Location);
                float dx = end.X - _arrowStart.X;
                float dy = end.Y - _arrowStart.Y;
                if (MathF.Sqrt(dx * dx + dy * dy) > 5)
                    AddAnnotation(new ArrowAnnotation(_arrowStart, end, _toolColor));
                Invalidate(InflateForRepaint(RectFromPoints(_arrowStart, end, 1)));
                break;
            case CaptureMode.CurvedArrow when _isCurvedArrowDragging:
                _isCurvedArrowDragging = false;
                if (_currentCurvedArrow is { Count: >= 2 } && GetPathLength(_currentCurvedArrow) > 5f)
                {
                    AddAnnotation(new CurvedArrowAnnotation(_currentCurvedArrow, _toolColor));
                    Invalidate(InflateForRepaint(BoundsOfPoints(_currentCurvedArrow, 10)));
                }
                _currentCurvedArrow = null;
                break;
            case CaptureMode.Blur or CaptureMode.Blackout or CaptureMode.Spotlight when _isBlurring:
                _isBlurring = false;
                var blurRect = NormRect(_blurStart, e.Location);
                if (blurRect.Width > 3 && blurRect.Height > 3)
                    AddAnnotation(_mode switch
                    {
                        CaptureMode.Blackout => new BlackoutRect(blurRect),
                        CaptureMode.Spotlight => new SpotlightAnnotation(blurRect),
                        _ => new BlurRect(blurRect),
                    });
                Invalidate(_mode == CaptureMode.Spotlight ? ClientRectangle : InflateForRepaint(blurRect));
                break;
            case CaptureMode.Eraser when _isEraserDragging:
                _isEraserDragging = false;
                var eraserRect = NormRect(_eraserStart, e.Location);
                if (eraserRect.Width > 1 && eraserRect.Height > 1)
                    AddAnnotation(new EraserFill(eraserRect, _eraserColor));
                Invalidate(InflateForRepaint(eraserRect));
                break;
            case CaptureMode.Rectangle when _isSelecting:
            case CaptureMode.Center when _isSelecting:
            case CaptureMode.Ocr when _isSelecting:
            case CaptureMode.Scan when _isSelecting:
            case CaptureMode.Sticker when _isSelecting:
                _isSelecting = false;
                CloseCaptureMagnifier();
                if (IsEditor)
                {
                    CropEditor(_hasDragged ? _selectionRect : Rectangle.Empty);
                    break;
                }

                bool isCenter = _mode == CaptureMode.Center;
                bool isOcr = _mode == CaptureMode.Ocr;
                bool isScan = _mode == CaptureMode.Scan;
                bool isSticker = _mode == CaptureMode.Sticker;
                if (isCenter && _selectionRect.Width > 2 && _selectionRect.Height > 2)
                {
                    _autoDetectRect = Rectangle.Empty;
                    _autoDetectActive = false;
                    ChooseRegion(_selectionRect);
                }
                else if (isCenter)
                {
                    _hasSelection = false;
                    Invalidate();
                }
                else if (!_hasDragged)
                {
                    var clicked = WindowDetector.ClickedWindow(_clickAutoDetectRect, e.Location);
                    _clickAutoDetectRect = Rectangle.Empty;
                    ClickedWindowBounds = clicked;
                    var clickRect = clicked.IsEmpty
                        ? new Rectangle(0, 0, _screenshot.Width, _screenshot.Height)
                        : clicked;
                    if (isOcr) OcrRegionSelected?.Invoke(clickRect);
                    else if (isScan) ScanRegionSelected?.Invoke(clickRect);
                    else if (isSticker) StickerRegionSelected?.Invoke(clickRect);
                    else ChooseRegion(clickRect);
                }
                else if (_selectionRect.Width > 2 && _selectionRect.Height > 2)
                {
                    _autoDetectRect = Rectangle.Empty;
                    _autoDetectActive = false;
                    if (isOcr) OcrRegionSelected?.Invoke(_selectionRect);
                    else if (isScan) ScanRegionSelected?.Invoke(_selectionRect);
                    else if (isSticker) StickerRegionSelected?.Invoke(_selectionRect);
                    else ChooseRegion(_selectionRect);
                }
                else { _hasSelection = false; Invalidate(); }
                break;
            case CaptureMode.Freeform when _isSelecting:
                _isSelecting = false;
                CloseCaptureMagnifier();
                if (!_hasDragged)
                    RegionSelected?.Invoke(new Rectangle(0, 0, _screenshot.Width, _screenshot.Height));
                else if (_freeformPoints.Count > 2) CompleteFreeform();
                break;
        }
    }

    protected override void OnMouseLeave(EventArgs e)
    {
        base.OnMouseLeave(e);

        // Check if the cursor actually left the form area. Child/overlay windows
        // (toolbar, crosshair guides) trigger spurious mouse-leave events while
        // the cursor is still logically within our bounds.
        var screenPos = System.Windows.Forms.Cursor.Position;
        var clientPos = PointToClient(screenPos);
        bool actuallyLeft = clientPos.X < 0 || clientPos.Y < 0
            || clientPos.X >= ClientSize.Width || clientPos.Y >= ClientSize.Height;

        if (actuallyLeft)
        {
            _hoveredButton = -1;
            CloseCaptureMagnifier();
            ResetAutoDetectUpdateQueue();
            ClearCrosshairGuides();
            _prevCursorPos = _lastCursorPos;
            _lastCursorPos = Point.Empty;
            _autoDetectRect = Rectangle.Empty;
            _autoDetectActive = false;
            Invalidate();
            RefreshToolbar();
        }
    }

    protected override void OnMouseWheel(MouseEventArgs e)
    {
        if (_fontPickerOpen)
        {
            int visibleCount = FontPickerVisibleCount;
            int maxScroll = Math.Max(0, GetFilteredFonts().Length - visibleCount);
            _fontPickerScroll = Math.Clamp(_fontPickerScroll + (e.Delta > 0 ? -1 : 1), 0, maxScroll);
            RefreshToolbar();
        }
        else if (_emojiPickerOpen)
        {
            var filtered = GetFilteredEmojiPalette();
            int cols = EmojiPickerColumns, visibleRows = EmojiPickerVisibleRows;
            int totalRows = (filtered.Length + cols - 1) / cols;
            int maxScroll = Math.Max(0, totalRows - visibleRows);
            int oldScroll = _emojiScrollOffset;
            _emojiScrollOffset = Math.Clamp(_emojiScrollOffset + (e.Delta > 0 ? -1 : 1), 0, maxScroll);
            if (_emojiScrollOffset != oldScroll)
                QueueEmojiWarmup();
            RefreshToolbar();
        }
        else if (_mode == CaptureMode.Emoji && _isPlacingEmoji)
        {
            // Scroll wheel changes emoji size
            var oldPreview = GetEmojiPreviewRect(_lastCursorPos);
            _emojiPlaceSize = Math.Clamp(_emojiPlaceSize + (e.Delta > 0 ? 4f : -4f), 16f, 128f);
            Invalidate(Rectangle.Union(InflateForRepaint(oldPreview), InflateForRepaint(GetEmojiPreviewRect(_lastCursorPos))));
        }
        else if (IsEditor && !_isTyping && !_isSelecting)
        {
            ZoomEditor(e.Delta > 0 ? EditorZoomStep : 1 / EditorZoomStep, e.Location);
        }
        else
        {
            StepThroughParts(e.Delta, e.Location);
        }
        base.OnMouseWheel(e);
    }
}
