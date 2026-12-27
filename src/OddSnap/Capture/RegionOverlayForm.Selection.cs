using System.Drawing;
using System.Windows.Forms;
using OddSnap.Helpers;
using OddSnap.Models;

namespace OddSnap.Capture;

/// <summary>
/// Changing what is already drawn. The Select tool picks anything. The other tools pick up what is right under the
/// mouse, and draw everywhere else. Ctrl picks like the Select tool, and Alt always draws.
/// </summary>
public sealed partial class RegionOverlayForm
{
    /// <summary>True when the drawing was picked, not just made. Only then do color and thickness change it.</summary>
    private bool _pickedByHand;

    private Annotation? SelectedDrawing =>
        !_isTyping && _selectedAnnotationIndex >= 0 && _selectedAnnotationIndex < _drawings.Count && ToolDef.IsAnnotationTool(_mode) ? _drawings[_selectedAnnotationIndex] : null;

    private Annotation? PickedDrawing => _pickedByHand ? SelectedDrawing : null;

    /// <summary>Whether the color that is shown and chosen is the one for text.</summary>
    private bool ChoosesTextColor => _isTyping || (PickedDrawing is { } picked ? picked is TextAnnotation : _mode == CaptureMode.Text);

    private Color ChosenColor => ChoosesTextColor ? _textColor : _toolColor;

    private void SetChosenColor(Color color)
    {
        if (ChoosesTextColor)
            _textColor = color;
        else
            SetToolColor(color);
    }

    private void Deselect()
    {
        var shown = ChosenColor;
        _selectedAnnotationIndex = -1;
        _pickedByHand = false;
        // The color button showed the color of what was selected.
        if (shown != ChosenColor)
            RefreshToolbar();
    }

    private void Pick(int index)
    {
        _selectedAnnotationIndex = index;
        _pickedByHand = true;
        if (SelectedDrawing is not { } drawing)
            return;

        // The color button and the thickness row show, and change, what is selected.
        if (ColorOf(drawing) is { } color)
            SetChosenColor(color);
        if (TakesLineStyle(drawing) || drawing is StepNumberAnnotation)
            _lineWeight = drawing.Weight;
        if (CanBeHandDrawn(drawing))
            _handDrawn = drawing.HandDrawn;
        _fillShapes = drawing switch { RectShapeAnnotation rect => rect.Filled, CircleShapeAnnotation circle => circle.Filled, _ => _fillShapes };
        RefreshToolbar();
    }

    private static Color? ColorOf(Annotation drawing) => drawing switch
    {
        ArrowAnnotation a => a.Color,
        CurvedArrowAnnotation a => a.Color,
        LineAnnotation a => a.Color,
        DrawStroke a => a.Color,
        RectShapeAnnotation a => a.Color,
        CircleShapeAnnotation a => a.Color,
        StepNumberAnnotation a => a.Color,
        TextAnnotation a => a.Color,
        _ => null, // a highlight has its own color, which should not become everyone's
    };

    private static Annotation WithColor(Annotation drawing, Color color) => drawing switch
    {
        ArrowAnnotation a => a with { Color = color },
        CurvedArrowAnnotation a => a with { Color = color },
        LineAnnotation a => a with { Color = color },
        DrawStroke a => a with { Color = color },
        RectShapeAnnotation a => a with { Color = color },
        CircleShapeAnnotation a => a with { Color = color },
        StepNumberAnnotation a => a with { Color = color },
        TextAnnotation a => a with { Color = color },
        HighlightAnnotation a => a with { Color = color },
        _ => drawing,
    };

    /// <summary>Keeps a drawing ready to adjust. Not those that are usually made several in a row, close together.</summary>
    private static bool StaysAtHand(Annotation drawing) =>
        drawing is not (DrawStroke or StepNumberAnnotation or EmojiAnnotation or MagnifierAnnotation or EraserFill);

    /// <summary>How far above a drawing the handle is that turns it.</summary>
    private const int TurnHandleReach = 24;

    /// <summary>Which of the handles turns the drawing. The four before it are the corners.</summary>
    private const int TurnHandle = 4;

    /// <summary>
    /// What can be turned. Lines and arrows turn by dragging an end. What works on the picture below it, like blur,
    /// black out and the magnifier, stays upright, and so does a step number.
    /// </summary>
    private static bool CanTurn(Annotation drawing) =>
        drawing is TextAnnotation or EmojiAnnotation or ImageAnnotation or RectShapeAnnotation or CircleShapeAnnotation or HighlightAnnotation or DrawStroke;

    /// <summary>Where a drawing can be taken hold of: the ends of a line, the corners of everything else, and a handle above it to turn it.</summary>
    private PointF[] GetHandles(Annotation drawing)
    {
        switch (drawing)
        {
            case ArrowAnnotation a: return [a.From, a.To];
            case LineAnnotation a: return [a.From, a.To];
            case RulerAnnotation a: return [a.From, a.To];
            case CurvedArrowAnnotation { Points.Count: > 1 } a: return [a.Points[0], a.Points[^1]];
        }

        var frame = Rectangle.Inflate(GetUnturnedBounds(drawing), 4, 4);
        var middle = DrawingTurn.Middle(GetUnturnedBounds(drawing));
        PointF[] handles = [new(frame.X, frame.Y), new(frame.Right - 1, frame.Y), new(frame.X, frame.Bottom - 1), new(frame.Right - 1, frame.Bottom - 1)];
        if (CanTurn(drawing))
            handles = [.. handles, new(middle.X, frame.Y - TurnHandleReach)];
        return handles.Select(handle => DrawingTurn.Turn(handle, middle, drawing.Rotation)).ToArray();
    }

    private static bool HasEnds(Annotation drawing) => drawing is ArrowAnnotation or LineAnnotation or RulerAnnotation or CurvedArrowAnnotation;

    /// <summary>Where the outline and handles of the selected drawing were last painted.</summary>
    private Rectangle _selectionChrome;

    private Rectangle GetSelectionChrome()
    {
        if (SelectedDrawing is not { } selected)
            return Rectangle.Empty;
        int around = TurnHandleReach + WindowsHandleRenderer.HitSize;
        return Rectangle.Intersect(Rectangle.Inflate(GetPaintBounds(_selectPreviewAnnotation ?? selected), around, around), ClientRectangle);
    }

    private void PaintSelectedDrawing(Graphics g, Rectangle clip)
    {
        // What lies outside of the part that is painted now still shows the old one.
        var now = GetSelectionChrome();
        _selectionChrome = _selectionChrome.IsEmpty || clip.Contains(_selectionChrome) ? now : Cover(_selectionChrome, now);
        if (SelectedDrawing is not { } selected)
            return;

        var drawing = _selectPreviewAnnotation ?? selected;
        var handles = GetHandles(drawing);
        if (!HasEnds(drawing) && GetUnturnedBounds(drawing) is { Width: > 0, Height: > 0 } bounds)
        {
            var state = g.Save();
            TurnAround(g, drawing);
            var frame = Rectangle.Inflate(bounds, 4, 4);
            SelectionFrameRenderer.DrawOutline(g, frame);
            g.Restore(state);
            if (handles.Length > TurnHandle)
            {
                // A stem, so it is clear what the handle above belongs to.
                var top = DrawingTurn.Turn(new PointF(frame.X + frame.Width / 2f, frame.Y), DrawingTurn.Middle(bounds), drawing.Rotation);
                var smoothing = g.SmoothingMode;
                g.SmoothingMode = System.Drawing.Drawing2D.SmoothingMode.AntiAlias;
                using var edge = new Pen(SelectionFrameRenderer.EdgeColor, 3.5f);
                using var stem = new Pen(SelectionFrameRenderer.LineColor, 1.5f);
                g.DrawLine(edge, top, handles[TurnHandle]);
                g.DrawLine(stem, top, handles[TurnHandle]);
                g.SmoothingMode = smoothing;
            }
        }

        foreach (var handle in handles)
            WindowsHandleRenderer.Paint(g, WindowsHandleRenderer.CenteredAt(handle));
    }

    private static Cursor? _turnCursor;

    /// <summary>Windows has no cursor for turning, so this one is drawn: the rotate icon, outlined to show on anything.</summary>
    private static Cursor TurnCursor
    {
        get
        {
            if (_turnCursor is not null)
                return _turnCursor;

            using var picture = new Bitmap(32, 32, System.Drawing.Imaging.PixelFormat.Format32bppArgb);
            using (var g = Graphics.FromImage(picture))
            using (var font = new Font(UiChrome.IconFont(1f).FontFamily, 18f, GraphicsUnit.Pixel))
            using (var format = new StringFormat { Alignment = StringAlignment.Center, LineAlignment = StringAlignment.Center })
            {
                g.TextRenderingHint = System.Drawing.Text.TextRenderingHint.AntiAlias;
                foreach (var (dx, dy) in ((int, int)[])[(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1), (-1, 1), (1, -1)])
                    g.DrawString("\uE7AD", font, Brushes.White, new RectangleF(dx, dy, 32, 32), format);
                g.DrawString("\uE7AD", font, Brushes.Black, new RectangleF(0, 0, 32, 32), format);
            }

            // An icon's hot spot is its middle.
            return _turnCursor = new Cursor(picture.GetHicon());
        }
    }

    /// <summary>The arrows point the way the corner can be pulled, also on something that is turned.</summary>
    private static Cursor CornerCursor(PointF middle, PointF corner)
    {
        double angle = Math.Atan2(corner.Y - middle.Y, corner.X - middle.X) * 180 / Math.PI;
        angle = (angle % 180 + 180) % 180;
        return angle is < 22.5 or >= 157.5 ? Cursors.SizeWE : angle < 67.5 ? Cursors.SizeNWSE : angle < 112.5 ? Cursors.SizeNS : Cursors.SizeNESW;
    }

    private int GetSelectHandle(Point p)
    {
        if (SelectedDrawing is not { } drawing)
            return -1;

        var handles = GetHandles(drawing);
        // The last one first: it is the tip of an arrow, which matters most on a short one.
        for (int i = handles.Length - 1; i >= 0; i--)
        {
            if (WindowsHandleRenderer.HitRect(Point.Round(handles[i])).Contains(p))
                return i;
        }

        return -1;
    }

    private Cursor? GetSelectionCursor(Point p)
    {
        int handle = GetSelectHandle(p);
        if (handle >= 0)
            return HasEnds(SelectedDrawing!) ? Cursors.SizeAll
                : handle == TurnHandle ? TurnCursor
                : CornerCursor(DrawingTurn.Middle(GetUnturnedBounds(SelectedDrawing!)), GetHandles(SelectedDrawing!)[handle]);
        if (SelectedDrawing is { } selected && IsOnDrawing(selected, p))
            return Cursors.SizeAll;
        if (_mode == CaptureMode.Select)
            return HitTestAnnotation(p) >= 0 ? Cursors.Hand : Cursors.Default;
        return ToolDef.IsAnnotationTool(_mode) && MouseButtons == MouseButtons.None && ((ModifierKeys & Keys.Control) != 0 ? HitTestAnnotation(p) : HitTestForTool(p)) >= 0 ? Cursors.Hand : null;
    }

    /// <summary>Starts moving or resizing when the mouse is on something that can be. False: the tool draws as usual.</summary>
    private bool TryBeginChangingDrawing(Point p, int clicks)
    {
        if (_isTyping || !ToolDef.IsAnnotationTool(_mode))
            return false;

        int handle = GetSelectHandle(p);
        if (handle >= 0)
        {
            _isSelectResizing = true;
            _selectResizeHandle = handle;
            _selectHandleBounds = GetUnturnedBounds(SelectedDrawing!);
            BeginChange(p);
            return true;
        }

        bool select = _mode == CaptureMode.Select;
        int hit = select || (ModifierKeys & Keys.Control) != 0
            ? HitTestAnnotation(p)
            : SelectedDrawing is { } last && IsOnDrawing(last, p) && (ModifierKeys & Keys.Alt) == 0 ? _selectedAnnotationIndex
            : HitTestForTool(p);
        if (hit < 0)
        {
            if (SelectedDrawing is not null)
            {
                Deselect();
                Invalidate();
            }

            return select;
        }

        if (clicks == 2 && _drawings[hit] is TextAnnotation text)
        {
            EditText(text);
            return true;
        }

        Pick(hit);
        _isSelectDragging = true;
        var bounds = GetAnnotationBounds(_drawings[hit]);
        _selectDragOffset = new Point(p.X - bounds.X, p.Y - bounds.Y);
        BeginChange(p);
        return true;
    }

    private void EditText(TextAnnotation text)
    {
        BeginEditingTextAnnotation(text);
        RefreshOverlayUiChrome();
        Invalidate();
    }

    private void BeginChange(Point p)
    {
        _selectDragStart = p;
        _selectResizeOriginalAnnotation = _selectPreviewAnnotation = _drawings[_selectedAnnotationIndex];
        _renderSkipIndex = _selectedAnnotationIndex;
        ClearCrosshairGuides();
        DrawingsChanged();
    }

    private bool ContinueChangingDrawing(Point p)
    {
        if (!(_isSelectResizing || _isSelectDragging) || _selectResizeOriginalAnnotation is not { } original)
            return false;

        ClearCrosshairGuides();
        var current = _selectPreviewAnnotation ?? original;
        var before = GetAnnotationBounds(current);
        Annotation next;
        if (_isSelectResizing)
        {
            SetSnapGuides(false, false);
            next = HasEnds(original) ? MoveEnd(original, _selectResizeHandle, p)
                : _selectResizeHandle == TurnHandle ? Turned(original, p)
                : ResizeFromCorner(original, p);
        }
        else
        {
            // A click is not a move.
            if (ReferenceEquals(current, original) && Math.Abs(p.X - _selectDragStart.X) < 3 && Math.Abs(p.Y - _selectDragStart.Y) < 3)
                return true;
            var wanted = new Point(p.X - _selectDragOffset.X, p.Y - _selectDragOffset.Y);
            var to = SnapPointToGlobalCenter(new Rectangle(wanted, before.Size), wanted);
            next = to == before.Location ? current : MoveAnnotation(current, to.X - before.X, to.Y - before.Y);
        }

        if (!ReferenceEquals(next, current))
        {
            _selectPreviewAnnotation = next;
            // With room for the handle above it.
            InvalidateLiveTransform(Rectangle.Inflate(before, TurnHandleReach, TurnHandleReach), Rectangle.Inflate(GetAnnotationBounds(next), TurnHandleReach, TurnHandleReach));
        }

        // The end of a line is put on an exact pixel, a whole drawing is not.
        if (_isSelectResizing && HasEnds(original) && ShouldShowCaptureMagnifierAt(p))
            UpdateCaptureMagnifier(Point.Round(GetHandles(next)[_selectResizeHandle]));
        else
            CloseCaptureMagnifier();
        return true;
    }

    private bool EndChangingDrawing()
    {
        if (!_isSelectResizing && !_isSelectDragging)
            return false;

        var (original, changed) = (_selectResizeOriginalAnnotation, _selectPreviewAnnotation);
        _isSelectResizing = _isSelectDragging = false;
        _selectResizeHandle = -1;
        _selectResizeOriginalAnnotation = _selectPreviewAnnotation = null;
        _renderSkipIndex = -1;
        if (changed is not null && changed != original && SelectedDrawing is not null)
        {
            RememberState();
            _drawings[_selectedAnnotationIndex] = changed;
        }

        DrawingsChanged();
        return true;
    }

    private static Annotation MoveEnd(Annotation drawing, int end, Point p)
    {
        switch (drawing)
        {
            case ArrowAnnotation a:
                return end == 0 ? a with { From = Straighten(a.To, p) } : a with { To = Straighten(a.From, p) };
            case LineAnnotation a:
                return end == 0 ? a with { From = Straighten(a.To, p) } : a with { To = Straighten(a.From, p) };
            case RulerAnnotation a:
                return end == 0 ? a with { From = Straighten(a.To, p) } : a with { To = Straighten(a.From, p) };
            case CurvedArrowAnnotation a:
                return a with { Points = StretchCurve(a.Points, end, p) };
            default:
                return drawing;
        }
    }

    /// <summary>The whole curve turns and stretches with the end that is dragged.</summary>
    internal static List<Point> StretchCurve(List<Point> points, int end, Point p)
    {
        PointF still = end == 0 ? points[^1] : points[0], old = end == 0 ? points[0] : points[^1];
        float ox = old.X - still.X, oy = old.Y - still.Y, nx = p.X - still.X, ny = p.Y - still.Y, length = ox * ox + oy * oy;
        if (length < 1 || nx * nx + ny * ny < 25)
            return points;

        float stretch = (nx * ox + ny * oy) / length, turn = (ny * ox - nx * oy) / length;
        return points.Select(point =>
        {
            float x = point.X - still.X, y = point.Y - still.Y;
            return Point.Round(new PointF(still.X + x * stretch - y * turn, still.Y + x * turn + y * stretch));
        }).ToList();
    }

    /// <summary>With Shift, lines only go in steps of 45 degrees.</summary>
    private static Point Straighten(Point from, Point to)
    {
        if ((ModifierKeys & Keys.Shift) == 0)
            return to;

        double dx = to.X - from.X, dy = to.Y - from.Y, length = Math.Sqrt(dx * dx + dy * dy);
        double angle = Math.Round(Math.Atan2(dy, dx) / (Math.PI / 4)) * (Math.PI / 4);
        return new Point(from.X + (int)Math.Round(Math.Cos(angle) * length), from.Y + (int)Math.Round(Math.Sin(angle) * length));
    }

    private Annotation ResizeFromCorner(Annotation original, Point p)
    {
        var old = _selectHandleBounds;
        if (old.Width < 1 || old.Height < 1)
            return original;

        bool keepShape = (ModifierKeys & Keys.Shift) != 0 || original is ImageAnnotation or EmojiAnnotation or TextAnnotation or StepNumberAnnotation or MagnifierAnnotation;
        // The opposite corner stays where it is.
        return ScaleAnnotation(original, old, DrawingTurn.Resize(old, original.Rotation, _selectResizeHandle is 0 or 2, _selectResizeHandle is 0 or 1, _selectDragStart, p, keepShape));
    }

    /// <summary>Turned so that its handle points at the mouse. Shift goes in steps of 15 degrees.</summary>
    private Annotation Turned(Annotation original, Point p)
    {
        var middle = DrawingTurn.Middle(_selectHandleBounds);
        float angle = DrawingTurn.Angle(middle, p, (ModifierKeys & Keys.Shift) != 0);
        // A pen stroke is only points: they are what turns, and its handle starts upright again next time.
        return original is DrawStroke stroke
            ? stroke with { Points = stroke.Points.Select(point => Point.Round(DrawingTurn.Turn(point, middle, angle))).ToList() }
            : original with { Rotation = angle };
    }

    private static Annotation ScaleAnnotation(Annotation drawing, Rectangle old, Rectangle next)
    {
        double sx = (double)next.Width / old.Width, sy = (double)next.Height / old.Height;
        float grow = (float)sx;
        Point At(Point p) => new(next.X + (int)Math.Round((p.X - old.X) * sx), next.Y + (int)Math.Round((p.Y - old.Y) * sy));
        return drawing switch
        {
            BlurRect a => a with { Rect = next },
            BlackoutRect a => a with { Rect = next },
            SpotlightAnnotation a => a with { Rect = next },
            ImageAnnotation a => a with { Rect = next },
            HighlightAnnotation a => a with { Rect = next },
            RectShapeAnnotation a => a with { Rect = next },
            CircleShapeAnnotation a => a with { Rect = next },
            EraserFill a => a with { Rect = next },
            DrawStroke a => a with { Points = a.Points.Select(At).ToList() },
            EmojiAnnotation a => a with { Pos = At(a.Pos), Size = Math.Max(8f, a.Size * grow) },
            TextAnnotation a => a with { Pos = At(a.Pos), FontSize = Math.Clamp(a.FontSize * grow, 6f, 400f) },
            StepNumberAnnotation a => a with { Pos = At(a.Pos), Scale = Math.Clamp(a.Scale * grow, 0.4f, 12f) },
            MagnifierAnnotation a => a with { Pos = At(a.Pos), Scale = Math.Clamp(a.Scale * grow, 0.35f, 8f) },
            _ => drawing,
        };
    }

    private static Annotation MoveAnnotation(Annotation drawing, int dx, int dy)
    {
        Point At(Point p) => new(p.X + dx, p.Y + dy);
        Rectangle Area(Rectangle r) => new(r.X + dx, r.Y + dy, r.Width, r.Height);
        return drawing switch
        {
            ArrowAnnotation a => a with { From = At(a.From), To = At(a.To) },
            CurvedArrowAnnotation a => a with { Points = a.Points.Select(At).ToList() },
            LineAnnotation a => a with { From = At(a.From), To = At(a.To) },
            RulerAnnotation a => a with { From = At(a.From), To = At(a.To) },
            DrawStroke a => a with { Points = a.Points.Select(At).ToList() },
            BlurRect a => a with { Rect = Area(a.Rect) },
            BlackoutRect a => a with { Rect = Area(a.Rect) },
            SpotlightAnnotation a => a with { Rect = Area(a.Rect) },
            ImageAnnotation a => a with { Rect = Area(a.Rect) },
            HighlightAnnotation a => a with { Rect = Area(a.Rect) },
            RectShapeAnnotation a => a with { Rect = Area(a.Rect) },
            CircleShapeAnnotation a => a with { Rect = Area(a.Rect) },
            EraserFill a => a with { Rect = Area(a.Rect) },
            StepNumberAnnotation a => a with { Pos = At(a.Pos) },
            EmojiAnnotation a => a with { Pos = At(a.Pos) },
            MagnifierAnnotation a => a with { Pos = At(a.Pos) },
            TextAnnotation a => a with { Pos = At(a.Pos) },
            _ => drawing,
        };
    }

    private void ReplaceSelectedDrawing(Annotation changed, string? change = null)
    {
        if (SelectedDrawing is null || changed == SelectedDrawing)
            return;

        RememberState(change);
        _drawings[_selectedAnnotationIndex] = changed;
        DrawingsChanged();
    }

    private void DeleteSelectedDrawing()
    {
        if (SelectedDrawing is not { } drawing)
            return;

        CancelActivePointerInteraction();
        RememberState();
        _drawings.RemoveAt(_selectedAnnotationIndex);
        Deselect();
        if (drawing is StepNumberAnnotation step && !_drawings.OfType<StepNumberAnnotation>().Any(other => other.Number == step.Number))
        {
            // Close the gap, so 1 2 3 4 without its 2 becomes 1 2 3.
            for (int i = 0; i < _drawings.Count; i++)
            {
                if (_drawings[i] is StepNumberAnnotation later && later.Number > step.Number)
                    _drawings[i] = later with { Number = later.Number - 1 };
            }

            _nextStepNumber = Math.Max(1, _nextStepNumber - 1);
        }

        DrawingsChanged();
    }

    private void DuplicateSelectedDrawing()
    {
        if (SelectedDrawing is not { } drawing)
            return;

        RememberState();
        _drawings.Add(MoveAnnotation(drawing, 16, 16) with { Seed = Random.Shared.Next() });
        Pick(_drawings.Count - 1);
        DrawingsChanged();
    }

    private void MoveSelectedDrawingTo(int index)
    {
        if (SelectedDrawing is not { } drawing || index == _selectedAnnotationIndex)
            return;

        RememberState();
        _drawings.RemoveAt(_selectedAnnotationIndex);
        _drawings.Insert(index, drawing);
        _selectedAnnotationIndex = index;
        DrawingsChanged();
    }

    private void SetStepNumber(int number)
    {
        if (SelectedDrawing is not StepNumberAnnotation step)
            return;

        ReplaceSelectedDrawing(step with { Number = number });
        _nextStepNumber = _drawings.OfType<StepNumberAnnotation>().Max(other => other.Number) + 1;
    }

    /// <summary>Arrow keys move the selected drawing, Ctrl+D copies it, Delete removes it.</summary>
    private bool HandleSelectedDrawingKey(KeyEventArgs e)
    {
        if (SelectedDrawing is not { } selected)
            return false;

        int step = e.Shift ? 10 : 1;
        switch (e.KeyCode)
        {
            case Keys.Left when !e.Control: ReplaceSelectedDrawing(MoveAnnotation(selected, -step, 0), "nudge"); break;
            case Keys.Right when !e.Control: ReplaceSelectedDrawing(MoveAnnotation(selected, step, 0), "nudge"); break;
            case Keys.Up when !e.Control: ReplaceSelectedDrawing(MoveAnnotation(selected, 0, -step), "nudge"); break;
            case Keys.Down when !e.Control: ReplaceSelectedDrawing(MoveAnnotation(selected, 0, step), "nudge"); break;
            case Keys.D when e.Control: DuplicateSelectedDrawing(); break;
            case Keys.Delete or Keys.Back: DeleteSelectedDrawing(); break;
            default: return false;
        }

        e.Handled = e.SuppressKeyPress = true;
        return true;
    }

    protected override bool IsInputKey(Keys keyData) =>
        (keyData & Keys.KeyCode) is Keys.Left or Keys.Right or Keys.Up or Keys.Down or Keys.Enter || base.IsInputKey(keyData);

    /// <summary>Right click on a drawing in the editor. While capturing, right click keeps cancelling.</summary>
    private bool TryShowDrawingMenu(Point canvas, Point client)
    {
        if (!IsEditor || _isTyping || _colorPickerOpen || _emojiPickerOpen || _fontPickerOpen || _isPlacingEmoji)
            return false;

        int hit = HitTestAnnotation(canvas);
        if (hit < 0)
        {
            ShowPictureMenu(client);
            return true;
        }

        if (!ToolDef.IsAnnotationTool(_mode))
            SetMode(CaptureMode.Select);
        Pick(hit);
        Invalidate();

        var items = new List<(string Label, string? Shortcut, Action Action)>();
        if (SelectedDrawing is TextAnnotation text)
            items.Add(("Edit text", null, () => EditText(text)));
        if (SelectedDrawing is StepNumberAnnotation number)
        {
            items.Add(("Higher number", null, () => SetStepNumber(number.Number + 1)));
            if (number.Number > 1)
                items.Add(("Lower number", null, () => SetStepNumber(number.Number - 1)));
        }

        if (SelectedDrawing is ImageAnnotation)
            items.Add(("See-through", null, ToggleSeeThrough));
        if (_drawings.Count > 1)
        {
            items.Add(("Bring to front", null, () => MoveSelectedDrawingTo(_drawings.Count - 1)));
            items.Add(("Send to back", null, () => MoveSelectedDrawingTo(0)));
        }

        items.Add(("Duplicate", "Ctrl+D", DuplicateSelectedDrawing));
        items.Add(("Delete", "Del", DeleteSelectedDrawing));
        ShowEditorMenu(this, client, ToolStripDropDownDirection.BelowRight, [.. items]);
        return true;
    }
}
