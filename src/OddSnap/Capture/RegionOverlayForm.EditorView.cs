using System.Drawing;
using System.Drawing.Drawing2D;
using System.Windows.Forms;
using OddSnap.Helpers;
using OddSnap.Models;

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

    private float _editorZoom = 1f; // 1 shows the whole picture
    private PointF _editorOffset;
    private bool _editorPanning, _editorSpaceDown;
    private Point _editorPanFrom;
    private PointF _editorPanOffset;

    private bool IsEditorZoomed => _editorZoom != 1f;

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
        var fixedPoint = around ?? new Point(_bmpW / 2, EditorToolbarSpace + (_bmpH - EditorToolbarSpace) / 2);
        float zoom = Math.Clamp(_editorZoom * factor, 1f, MaxEditorZoom);
        if (Math.Abs(zoom - 1f) < 0.02f)
            zoom = 1f;
        if (zoom == _editorZoom)
            return;

        // The point under the pointer stays under the pointer.
        float change = zoom / _editorZoom;
        _editorOffset = new PointF(fixedPoint.X - (fixedPoint.X - _editorOffset.X) * change, fixedPoint.Y - (fixedPoint.Y - _editorOffset.Y) * change);
        _editorZoom = zoom;
        EditorViewChanged();
    }

    internal void FitEditor()
    {
        _editorZoom = 1f;
        EditorViewChanged();
    }

    private void EditorViewChanged()
    {
        if (!IsEditorZoomed)
        {
            _editorOffset = PointF.Empty;
        }
        else
        {
            // Always keep part of the picture in the middle of the window.
            var center = new PointF(_bmpW / 2f, EditorToolbarSpace + (_bmpH - EditorToolbarSpace) / 2f);
            _editorOffset = new PointF(
                Math.Clamp(_editorOffset.X, center.X - EditorBounds.Right * _editorZoom, center.X - EditorBounds.Left * _editorZoom),
                Math.Clamp(_editorOffset.Y, center.Y - EditorBounds.Bottom * _editorZoom, center.Y - EditorBounds.Top * _editorZoom));
        }

        RefreshEditorBar();
        RefreshOverlayUiChrome();
        base.Invalidate();
    }

    /// <summary>Repaints everything when a small change on the canvas shows elsewhere: zoomed in, or around a spotlight.</summary>
    private new void Invalidate(Rectangle area)
    {
        if (IsEditorZoomed || _selectPreviewAnnotation is SpotlightAnnotation || _isBlurring && _mode == CaptureMode.Spotlight)
            base.Invalidate();
        else
            base.Invalidate(area);
    }

    /// <summary>Translates a mouse position to the canvas, unless it is on a toolbar or menu. Null: already handled.</summary>
    private MouseEventArgs? MapEditorMouse(MouseEventArgs e, bool pressed = false)
    {
        if (!IsEditorZoomed || IsPointInOverlayUi(e.Location))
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
        if (!IsEditor || !IsEditorZoomed || !(e.Button == MouseButtons.Middle || e.Button == MouseButtons.Left && _editorSpaceDown))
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

    /// <summary>The picture with its annotations, zoomed. Uses the full-size image, so zooming in shows real detail.</summary>
    private void PaintZoomedEditor(Graphics g)
    {
        g.TranslateTransform(_editorOffset.X, _editorOffset.Y);
        g.ScaleTransform(_editorZoom, _editorZoom);
        g.InterpolationMode = EditorZoomPercent >= 200 ? InterpolationMode.NearestNeighbor : InterpolationMode.HighQualityBilinear;
        g.PixelOffsetMode = PixelOffsetMode.Half;
        g.CompositingMode = CompositingMode.SourceOver;
        g.DrawImage(_editorImage!, EditorBounds);
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.InterpolationMode = InterpolationMode.HighQualityBicubic;
        RenderAnnotationsTo(g);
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
        // Dark and light, so the edge shows on any picture.
        g.DrawRectangle(Theme.IsDark ? Pens.Black : Pens.White, image.X - 2, image.Y - 2, image.Width + 3, image.Height + 3);
        g.DrawRectangle(Theme.IsDark ? Pens.Gray : Pens.DimGray, image.X - 1, image.Y - 1, image.Width + 1, image.Height + 1);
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
