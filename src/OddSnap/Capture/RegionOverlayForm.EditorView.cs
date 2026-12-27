using System.Drawing;
using System.Drawing.Drawing2D;
using System.Runtime.InteropServices;
using System.Windows.Forms;
using OddSnap.Helpers;
using OddSnap.Models;
using OddSnap.Presentation;

namespace OddSnap.Capture;

/// <summary>
/// Zooming and moving around in the editor. Everything drawn on the picture keeps its place on the canvas;
/// only the view of the canvas changes. Toolbars and menus are not part of the canvas and stay where they are.
/// </summary>
public sealed partial class RegionOverlayForm
{
    private const float MaxEditorZoom = 16f, EditorZoomStep = 1.25f;
    private static TextureBrush? _editorBackdrop;
    private static bool _editorBackdropIsDark;

    private float _editorZoom = 1f, _editorFitZoom = 1f; // the second one shows the whole picture
    private PointF _editorOffset;
    private bool _editorPanning, _editorSpaceDown;
    private Point _editorPanFrom;
    private PointF _editorPanOffset;

    private Bitmap? _editorFitted; // the whole picture as large as it is shown, so painting it stays quick and sharp
    private Bitmap? _editorFittedFrom;

    /// <summary>Everything the zoomed picture and its finished drawings look like depends on, besides the drawings themselves.</summary>
    private sealed record ZoomedView(float Zoom, bool ShowsAll, PointF Offset, Size Window, Rectangle Shown, Bitmap Screenshot, Bitmap? Picture,
        int SkippedDrawing, bool Shadow, bool Dark, ContrastPalette? Contrast, double UiScale, double Scale);

    private readonly GdiBlitSource _zoomedPicture = new(); // what does not change while something is being drawn
    private ZoomedView? _zoomedPictureOf, _paintedView;
    private Annotation[] _zoomedPictureDrawings = [];

    /// <summary>True when the canvas is not shown as it is: zoomed in, or in a window with another size than it was made for.</summary>
    private bool IsEditorZoomed => _editorZoom != 1f || !_editorOffset.IsEmpty;

    private Point ToCanvas(Point client) => !IsEditorZoomed
        ? client
        : new Point((int)Math.Round((client.X - _editorOffset.X) / _editorZoom), (int)Math.Round((client.Y - _editorOffset.Y) / _editorZoom));

    /// <summary>Where something on the canvas shows up in the window, for menus that open next to it.</summary>
    private RectangleF ToView(RectangleF canvas) => !IsEditorZoomed
        ? canvas
        : new RectangleF(canvas.X * _editorZoom + _editorOffset.X, canvas.Y * _editorZoom + _editorOffset.Y, canvas.Width * _editorZoom, canvas.Height * _editorZoom);

    /// <summary>Zoom compared to the picture's real pixels, which is what people read as "100%".</summary>
    internal int EditorZoomPercent => (int)Math.Round(100d * _editorZoom * EditorBounds.Width / _editorImage!.Width);

    internal void ZoomEditor(float factor, Point? around = null)
    {
        var fixedPoint = around ?? Point.Round(EditorViewCenter);
        float zoom = Math.Clamp(_editorZoom * factor, _editorFitZoom, MaxEditorZoom);
        if (Math.Abs(zoom / _editorFitZoom - 1f) < 0.02f)
            zoom = _editorFitZoom;
        if (zoom == _editorZoom)
            return;

        // The point under the pointer stays under the pointer.
        float change = zoom / _editorZoom;
        _editorOffset = new PointF(fixedPoint.X - (fixedPoint.X - _editorOffset.X) * change, fixedPoint.Y - (fixedPoint.Y - _editorOffset.Y) * change);
        _editorZoom = zoom;
        EditorViewChanged();
    }

    /// <summary>The part of the window that shows the picture, between the tools and the bar at the bottom.</summary>
    private RectangleF EditorRoom => RectangleF.FromLTRB(EditorPadding, EditorToolbarSpace,
        _virtualBounds.Width - EditorPadding, _virtualBounds.Height - EditorPadding);

    private PointF EditorViewCenter => new(EditorRoom.X + EditorRoom.Width / 2, EditorRoom.Y + EditorRoom.Height / 2);

    internal void FitEditor()
    {
        _editorFitZoom = GetFitZoom(EditorBounds, _editorImage!.Size, EditorRoom.Size);
        _editorZoom = _editorFitZoom;
        EditorViewChanged();
    }

    /// <summary>Shows the whole picture, but never larger than it is.</summary>
    internal static float GetFitZoom(Rectangle shown, Size image, SizeF room)
    {
        float zoom = Math.Min(Math.Min(room.Width / shown.Width, room.Height / shown.Height), (float)image.Width / shown.Width);
        // The size on the canvas is in whole pixels, so it can be just off.
        return Math.Abs(zoom - 1f) * Math.Max(shown.Width, shown.Height) < 1.5f ? 1f : Math.Clamp(zoom, 0.02f, MaxEditorZoom);
    }

    private void EditorViewChanged()
    {
        var center = EditorViewCenter;
        if (_editorZoom <= _editorFitZoom)
        {
            var offset = new PointF(
                (float)Math.Round(center.X - (EditorBounds.X + EditorBounds.Width / 2f) * _editorZoom),
                (float)Math.Round(center.Y - (EditorBounds.Y + EditorBounds.Height / 2f) * _editorZoom));
            _editorOffset = _editorZoom == 1f && Math.Abs(offset.X) <= 1 && Math.Abs(offset.Y) <= 1 ? PointF.Empty : offset;
        }
        else
        {
            // Always keep part of the picture in the middle of the window.
            _editorOffset = new PointF(
                Math.Clamp(_editorOffset.X, center.X - EditorBounds.Right * _editorZoom, center.X - EditorBounds.Left * _editorZoom),
                Math.Clamp(_editorOffset.Y, center.Y - EditorBounds.Bottom * _editorZoom, center.Y - EditorBounds.Top * _editorZoom));
        }

        RefreshEditorBar();
        RefreshOverlayUiChrome();
        base.Invalidate();
    }

    /// <summary>The window has another size: the picture follows, unless it was zoomed in on.</summary>
    private void FitEditorToWindow()
    {
        bool showedAll = _editorZoom <= _editorFitZoom;
        _editorFitZoom = GetFitZoom(EditorBounds, _editorImage!.Size, EditorRoom.Size);
        if (showedAll || _editorZoom < _editorFitZoom)
            _editorZoom = _editorFitZoom;
        EditorViewChanged();
    }

    /// <summary>
    /// Repaints a part of the canvas, wherever that is in the window. Everything when a small change shows elsewhere:
    /// around a spotlight, and zoomed in for what keeps its own size there, is measured for another one, or is a picture:
    /// scaling only a part of that gives slightly other colors.
    /// </summary>
    private new void Invalidate(Rectangle area)
    {
        if (_selectPreviewAnnotation is SpotlightAnnotation || _isBlurring && _mode == CaptureMode.Spotlight
            || IsEditorZoomed && (area.IsEmpty || area.Contains(ClientRectangle) || _isTyping || IsSelectionCaptureMode()
                || _mode == CaptureMode.Emoji || _selectPreviewAnnotation is TextAnnotation or EmojiAnnotation or ImageAnnotation))
        {
            base.Invalidate();
            return;
        }

        if (IsEditorZoomed)
        {
            // Soft edges reach a little further.
            var view = RectangleF.Inflate(ToView(area), 2, 2);
            area = Rectangle.FromLTRB((int)Math.Floor(view.Left), (int)Math.Floor(view.Top), (int)Math.Ceiling(view.Right), (int)Math.Ceiling(view.Bottom));
        }

        base.Invalidate(area);
    }

    /// <summary>Translates a mouse position to the canvas, unless it is on a toolbar or menu. Null: already handled.</summary>
    private MouseEventArgs? MapEditorMouse(MouseEventArgs e, bool pressed = false)
    {
        // A drag that began on the picture stays on it, also where it passes below a toolbar.
        bool dragging = !pressed && (_isSelecting || _isBlurring || _isArrowDragging || _isLineDragging || _isRulerDragging || _isCurvedArrowDragging ||
            _isHighlighting || _isRectShapeDragging || _isCircleShapeDragging || _isSelectDragging || _isSelectResizing || _isEraserDragging || _isPlacingMagnifier);
        if (!IsEditorZoomed || !dragging && IsPointInOverlayUi(e.Location))
            return e;

        if (pressed && (_colorPickerOpen || _fontPickerOpen || _emojiPickerOpen || _textStylePopupOpen))
        {
            // A click next to a menu only closes it.
            _colorPickerOpen = _fontPickerOpen = _emojiPickerOpen = _textStylePopupOpen = false;
            HideEmojiSearchBox();
            HideFontSearchBox();
            RefreshToolbar();
            base.Invalidate();
            return null;
        }

        var canvas = ToCanvas(e.Location);
        if (IsPointInToolbarChrome(canvas))
            canvas.Y = EditorToolbarSpace - 1; // above the picture, but not on the toolbar
        return new MouseEventArgs(e.Button, e.Clicks, canvas.X, canvas.Y, e.Delta);
    }

    private bool TryStartEditorPan(MouseEventArgs e)
    {
        if (!IsEditor || _editorZoom <= _editorFitZoom || !(e.Button == MouseButtons.Middle || e.Button == MouseButtons.Left && _editorSpaceDown))
            return false;

        _editorPanning = true;
        _editorPanFrom = e.Location;
        _editorPanOffset = _editorOffset;
        Cursor = Cursors.SizeAll;
        return true;
    }

    private bool TryContinueEditorPan(MouseEventArgs e)
    {
        if (!_editorPanning)
            return false;

        _editorOffset = new PointF(_editorPanOffset.X + e.X - _editorPanFrom.X, _editorPanOffset.Y + e.Y - _editorPanFrom.Y);
        EditorViewChanged();
        return true;
    }

    private bool TryEndEditorPan()
    {
        if (!_editorPanning)
            return false;

        _editorPanning = false;
        Cursor = Cursors.Cross;
        return true;
    }

    private bool HandleEditorViewKey(KeyEventArgs e)
    {
        if (!IsEditor || _isTyping)
            return false;

        if (e is { KeyCode: Keys.Space, Control: false } && !_emojiPickerOpen && !_fontPickerOpen)
            _editorSpaceDown = true;
        else if (e.Control && e.KeyCode is Keys.Oemplus or Keys.Add)
            ZoomEditor(EditorZoomStep);
        else if (e.Control && e.KeyCode is Keys.OemMinus or Keys.Subtract)
            ZoomEditor(1 / EditorZoomStep);
        else if (e.Control && e.KeyCode is Keys.D0 or Keys.NumPad0)
            FitEditor();
        else
            return false;

        e.Handled = e.SuppressKeyPress = true;
        return true;
    }

    protected override void OnKeyUp(KeyEventArgs e)
    {
        if (e.KeyCode == Keys.Space)
            _editorSpaceDown = false;
        base.OnKeyUp(e);
    }

    /// <summary>
    /// The zoomed picture and what is around it. Scaling it takes long, so it is kept: the mouse moves far more often
    /// than the picture changes. Leaves <paramref name="g"/> ready for drawing on the canvas.
    /// </summary>
    private void PaintZoomedEditor(Graphics g, Rectangle clip)
    {
        var view = new ZoomedView(_editorZoom, _editorZoom <= _editorFitZoom, _editorOffset, ClientSize, EditorBounds, _screenshot, _editorImage,
            _renderSkipIndex, AnnotationStrokeShadow, Theme.IsDark, Theme.Contrast, UiChrome.UiScale, UiChrome.Scale);
        // While zooming and moving around every paint is another view, and keeping those would only cost time.
        bool moving = _paintedView is not { } last || (last.Zoom, last.Offset, last.Window) != (view.Zoom, view.Offset, view.Window);
        _paintedView = view;
        if (moving || view.Window.Width <= 0 || view.Window.Height <= 0)
        {
            var state = g.Save();
            RenderZoomedEditor(g);
            g.Restore(state);
        }
        else
        {
            if (view != _zoomedPictureOf || !_zoomedPictureDrawings.AsSpan().SequenceEqual(CollectionsMarshal.AsSpan(_drawings), ReferenceEqualityComparer.Instance))
            {
                _zoomedPictureOf = null;
                using (var kept = _zoomedPicture.Draw(view.Window))
                {
                    kept.TextRenderingHint = g.TextRenderingHint;
                    kept.CompositingMode = g.CompositingMode;
                    RenderZoomedEditor(kept);
                }

                _zoomedPictureOf = view;
                _zoomedPictureDrawings = _drawings.ToArray();
            }

            _zoomedPicture.Blit(g, clip);
        }

        ShowCanvas(g);
        g.CompositingMode = CompositingMode.SourceOver;
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.InterpolationMode = InterpolationMode.HighQualityBicubic;
    }

    private void ForgetZoomedPicture()
    {
        if (_paintedView is null)
            return;

        _zoomedPicture.Dispose();
        _zoomedPictureOf = _paintedView = null;
        _zoomedPictureDrawings = [];
    }

    private void ShowCanvas(Graphics g)
    {
        g.TranslateTransform(_editorOffset.X, _editorOffset.Y);
        g.ScaleTransform(_editorZoom, _editorZoom);
        g.PixelOffsetMode = PixelOffsetMode.Half;
    }

    /// <summary>The picture with its annotations, zoomed. Uses the full-size image, so zooming in shows real detail.</summary>
    private void RenderZoomedEditor(Graphics g)
    {
        bool showsAll = _editorZoom <= _editorFitZoom;
        if (showsAll)
        {
            var view = Rectangle.Round(ToView(EditorBounds));
            g.DrawImageUnscaled(GetFittedPicture(view.Size), view.Location);
        }
        else
        {
            // Under the soft edges and what is see-through, where the last paint would shine through otherwise.
            using var background = new SolidBrush(EditorCanvasBackground);
            g.FillRectangle(background, Rectangle.Round(ToView(EditorBounds)));
        }

        ShowCanvas(g);
        g.InterpolationMode = EditorZoomPercent >= 200 ? InterpolationMode.NearestNeighbor : InterpolationMode.HighQualityBilinear;
        g.CompositingMode = CompositingMode.SourceOver;
        if (!showsAll)
            g.DrawImage(_editorImage!, EditorBounds);
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.InterpolationMode = InterpolationMode.HighQualityBicubic;
        RenderAnnotationsTo(g);
        g.CompositingMode = CompositingMode.SourceOver;
        PaintAroundEditorImage(g);
    }

    private Bitmap GetFittedPicture(Size size)
    {
        size = new Size(Math.Max(1, size.Width), Math.Max(1, size.Height));
        if (_editorFitted?.Size == size && ReferenceEquals(_editorFittedFrom, _editorImage))
            return _editorFitted;

        _editorFitted?.Dispose();
        _editorFittedFrom = _editorImage;
        return _editorFitted = Scale(_editorImage!, size);
    }

    /// <summary>Everything around the picture: a checkerboard, so it is clear what will be saved and what will not.</summary>
    private void PaintAroundEditorImage(Graphics g)
    {
        var state = g.Save();
        var image = Rectangle.Round(ToView(EditorBounds));
        g.ResetTransform();
        g.SmoothingMode = SmoothingMode.None;
        g.PixelOffsetMode = PixelOffsetMode.None;
        g.ExcludeClip(image);
        g.FillRectangle(GetEditorBackdrop(), ClientRectangle);
        if (Theme.Contrast is not null)
            g.DrawRectangle(Theme.IsDark ? Pens.White : Pens.Black, image.X - 1, image.Y - 1, image.Width + 1, image.Height + 1);
        g.Restore(state);
    }

    private static TextureBrush GetEditorBackdrop()
    {
        if (_editorBackdrop is not null && _editorBackdropIsDark == Theme.IsDark)
            return _editorBackdrop;

        int square = UiChrome.ScaleInt(8);
        using var tile = new Bitmap(square * 2, square * 2);
        using (var g = Graphics.FromImage(tile))
        using (var other = new SolidBrush(Theme.IsDark ? Color.FromArgb(38, 38, 38) : Color.FromArgb(222, 222, 222)))
        {
            g.Clear(Theme.IsDark ? Color.FromArgb(24, 24, 24) : Color.FromArgb(240, 240, 240));
            g.FillRectangle(other, 0, 0, square, square);
            g.FillRectangle(other, square, square, square, square);
        }

        _editorBackdrop?.Dispose();
        _editorBackdrop = new TextureBrush(tile);
        _editorBackdropIsDark = Theme.IsDark;
        return _editorBackdrop;
    }
}
