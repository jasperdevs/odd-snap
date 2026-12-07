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

        var annotated = RenderAnnotatedBitmap();
        var r = new Bitmap(bb.Width, bb.Height, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(r))
        {
            var pts = _freeformPoints.Select(p => new Point(p.X - minX, p.Y - minY)).ToArray();
            using var cp = new GraphicsPath(); cp.AddPolygon(pts); g.SetClip(cp);
            g.DrawImage(annotated, new Rectangle(0, 0, bb.Width, bb.Height), bb, GraphicsUnit.Pixel);
        }
        annotated.Dispose();
        FreeformSelected?.Invoke(r);
    }

    /// <summary>
    /// Renders the screenshot with all annotations in creation order (Excalidraw style).
    /// </summary>
    public Bitmap RenderAnnotatedBitmap()
    {
        if (_undoStack.Count == 0 && _renderSkipIndex < 0)
            return new Bitmap(_screenshot);

        if (!ShouldCacheCommittedAnnotationsBitmap())
            return CreateCommittedAnnotationsBitmap();

        return new Bitmap(GetCommittedAnnotationsBitmap());
    }

    /// <summary>
    /// Shared annotation rendering: iterates the typed undo stack and draws each annotation.
    /// Used by both on-screen paint and final bitmap rendering.
    /// </summary>
    private void RenderAnnotationsTo(Graphics g)
    {
        using var paintedBlurRegion = new Region();
        paintedBlurRegion.MakeEmpty();
        // Under the other drawings, so an arrow that points into a spotlight stays bright. While one is being
        // moved it is painted live instead.
        if (_renderSkipIndex < 0 || _undoStack[_renderSkipIndex] is not SpotlightAnnotation)
            PaintSpotlights(g, _undoStack.OfType<SpotlightAnnotation>());
        var highlightRegions = BuildHighlightRegions();
        var paintedHighlightColors = new HashSet<int>();

        try
        {
            for (int i = 0; i < _undoStack.Count; i++)
            {
                if (i == _renderSkipIndex) continue;
                switch (_undoStack[i])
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
                        RenderAnnotationTo(g, _undoStack[i]);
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
        switch (entry)
        {
            case EraserFill ef:
                using (var brush = new SolidBrush(ef.Color))
                    g.FillRectangle(brush, ef.Rect);
                break;
            case BlurRect br:
                PaintBlurRect(g, br.Rect);
                break;
            case BlackoutRect bo:
                PaintBlackout(g, bo.Rect);
                break;
            case SpotlightAnnotation when _renderSkipIndex < 0:
                break; // all at once, before everything else
            case SpotlightAnnotation moving:
                PaintSpotlights(g, _undoStack.OfType<SpotlightAnnotation>().Where(other => !ReferenceEquals(other, _undoStack[_renderSkipIndex])).Append(moving));
                break;
            case ImageAnnotation im:
                PaintImageAnnotation(g, im);
                break;
            case DrawStroke ds:
                SketchRenderer.DrawFreehandStroke(g, ds.Points, ds.Color, 6f * ds.Weight, AnnotationStrokeShadow);
                break;
            case HighlightAnnotation h:
                using (var path = SketchRenderer.RoundedRect(h.Rect, 5))
                using (var region = new Region(path))
                    PaintHighlightRegion(g, region, h.Color);
                break;
            case RectShapeAnnotation rs:
                SketchRenderer.DrawRectShape(g, rs.Rect, rs.Color, AnnotationStrokeShadow, rs.Weight, rs.Filled);
                break;
            case CircleShapeAnnotation cs:
                SketchRenderer.DrawCircleShape(g, cs.Rect, cs.Color, AnnotationStrokeShadow, cs.Weight, cs.Filled);
                break;
            case LineAnnotation ln:
                SketchRenderer.DrawLine(g, ln.From, ln.To, ln.Color, ln.From.GetHashCode(), AnnotationStrokeShadow, ln.Weight);
                break;
            case RulerAnnotation ra:
                PaintRuler(g, ra.From, ra.To);
                break;
            case ArrowAnnotation a:
                SketchRenderer.DrawArrow(g, a.From, a.To, a.Color, a.From.GetHashCode(), strokeShadow: AnnotationStrokeShadow, weight: a.Weight);
                break;
            case CurvedArrowAnnotation ca:
                SketchRenderer.DrawCurvedArrow(g, ca.Points, ca.Color, ca.Points.Count * 7919, AnnotationStrokeShadow, ca.Weight);
                break;
            case StepNumberAnnotation sn:
                PaintStepNumber(g, sn.Pos, sn.Number, sn.Color);
                break;
            case TextAnnotation ta:
                PaintExcalidrawText(g, ta.Pos, ta.Text, ta.FontSize, ta.Color, ta.Bold, ta.Italic, ta.Stroke, ta.Shadow, ta.Background, ta.FontFamily, ta.StrokeWidth, ta.BackgroundStyle);
                break;
            case MagnifierAnnotation ma:
                PaintPlacedMagnifier(g, ma.Pos, ma.SrcRect);
                break;
            case EmojiAnnotation ea:
                PaintEmojiAnnotation(g, ea.Pos, ea.Emoji, ea.Size);
                break;
        }
    }

    private Dictionary<int, Region> BuildHighlightRegions()
    {
        var regions = new Dictionary<int, Region>();
        for (int i = 0; i < _undoStack.Count; i++)
        {
            if (i == _renderSkipIndex) continue;
            if (_undoStack[i] is not HighlightAnnotation highlight || highlight.Rect.Width <= 0 || highlight.Rect.Height <= 0)
                continue;

            int colorKey = highlight.Color.ToArgb();
            if (!regions.TryGetValue(colorKey, out var region))
            {
                region = new Region();
                region.MakeEmpty();
                regions[colorKey] = region;
            }

            using var path = SketchRenderer.RoundedRect(highlight.Rect, 5);
            region.Union(path);
        }
        return regions;
    }

    private static void PaintHighlightRegion(Graphics g, Region region, Color color)
    {
        var state = g.Save();
        try
        {
            g.SetClip(region, CombineMode.Replace);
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
            g.SetClip(drawRegion, CombineMode.Replace);
            PaintBlurRect(g, blur.Rect);
        }
        finally
        {
            g.Restore(state);
        }

        paintedBlurRegion.Union(blur.Rect);
    }
}
