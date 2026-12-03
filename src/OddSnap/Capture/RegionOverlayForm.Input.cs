using System.Drawing;
using System.Windows.Forms;
using OddSnap.Models;

namespace OddSnap.Capture;

public sealed partial class RegionOverlayForm
{
    protected override void OnMouseDown(MouseEventArgs e)
    {
        Focus();
        if (DateTime.UtcNow < _suppressOverlayClickUntilUtc)
            return;

        if (e.Button == MouseButtons.Right && HandleColorPickerRightClick(e.Location)) return;
        if (e.Button == MouseButtons.Right) { Cancel(); return; }
        if (e.Button != MouseButtons.Left) return;

        int btn = GetToolbarButtonAt(e.Location);
        if (btn >= 0)
        {
            CloseCaptureMagnifier();
            if (btn == BtnCount - 1) { Cancel(); return; }     // close
            if (btn == ColorButtonIndex) { ToggleColorPicker(); return; } // color dot
            if (_moreButtonIndex >= 0 && btn == _moreButtonIndex)
            {
                if (_flyoutOpen)
                    CloseMoreToolsDropdown();
                else
                    ShowMoreToolsDropdown();
                return;
            }
            if (btn < _mainBarTools.Length)
                ActivateToolbarItem(_mainBarTools[btn]);
            return;
        }

        if (_flyoutOpen)
        {
            CloseCaptureMagnifier();
            CloseMoreToolsDropdown();
            return;
        }

        if (!ToolDef.IsCaptureTool(_mode))
            CloseCaptureMagnifier();

        // Color picker popup: check if clicked a swatch
        if (_colorPickerOpen)
        {
            if (HandleColorPickerClick(e.Location))
                return;
            _colorPickerOpen = false;
            Invalidate(InflateForRepaint(GetColorPickerBounds(), 12));
        }

        // Text style popup
        if (_textStylePopupOpen)
        {
            if (HandleTextStylePopupClick(e.Location))
                return;
            _textStylePopupOpen = false;
            Invalidate();
            RefreshToolbar();
            if (_textToolbarRect.Contains(e.Location))
                return;
        }

        // Font picker popup
        if (_fontPickerOpen)
        {
            if (HandleFontPickerClick(e.Location))
                return;
            _fontPickerOpen = false;
            HideFontSearchBox();
            Invalidate(InflateForRepaint(GetFontPickerBounds(), 12));
        }

        // Emoji picker popup: check if clicked an emoji
        if (_emojiPickerOpen)
        {
            if (HandleEmojiPickerClick(e.Location))
                return;
            // Clicked outside picker
            _emojiPickerOpen = false;
            HideEmojiSearchBox();
            Invalidate(InflateForRepaint(GetEmojiPickerBounds(), 12));
        }

        // Emoji placing: click to stamp
        if (_mode == CaptureMode.Emoji && _isPlacingEmoji && _selectedEmoji != null)
        {
            var pos = new Point(e.Location.X - (int)(_emojiPlaceSize / 2), e.Location.Y - (int)(_emojiPlaceSize / 2));
            AddAnnotation(new EmojiAnnotation(pos, _selectedEmoji, _emojiPlaceSize));
            Invalidate(InflateForRepaint(GetEmojiPreviewRect(e.Location)));
            return;
        }

        // If typing text: check toolbar buttons, resize handles, drag, or commit
        if (_isTyping)
        {
            // Text formatting toolbar buttons
            switch (GetTextToolbarButtonAt(e.Location))
            {
                case TextBtnBold:
                    ApplyTextStyleChange(() => _textBold = !_textBold, relayout: true);
                    return;
                case TextBtnItalic:
                    ApplyTextStyleChange(() => _textItalic = !_textItalic, relayout: true);
                    return;
                case TextBtnStroke:
                    ApplyTextStyleChange(() => _textStroke = !_textStroke, relayout: false);
                    return;
                case TextBtnShadow:
                    ApplyTextStyleChange(() => _textShadow = !_textShadow, relayout: false);
                    return;
                case TextBtnBackground:
                    ApplyTextStyleChange(() => _textBackground = !_textBackground, relayout: true);
                    return;
                case TextBtnStyle:
                    ToggleTextStylePopup();
                    return;
                case TextBtnSizeDown:
                    StepTextSize(-1);
                    return;
                case TextBtnSizeUp:
                    StepTextSize(1);
                    return;
            }
            if (_textColorBtnRect.Contains(e.Location))
            {
                _fontPickerOpen = false;
                HideFontSearchBox();
                _colorPickerForText = true;
                _textStylePopupOpen = false;
                _colorPickerOpen = !_colorPickerOpen;
                if (_colorPickerOpen)
                    SyncColorPickerFromToolColor();
                Invalidate();
                RefreshToolbar();
                return;
            }
            if (_textFontBtnRect.Contains(e.Location))
            {
                _colorPickerOpen = false;
                _textStylePopupOpen = false;
                _fontPickerOpen = !_fontPickerOpen;
                _fontPickerScroll = 0; _fontSearch = ""; _filteredFonts = null;
                if (_fontPickerOpen) ShowFontSearchBox(); else HideFontSearchBox();
                Invalidate();
                RefreshToolbar();
                return;
            }
            // Absorb click on the toolbar background
            if (_textToolbarRect.Contains(e.Location))
                return;

            int handle = GetTextHandle(e.Location);
            if (handle >= 0)
            {
                _textResizeHandle = handle;
                _textResizing = true;
                _textResizeStart = e.Location;
                _textResizeStartFontSize = _textFontSize;
                _lastTextDragLocation = Point.Empty;
                _lastTextDragFrameUtc = default;
                Invalidate();
                return;
            }
            // Inside the text: place the caret / select, like any Windows text box.
            if (GetActiveTextRect().Contains(e.Location) && _textBox != null)
            {
                int index = GetTextCharIndexAt(e.Location);
                bool extend = (ModifierKeys & Keys.Shift) == Keys.Shift;
                if (!extend)
                    _textSelectionAnchor = index;
                int start = Math.Min(_textSelectionAnchor, index);
                _textBox.Focus();
                _textBox.Select(start, Math.Abs(index - _textSelectionAnchor));
                _textSelecting = true;
                Invalidate(InflateForRepaint(Rectangle.Round(GetActiveTextRect()), 16));
                return;
            }
            // On the frame around the text: drag to move it.
            if (IsOnActiveTextMoveFrame(e.Location))
            {
                _textDragging = true;
                _lastTextDragLocation = Point.Empty;
                _lastTextDragFrameUtc = default;
                _textDragOffset = new Point(e.Location.X - _textPos.X, e.Location.Y - _textPos.Y);
                ClearCrosshairGuides();
                Invalidate();
                return;
            }
            // Clicked outside -- commit
            CommitText();
            return;
        }

        // In Text mode, check if clicking on an existing committed text to re-edit
        if (_mode == CaptureMode.Text)
        {
            int hitIdx = HitTestText(e.Location);
            if (hitIdx >= 0)
            {
                var ta = GetTextAnnotations()[hitIdx];
                BeginEditingTextAnnotation(ta);
                _textDragging = true;
                _lastTextDragLocation = Point.Empty;
                _lastTextDragFrameUtc = default;
                _textDragOffset = new Point(e.Location.X - _textPos.X, e.Location.Y - _textPos.Y);
                RefreshOverlayUiChrome();
                Invalidate();
                return;
            }
        }

        // Select tool: check resize handles first, then hit-test annotations
        if (_mode == CaptureMode.Select)
        {
            // Check resize handles on already-selected annotation
            int handle = GetSelectHandle(e.Location);
            if (handle >= 0 && _selectedAnnotationIndex >= 0)
            {
                _isSelectResizing = true;
                _selectResizeHandle = handle;
                _selectDragStart = e.Location;
                _selectHandleBounds = GetAnnotationBounds(_undoStack[_selectedAnnotationIndex]);
                _selectResizeOriginalAnnotation = _undoStack[_selectedAnnotationIndex];
                _selectPreviewAnnotation = _selectResizeOriginalAnnotation;
                _renderSkipIndex = _selectedAnnotationIndex;
                MarkCommittedAnnotationsDirty();
                ClearCrosshairGuides();
                Invalidate();
                return;
            }

            int hit = HitTestAnnotation(e.Location);
            if (hit >= 0)
            {
                _selectedAnnotationIndex = hit;
                _isSelectDragging = true;
                var bounds = GetAnnotationBounds(_undoStack[hit]);
                _selectPreviewAnnotation = _undoStack[hit];
                _selectDragStart = e.Location;
                _selectDragOffset = new Point(e.Location.X - bounds.X, e.Location.Y - bounds.Y);
                _renderSkipIndex = hit;
                MarkCommittedAnnotationsDirty();
                ClearCrosshairGuides();
                Invalidate();
            }
            else
            {
                _selectedAnnotationIndex = -1;
                Invalidate();
            }
            return;
        }

        if (_mode == CaptureMode.ColorPicker)
        {
            ColorPicked?.Invoke(_hexStr);
            return;
        }

        _hasDragged = false;
        switch (_mode)
        {
            case CaptureMode.Rectangle:
            case CaptureMode.Center:
            case CaptureMode.Ocr:
            case CaptureMode.Scan:
            case CaptureMode.Sticker:
            case CaptureMode.Upscale:
                HideToolbarForCaptureTool();
                var previousSelectionRect = _selectionRect;
                var previousAutoDetectRect = _autoDetectRect;
                bool previousSelectionVisible = _hasSelection;
                bool previousAutoDetectVisible = _autoDetectActive;
                _clickAutoDetectRect = previousAutoDetectVisible && previousAutoDetectRect.Contains(e.Location)
                    ? previousAutoDetectRect
                    : Rectangle.Empty;
                ResetAutoDetectUpdateQueue();
                _autoDetectRect = Rectangle.Empty;
                _autoDetectActive = false;
                _isSelecting = true;
                ResetSelectionDragMoveQueue();
                _selectionStart = _selectionEnd = e.Location;
                _selectionRect = Rectangle.Empty;
                _hasSelection = false;
                ResetCaptureMagnifierDragPlacement();
                if (previousSelectionVisible || previousAutoDetectVisible)
                    Invalidate(Rectangle.Union(
                        InflateForRepaint(previousSelectionRect),
                        InflateForRepaint(previousAutoDetectRect)));
                break;
            case CaptureMode.Freeform:
                HideToolbarForCaptureTool();
                var oldFreeformDirty = GetFreeformRepaintBounds(_freeformPoints);
                _isSelecting = true;
                _selectionStart = _selectionEnd = e.Location;
                _selectionRect = Rectangle.Empty;
                _hasSelection = false;
                ResetCaptureMagnifierDragPlacement();
                _freeformPoints.Clear();
                _freeformPoints.Add(e.Location);
                if (!oldFreeformDirty.IsEmpty)
                    Invalidate(oldFreeformDirty);
                break;
            case CaptureMode.Text:
                HideToolbarForCaptureTool();
                _isTyping = true;
                _textPos = e.Location;
                _textBuffer = "";
                InvalidateActiveTextLayout();
                ShowTextBox();
                RefreshOverlayUiChrome();
                Invalidate(InflateForRepaint(Rectangle.Round(MeasureTextRect(_textPos, "", _textFontSize, _textFontFamily, _textBold, _textItalic, _textBackground))));
                break;
            case CaptureMode.CutOut:
                HideToolbarForCaptureTool();
                BeginCutOut(e.Location);
                break;
            case CaptureMode.Highlight:
                HideToolbarForCaptureTool();
                _isHighlighting = true;
                _highlightStart = e.Location;
                break;
            case CaptureMode.RectShape:
                HideToolbarForCaptureTool();
                _isRectShapeDragging = true;
                _shapeStart = e.Location;
                break;
            case CaptureMode.CircleShape:
                HideToolbarForCaptureTool();
                _isCircleShapeDragging = true;
                _shapeStart = e.Location;
                break;
            case CaptureMode.StepNumber:
                HideToolbarForCaptureTool();
                AddAnnotation(new StepNumberAnnotation(e.Location, _nextStepNumber, _toolColor));
                _nextStepNumber++;
                Invalidate(InflateForRepaint(new Rectangle(e.Location.X - 16, e.Location.Y - 16, 32, 32)));
                break;
            case CaptureMode.Magnifier:
                HideToolbarForCaptureTool();
                // Place a persistent magnifier at click point
                int srcSz = 40;
                int sx2 = Math.Clamp(e.Location.X - srcSz / 2, 0, _bmpW - srcSz);
                int sy2 = Math.Clamp(e.Location.Y - srcSz / 2, 0, _bmpH - srcSz);
                AddAnnotation(new MagnifierAnnotation(e.Location, new Rectangle(sx2, sy2, srcSz, srcSz)));
                Invalidate(InflateForRepaint(GetMagnifierPreviewRect(e.Location)));
                break;
            case CaptureMode.Draw:
                HideToolbarForCaptureTool();
                _isSelecting = true;
                _currentStroke = new List<Point> { e.Location };
                break;
            case CaptureMode.Line:
                HideToolbarForCaptureTool();
                _isLineDragging = true;
                _lineStart = e.Location;
                break;
            case CaptureMode.Ruler:
                HideToolbarForCaptureTool();
                _isRulerDragging = true;
                _rulerStart = e.Location;
                break;
            case CaptureMode.Arrow:
                HideToolbarForCaptureTool();
                _isArrowDragging = true;
                _arrowStart = e.Location;
                break;
            case CaptureMode.CurvedArrow:
                HideToolbarForCaptureTool();
                _isCurvedArrowDragging = true;
                _currentCurvedArrow = new List<Point> { e.Location };
                break;
            case CaptureMode.Blur:
                HideToolbarForCaptureTool();
                _isBlurring = true;
                _blurStart = e.Location;
                break;
            case CaptureMode.Eraser:
                HideToolbarForCaptureTool();
                int cx = Math.Clamp(e.Location.X, 0, _bmpW - 1);
                int cy = Math.Clamp(e.Location.Y, 0, _bmpH - 1);
                _eraserColor = Color.FromArgb(ScreenshotPixelSampler.ReadArgb(_screenshot, cx, cy));
                _eraserStart = e.Location;
                _isEraserDragging = true;
                break;
        }
    }

}
