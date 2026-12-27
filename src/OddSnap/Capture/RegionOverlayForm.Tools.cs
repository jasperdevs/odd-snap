using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Windows.Forms;
using OddSnap.Models;

namespace OddSnap.Capture;

public sealed partial class RegionOverlayForm
{
    private void CompleteFreeform()
    {
        int minX = int.MaxValue, minY = int.MaxValue, maxX = int.MinValue, maxY = int.MinValue;
        foreach (var p in _freeformPoints)
        { minX = Math.Min(minX, p.X); minY = Math.Min(minY, p.Y); maxX = Math.Max(maxX, p.X); maxY = Math.Max(maxY, p.Y); }
        var bb = new Rectangle(minX, minY, maxX - minX, maxY - minY);
        if (bb.Width < 3 || bb.Height < 3) return;

        var annotated = SelectionSource(out var temporary);
        using var owned = temporary;
        var r = new Bitmap(bb.Width, bb.Height, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(r))
        {
            var pts = _freeformPoints.Select(p => new Point(p.X - minX, p.Y - minY)).ToArray();
            using var cp = new GraphicsPath(); cp.AddPolygon(pts); g.SetClip(cp);
            g.DrawImage(annotated, new Rectangle(0, 0, bb.Width, bb.Height), bb, GraphicsUnit.Pixel);
        }
        FreeformSelected?.Invoke(r);
    }

    /// <summary>The freehand selection: where it is on this window, and its outline from there.</summary>
    internal (Rectangle Area, Point[] Outline) FreeformShape
    {
        get
        {
            int left = _freeformPoints.Min(p => p.X), top = _freeformPoints.Min(p => p.Y);
            var area = Rectangle.FromLTRB(left, top, _freeformPoints.Max(p => p.X), _freeformPoints.Max(p => p.Y));
            return (area, [.. _freeformPoints.Select(p => new Point(p.X - left, p.Y - top))]);
        }
    }

    internal bool HasAnnotations => _drawings.Count != 0;

    // Borrow the original or cached frame only until the crop has its own pixels.
    private Bitmap SelectionSource(out Bitmap? temporary)
    {
        temporary = null;
        if (_drawings.Count == 0 && _renderSkipIndex < 0)
            return _screenshot;
        if (ShouldKeepCommittedPicture() && GetCommittedPicture() is { } committed)
            return committed.Bitmap;
        return temporary = CreateCommittedAnnotationsBitmap();
    }

    internal Bitmap RenderSelection(Rectangle selection)
    {
        // Turned drawings get slightly other edges when drawn from another corner, so those are still cut from the whole.
        if (HasAnnotations && !ShouldKeepCommittedPicture() && _drawings.All(drawing => drawing.Rotation == 0))
            return RenderLargeSelection(selection);

        var source = SelectionSource(out var temporary);
        using (temporary)
        {
            // GDI+ does not copy a whole picture but shares it, and the memory of the kept one is freed with this window.
            if (temporary is null && source != _screenshot && selection.Contains(new Rectangle(Point.Empty, source.Size)))
                return CopyOf(source);
            return ScreenCapture.CropRegion(source, selection);
        }
    }

    private static Bitmap CopyOf(Bitmap source)
    {
        var copy = new Bitmap(source.Width, source.Height, source.PixelFormat);
        using var g = Graphics.FromImage(copy);
        g.CompositingMode = CompositingMode.SourceCopy;
        g.DrawImageUnscaled(source, 0, 0);
        return copy;
    }

    /// <summary>Draws only the selected part: with several large monitors, a copy of everything takes long and a lot of memory.</summary>
    private Bitmap RenderLargeSelection(Rectangle selection)
    {
        // The same limits as ScreenCapture.CropRegion.
        selection.Intersect(new Rectangle(0, 0, _bmpW, _bmpH));
        int x = selection.X, y = selection.Y, width = selection.Width, height = selection.Height;
        if (width <= 0 || height <= 0)
            return new Bitmap(1, 1);

        var result = new Bitmap(width, height, PixelFormat.Format32bppPArgb);
        using var g = Graphics.FromImage(result);
        g.CompositingMode = CompositingMode.SourceCopy;
        g.DrawImage(_screenshot, new Rectangle(0, 0, width, height), new Rectangle(x, y, width, height), GraphicsUnit.Pixel);
        g.CompositingMode = CompositingMode.SourceOver;
        g.TranslateTransform(-x, -y);
        RenderAnnotationsTo(g);
        return result;
    }

    /// <summary>
    /// Renders the screenshot with all annotations in creation order (Excalidraw style).
    /// </summary>
    public Bitmap RenderAnnotatedBitmap()
    {
        var source = SelectionSource(out var temporary);
        return temporary ?? new Bitmap(source);
    }

    /// <summary>
    /// Shared annotation rendering: iterates the typed undo stack and draws each annotation.
    /// Used by both on-screen paint and final bitmap rendering.
    /// </summary>
    /// <param name="part">Only what shows here has to be drawn, and the clip is already set to it. Null: everything.</param>
    private void RenderAnnotationsTo(Graphics g, Rectangle? part = null)
    {
        using var paintedBlurRegion = new Region();
        paintedBlurRegion.MakeEmpty();
        // Under the other drawings, so an arrow that points into a spotlight stays bright. While one is being
        // moved it is painted live instead.
        if (_renderSkipIndex < 0 || _drawings[_renderSkipIndex] is not SpotlightAnnotation)
            PaintSpotlights(g, _drawings.OfType<SpotlightAnnotation>());
        var highlightRegions = BuildHighlightRegions();
        var paintedHighlightColors = new HashSet<int>();

        try
        {
            for (int i = 0; i < _drawings.Count; i++)
            {
                if (i == _renderSkipIndex) continue;
                // Highlights of one color are drawn together, wherever they are.
                if (part is { } shown && _drawings[i] is not (HighlightAnnotation or SpotlightAnnotation) && !GetPaintBounds(_drawings[i]).IntersectsWith(shown)) continue;
                switch (_drawings[i])
                {
                    case BlurRect blur:
                        PaintBlurRectOnce(g, blur, paintedBlurRegion);
                        break;
                    case HighlightAnnotation h:
                        int colorKey = h.Color.ToArgb();
                        if (paintedHighlightColors.Add(colorKey) && highlightRegions.TryGetValue(colorKey, out var region))
                            PaintHighlightRegion(g, region, h.Color);
                        break;
                    default:
                        RenderAnnotationTo(g, _drawings[i]);
                        break;
                }
            }
        }
        finally
        {
            foreach (var region in highlightRegions.Values)
                region.Dispose();
        }
    }

    private void RenderAnnotationTo(Graphics g, Annotation entry)
    {
        if (entry.Rotation == 0)
        {
            RenderUpright(g, entry);
            return;
        }

        var state = g.Save();
        try
        {
            TurnAround(g, entry);
            RenderUpright(g, entry);
        }
        finally
        {
            g.Restore(state);
        }
    }

    private void TurnAround(Graphics g, Annotation drawing)
    {
        var middle = DrawingTurn.Middle(GetUnturnedBounds(drawing));
        g.TranslateTransform(middle.X, middle.Y);
        g.RotateTransform(drawing.Rotation);
        g.TranslateTransform(-middle.X, -middle.Y);
    }

    private void RenderUpright(Graphics g, Annotation entry)
    {
        switch (entry)
        {
            case EraserFill ef:
                using (var brush = new SolidBrush(ef.Color))
                    g.FillRectangle(brush, ef.Rect);
                break;
            case BlurRect br:
                PaintBlurRect(g, br.Rect, br.Scale);
                break;
            case BlackoutRect bo:
                PaintBlackout(g, bo.Rect);
                break;
            case SpotlightAnnotation when _renderSkipIndex < 0:
                break; // all at once, before everything else
            case SpotlightAnnotation moving:
                PaintSpotlights(g, _drawings.OfType<SpotlightAnnotation>().Where(other => !ReferenceEquals(other, _drawings[_renderSkipIndex])).Append(moving));
                break;
            case ImageAnnotation im:
                PaintImageAnnotation(g, im);
                break;
            case DrawStroke ds:
                SketchRenderer.DrawFreehandStroke(g, ds.Points, ds.Color, 6f * ds.Thickness, AnnotationStrokeShadow, ds.PreservePoints);
                break;
            case HighlightAnnotation h:
                using (var path = SketchRenderer.RoundedRect(h.Rect, 5))
                using (var region = new Region(path))
                    PaintHighlightRegion(g, region, h.Color);
                break;
            case RectShapeAnnotation { HandDrawn: true } rs:
                SketchRenderer.DrawHandRect(g, rs.Rect, rs.Color, rs.Seed, AnnotationStrokeShadow, rs.Thickness, rs.Filled);
                break;
            case RectShapeAnnotation rs:
                SketchRenderer.DrawRectShape(g, rs.Rect, rs.Color, AnnotationStrokeShadow, rs.Thickness, rs.Filled);
                break;
            case CircleShapeAnnotation { HandDrawn: true } cs:
                SketchRenderer.DrawHandCircle(g, cs.Rect, cs.Color, cs.Seed, AnnotationStrokeShadow, cs.Thickness, cs.Filled);
                break;
            case CircleShapeAnnotation cs:
                SketchRenderer.DrawCircleShape(g, cs.Rect, cs.Color, AnnotationStrokeShadow, cs.Thickness, cs.Filled);
                break;
            case LineAnnotation { HandDrawn: true } ln:
                SketchRenderer.DrawHandLine(g, ln.From, ln.To, ln.Color, ln.Seed, AnnotationStrokeShadow, ln.Thickness);
                break;
            case LineAnnotation ln:
                SketchRenderer.DrawLine(g, ln.From, ln.To, ln.Color, ln.Seed, AnnotationStrokeShadow, ln.Thickness);
                break;
            case RulerAnnotation ra:
                PaintRuler(g, ra.From, ra.To);
                break;
            case ArrowAnnotation { HandDrawn: true } a:
                SketchRenderer.DrawHandArrow(g, a.From, a.To, a.Color, a.Seed, AnnotationStrokeShadow, a.Thickness);
                break;
            case ArrowAnnotation a:
                SketchRenderer.DrawArrow(g, a.From, a.To, a.Color, a.Seed, strokeShadow: AnnotationStrokeShadow, weight: a.Thickness);
                break;
            case CurvedArrowAnnotation { HandDrawn: true } ca:
                SketchRenderer.DrawHandCurvedArrow(g, ca.Points, ca.Color, ca.Seed, AnnotationStrokeShadow, ca.Thickness);
                break;
            case CurvedArrowAnnotation ca:
                SketchRenderer.DrawCurvedArrow(g, ca.Points, ca.Color, ca.Seed, AnnotationStrokeShadow, ca.Thickness);
                break;
            case StepNumberAnnotation sn:
                PaintStepNumber(g, sn);
                break;
            case TextAnnotation ta:
                PaintExcalidrawText(g, ta.Pos, ta.Text, ta.FontSize, ta.Color, ta.Bold, ta.Italic, ta.Stroke, ta.Shadow, ta.Background, ta.FontFamily, ta.StrokeWidth, ta.BackgroundStyle);
                break;
            case MagnifierAnnotation ma:
                PaintMagnifierAt(g, ma);
                break;
            case EmojiAnnotation ea:
                PaintEmojiAnnotation(g, ea.Pos, ea.Emoji, ea.Size);
                break;
        }
    }

    private Dictionary<int, Region> BuildHighlightRegions()
    {
        var regions = new Dictionary<int, Region>();
        for (int i = 0; i < _drawings.Count; i++)
        {
            if (i == _renderSkipIndex) continue;
            if (_drawings[i] is not HighlightAnnotation highlight || highlight.Rect.Width <= 0 || highlight.Rect.Height <= 0)
                continue;

            int colorKey = highlight.Color.ToArgb();
            if (!regions.TryGetValue(colorKey, out var region))
            {
                region = new Region();
                region.MakeEmpty();
                regions[colorKey] = region;
            }

            using var path = SketchRenderer.RoundedRect(highlight.Rect, 5);
            if (highlight.Rotation != 0)
            {
                using var turn = new Matrix();
                turn.RotateAt(highlight.Rotation, DrawingTurn.Middle(highlight.Rect));
                path.Transform(turn);
            }

            region.Union(path);
        }
        return regions;
    }

    private static void PaintHighlightRegion(Graphics g, Region region, Color color)
    {
        var state = g.Save();
        try
        {
            g.SetClip(region, CombineMode.Intersect);
            var brush = SketchRenderer.GetToolColorBrush(Color.FromArgb(92, color.R, color.G, color.B));
            g.FillRegion(brush, region);
        }
        finally
        {
            g.Restore(state);
        }
    }

    private void PaintBlurRectOnce(Graphics g, BlurRect blur, Region paintedBlurRegion)
    {
        if (blur.Rect.Width <= 0 || blur.Rect.Height <= 0)
            return;

        using var drawRegion = new Region(blur.Rect);
        drawRegion.Exclude(paintedBlurRegion);

        var state = g.Save();
        try
        {
            g.SetClip(drawRegion, CombineMode.Intersect);
            PaintBlurRect(g, blur.Rect, blur.Scale);
        }
        finally
        {
            g.Restore(state);
        }

        paintedBlurRegion.Union(blur.Rect);
    }
}
