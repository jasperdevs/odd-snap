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
    private bool _handDrawn;
    private int _nextSeed = Random.Shared.Next();

    private static bool TakesLineStyle(Annotation drawing) => drawing is DrawStroke || CanBeHandDrawn(drawing);

    private static bool CanBeHandDrawn(Annotation drawing) => drawing is ArrowAnnotation or CurvedArrowAnnotation or LineAnnotation or RectShapeAnnotation or CircleShapeAnnotation;

    private Annotation WithToolStyle(Annotation drawing) => drawing switch
    {
        _ when CanBeHandDrawn(drawing) => drawing with { Weight = _lineWeight, HandDrawn = _handDrawn, Seed = _nextSeed },
        DrawStroke or StepNumberAnnotation => drawing with { Weight = _lineWeight },
        _ => drawing,
    };

    /// <summary>What is being dragged out right now, exactly as it will look when the mouse is released.</summary>
    private Annotation? GetDrawingInProgress(Point cursor)
    {
        Annotation? drawing = _mode switch
        {
            CaptureMode.RectShape when _isRectShapeDragging && GetShapeRect(cursor) is { Width: > 1, Height: > 1 } rect => new RectShapeAnnotation(rect, _toolColor, _fillShapes),
            CaptureMode.CircleShape when _isCircleShapeDragging && GetShapeRect(cursor) is { Width: > 1, Height: > 1 } rect => new CircleShapeAnnotation(rect, _toolColor, _fillShapes),
            CaptureMode.Line when _isLineDragging => new LineAnnotation(_lineStart, Straighten(_lineStart, cursor), _toolColor),
            CaptureMode.Arrow when _isArrowDragging => new ArrowAnnotation(_arrowStart, Straighten(_arrowStart, cursor), _toolColor),
            CaptureMode.CurvedArrow when _isCurvedArrowDragging && _currentCurvedArrow is { Count: >= 2 } curve => new CurvedArrowAnnotation(curve, _toolColor),
            CaptureMode.Draw when _isSelecting && _currentStroke is { Count: >= 2 } stroke => new DrawStroke(stroke, _toolColor),
            _ => null,
        };
        return drawing is null ? null : WithToolStyle(drawing);
    }

    /// <summary>Everything it paints on, with its shadow, thickness and wobble. With Shift that is not where the mouse is.</summary>
    private Rectangle GetDrawingInProgressExtent(Point cursor) =>
        GetDrawingInProgress(cursor) is { } drawing ? Rectangle.Inflate(GetAnnotationBounds(drawing), 16 + (int)(6 * drawing.Thickness), 16 + (int)(6 * drawing.Thickness)) : Rectangle.Empty;

    private static int LineRowCount => LineWeights.Length + 2;
    private static int LineRowHeight => UiChrome.ScaleInt(32);

    /// <summary>Text has its own thickness and background settings.</summary>
    private bool ShowsLineRow => !(_colorPickerForText && _isTyping);

    /// <summary>The thickness buttons, then filled shapes and the hand-drawn style.</summary>
    private Rectangle GetLineRowButton(int index)
    {
        int gap = UiChrome.ScaleInt(4), count = LineRowCount;
        int width = (ColorSpectrumWidth - gap * (count - 1)) / count;
        return new Rectangle(ColorValueRowRect.X + index * (width + gap), ColorValueRowRect.Bottom + ColorPopupGap + ColorRowHeight + ColorPopupGap, width, LineRowHeight);
    }

    private int GetLineRowButtonAt(Point p) => Enumerable.Range(0, LineRowCount).FirstOrDefault(i => GetLineRowButton(i).Contains(p), -1);

    private void PaintLineRow(Graphics g)
    {
        for (int i = 0; i < LineRowCount; i++)
        {
            var button = GetLineRowButton(i);
            bool fill = i == LineWeights.Length, hand = i > LineWeights.Length;
            bool active = hand ? _handDrawn : fill ? _fillShapes : LineWeights[i] == _lineWeight;
            WindowsDockRenderer.PaintButton(g, button, active, hovered: false, pressed: false);
            if (fill)
            {
                float size = UiChrome.ScaleInt(16);
                var shape = new RectangleF(button.X + (button.Width - size) / 2, button.Y + (button.Height - size) / 2, size, size);
                using var path = RRect(shape, 3);
                g.FillPath(SketchRenderer.GetToolColorBrush(_fillShapes ? UiChrome.SurfaceTextPrimary : Color.FromArgb(70, UiChrome.SurfaceTextPrimary)), path);
                g.DrawPath(SketchRenderer.GetRoundJoinPen(UiChrome.SurfaceTextPrimary, 1.5f), path);
            }
            else if (hand)
            {
                float inset = UiChrome.ScaleFloat(10), middle = button.Y + button.Height / 2f, swing = UiChrome.ScaleFloat(5);
                PointF[] wave = [new(button.Left + inset, middle + swing / 2), new(button.Left + button.Width * 0.38f, middle - swing), new(button.Left + button.Width * 0.6f, middle + swing), new(button.Right - inset, middle - swing / 2)];
                g.DrawCurve(SketchRenderer.GetRoundCapPen(UiChrome.SurfaceTextPrimary, UiChrome.ScaleFloat(1.8f)), wave, 0.6f);
            }
            else
            {
                int inset = UiChrome.ScaleInt(11), y = button.Y + button.Height / 2;
                g.DrawLine(SketchRenderer.GetRoundCapPen(UiChrome.SurfaceTextPrimary, UiChrome.ScaleFloat(3.5f) * LineWeights[i]), button.Left + inset, y, button.Right - inset, y);
            }
        }
    }

    private bool HandleLineRowClick(Point p)
    {
        int index = GetLineRowButtonAt(p);
        if (index < 0)
            return false;

        // Also changes the drawing that is selected.
        var picked = PickedDrawing;
        if (index > LineWeights.Length)
        {
            _handDrawn = !_handDrawn;
            if (picked is not null && CanBeHandDrawn(picked))
                ReplaceSelectedDrawing(picked with { HandDrawn = _handDrawn });
        }
        else if (index == LineWeights.Length)
        {
            _fillShapes = !_fillShapes;
            if (picked is RectShapeAnnotation rect)
                ReplaceSelectedDrawing(rect with { Filled = _fillShapes });
            else if (picked is CircleShapeAnnotation circle)
                ReplaceSelectedDrawing(circle with { Filled = _fillShapes });
        }
        else
        {
            _lineWeight = LineWeights[index];
            if (picked is not null && (TakesLineStyle(picked) || picked is StepNumberAnnotation))
                ReplaceSelectedDrawing(picked with { Weight = _lineWeight });
        }

        Invalidate(InflateForRepaint(GetColorPickerBounds(), 12));
        RefreshToolbar();
        return true;
    }

    /// <summary>Darkens everything except the given areas.</summary>
    private void PaintSpotlights(Graphics g, IEnumerable<SpotlightAnnotation> spotlights)
    {
        var areas = spotlights.Select(spotlight => spotlight.Rect).Where(rect => rect is { Width: > 0, Height: > 0 }).ToArray();
        if (areas.Length == 0)
            return;

        var state = g.Save();
        g.SmoothingMode = SmoothingMode.AntiAlias;
        var picture = PictureArea;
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
        if (_drawings.OfType<SpotlightAnnotation>().Any())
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
