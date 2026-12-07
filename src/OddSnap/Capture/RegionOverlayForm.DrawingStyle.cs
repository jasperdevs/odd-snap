using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Windows.Forms;
using OddSnap.Helpers;
using OddSnap.Models;

namespace OddSnap.Capture;

/// <summary>Line thickness and filled shapes, spotlights, added pictures, and keys for the selected drawing.</summary>
public sealed partial class RegionOverlayForm
{
    private static readonly float[] LineWeights = [0.5f, 1f, 2f];
    private static readonly Color SpotlightShade = Color.FromArgb(150, 0, 0, 0);
    private float _lineWeight = 1f;
    private bool _fillShapes;

    private static int LineRowHeight => UiChrome.ScaleInt(32);

    /// <summary>Text has its own thickness and background settings.</summary>
    private bool ShowsLineRow => !(_colorPickerForText && _isTyping);

    /// <summary>The thickness buttons, then the one that fills shapes.</summary>
    private Rectangle GetLineRowButton(int index)
    {
        int gap = UiChrome.ScaleInt(4), count = LineWeights.Length + 1;
        int width = (ColorSpectrumWidth - gap * (count - 1)) / count;
        return new Rectangle(ColorValueRowRect.X + index * (width + gap), ColorValueRowRect.Bottom + ColorPopupGap + ColorRowHeight + ColorPopupGap, width, LineRowHeight);
    }

    private int GetLineRowButtonAt(Point p) => Enumerable.Range(0, LineWeights.Length + 1).FirstOrDefault(i => GetLineRowButton(i).Contains(p), -1);

    private void PaintLineRow(Graphics g)
    {
        for (int i = 0; i <= LineWeights.Length; i++)
        {
            var button = GetLineRowButton(i);
            bool fill = i == LineWeights.Length, active = fill ? _fillShapes : LineWeights[i] == _lineWeight;
            WindowsDockRenderer.PaintButton(g, button, active, hovered: false, pressed: false);
            if (fill)
            {
                float size = UiChrome.ScaleInt(16);
                var shape = new RectangleF(button.X + (button.Width - size) / 2, button.Y + (button.Height - size) / 2, size, size);
                using var path = RRect(shape, 3);
                g.FillPath(SketchRenderer.GetToolColorBrush(_fillShapes ? UiChrome.SurfaceTextPrimary : Color.FromArgb(70, UiChrome.SurfaceTextPrimary)), path);
                g.DrawPath(SketchRenderer.GetRoundJoinPen(UiChrome.SurfaceTextPrimary, 1.5f), path);
            }
            else
            {
                int inset = UiChrome.ScaleInt(14), y = button.Y + button.Height / 2;
                g.DrawLine(SketchRenderer.GetRoundCapPen(UiChrome.SurfaceTextPrimary, UiChrome.ScaleFloat(3.5f) * LineWeights[i]), button.Left + inset, y, button.Right - inset, y);
            }
        }
    }

    private bool HandleLineRowClick(Point p)
    {
        int index = GetLineRowButtonAt(p);
        if (index < 0)
            return false;

        if (index == LineWeights.Length)
            _fillShapes = !_fillShapes;
        else
            _lineWeight = LineWeights[index];

        // Also changes the drawing that is selected, like picking a color elsewhere does.
        if (GetSelectedDrawing() is { } selected)
            ReplaceSelectedDrawing(selected switch
            {
                RectShapeAnnotation rect => rect with { Weight = _lineWeight, Filled = _fillShapes },
                CircleShapeAnnotation circle => circle with { Weight = _lineWeight, Filled = _fillShapes },
                _ => selected with { Weight = _lineWeight },
            });
        Invalidate(InflateForRepaint(GetColorPickerBounds(), 12));
        RefreshToolbar();
        return true;
    }

    private Annotation? GetSelectedDrawing() =>
        _mode == CaptureMode.Select && _selectedAnnotationIndex >= 0 && _selectedAnnotationIndex < _undoStack.Count ? _undoStack[_selectedAnnotationIndex] : null;

    private void ReplaceSelectedDrawing(Annotation changed)
    {
        _undoStack[_selectedAnnotationIndex] = changed;
        _redoStack.Clear();
        MarkCommittedAnnotationsDirty();
        Invalidate();
    }

    /// <summary>Arrow keys move the selected drawing, Ctrl+D copies it.</summary>
    private bool HandleSelectedDrawingKey(KeyEventArgs e)
    {
        if (GetSelectedDrawing() is not { } selected)
            return false;

        int step = e.Shift ? 10 : 1;
        switch (e.KeyCode)
        {
            case Keys.Left when !e.Control: ReplaceSelectedDrawing(MoveAnnotation(selected, -step, 0)); break;
            case Keys.Right when !e.Control: ReplaceSelectedDrawing(MoveAnnotation(selected, step, 0)); break;
            case Keys.Up when !e.Control: ReplaceSelectedDrawing(MoveAnnotation(selected, 0, -step)); break;
            case Keys.Down when !e.Control: ReplaceSelectedDrawing(MoveAnnotation(selected, 0, step)); break;
            case Keys.D when e.Control:
                float weight = _lineWeight;
                _lineWeight = 1f; // the copy already has its own
                AddAnnotation(MoveAnnotation(selected, 16, 16));
                _lineWeight = weight;
                _selectedAnnotationIndex = _undoStack.Count - 1;
                Invalidate();
                break;
            default:
                return false;
        }

        e.Handled = e.SuppressKeyPress = true;
        return true;
    }

    protected override bool IsInputKey(Keys keyData) =>
        (keyData & Keys.KeyCode) is Keys.Left or Keys.Right or Keys.Up or Keys.Down || base.IsInputKey(keyData);

    /// <summary>Darkens everything except the given areas.</summary>
    private void PaintSpotlights(Graphics g, IEnumerable<SpotlightAnnotation> spotlights)
    {
        var areas = spotlights.Select(spotlight => spotlight.Rect).Where(rect => rect is { Width: > 0, Height: > 0 }).ToArray();
        if (areas.Length == 0)
            return;

        var state = g.Save();
        g.SmoothingMode = SmoothingMode.AntiAlias;
        var picture = CutOutArea;
        var brush = SketchRenderer.GetToolColorBrush(SpotlightShade);
        bool overlap = areas.Where((area, i) => areas.Skip(i + 1).Any(other => other.IntersectsWith(area))).Any();
        if (overlap)
        {
            // Holes that touch would cancel each other out in a single shape.
            using var shade = new Region(picture);
            foreach (var area in areas)
            {
                using var hole = SketchRenderer.RoundedRect(area, 6);
                shade.Exclude(hole);
            }

            g.FillRegion(brush, shade);
        }
        else
        {
            using var shade = new GraphicsPath(FillMode.Alternate);
            shade.AddRectangle(picture);
            g.SetClip(picture, CombineMode.Intersect);
            foreach (var area in areas)
            {
                using var hole = SketchRenderer.RoundedRect(area, 6);
                shade.AddPath(hole, connect: false);
            }

            g.FillPath(brush, shade);
        }

        g.Restore(state);
    }

    private void PaintSpotlightPreview(Graphics g, Rectangle area)
    {
        // With others already there the rest is dark anyway, so only show where the new one will be.
        if (_undoStack.OfType<SpotlightAnnotation>().Any())
            g.DrawRectangle(GetThemeDashPen(), area);
        else
            PaintSpotlights(g, [new SpotlightAnnotation(area)]);
    }

    private static void PaintImageAnnotation(Graphics g, ImageAnnotation image)
    {
        var state = g.Save();
        g.InterpolationMode = InterpolationMode.HighQualityBicubic;
        g.PixelOffsetMode = PixelOffsetMode.Half;
        using var attributes = new ImageAttributes();
        attributes.SetWrapMode(WrapMode.TileFlipXY);
        if (image.Opacity < 1f)
            attributes.SetColorMatrix(new ColorMatrix { Matrix33 = image.Opacity });
        g.DrawImage(image.Picture, image.Rect, 0, 0, image.Picture.Width, image.Picture.Height, GraphicsUnit.Pixel, attributes);
        g.Restore(state);
    }
}
