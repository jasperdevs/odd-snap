using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Text;
using System.Drawing.Imaging;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Windows.Forms;
using System.Linq;
using OddSnap.Helpers;
using OddSnap.Models;
using OddSnap.Services;

namespace OddSnap.Capture;

public sealed partial class RegionOverlayForm
{
    private static void ApplyUiGraphics(Graphics g)
    {
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.CompositingMode = CompositingMode.SourceOver;
        g.CompositingQuality = CompositingQuality.Default; // gamma-corrected blending thins dark text
        g.InterpolationMode = InterpolationMode.HighQualityBicubic;
        g.PixelOffsetMode = PixelOffsetMode.HighQuality;
        g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;
    }

    protected override void OnPaint(PaintEventArgs e)
    {
        if (_released)
            return;

        var paintStarted = PerformanceTrace.Timestamp();
        var g = e.Graphics;
        g.InterpolationMode = InterpolationMode.NearestNeighbor;
        g.PixelOffsetMode = PixelOffsetMode.None;
        g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;
        g.SmoothingMode = SmoothingMode.None;

        // Blit the screenshot plus committed annotations. Large multi-monitor
        // captures skip the duplicate full-size cache and repaint annotations
        // directly into the clipped paint region.
        var clip = e.ClipRectangle;
        g.CompositingMode = CompositingMode.SourceCopy;
        if (IsEditorZoomed)
        {
            PaintZoomedEditor(g);
        }
        else if (ShouldCacheCommittedAnnotationsBitmap())
        {
            // Plain GDI copy: several times cheaper than DrawImage on every hover frame.
            _backgroundBlit.Blit(g, GetCommittedAnnotationsBitmap(), clip);
        }
        else
        {
            DisposeCommittedAnnotationsBitmap();
            // The largest pictures gain the most from the plain copy, and usually the screen was already read into its memory.
            _backgroundBlit.Blit(g, _screenshot, clip);
            if (_drawings.Count > 0 || _renderSkipIndex >= 0)
            {
                g.CompositingMode = CompositingMode.SourceOver;
                g.SmoothingMode = SmoothingMode.AntiAlias;
                RenderAnnotationsTo(g);
            }
        }
        g.CompositingMode = CompositingMode.SourceOver;
        if (IsEditor)
            PaintAroundEditorImage(g);

        bool isSelectionMode = IsSelectionCaptureMode();
        // Zoomed in, what is chosen is still shown on the window: dark around all of it, and with a label that can be read.
        bool showsZoomedCrop = isSelectionMode && IsEditorZoomed;

        g.SmoothingMode = SmoothingMode.AntiAlias;

        // Live tool previews (active drawing in progress)
        PaintAnnotations(g);

        PaintSelectedDrawing(g);

        if (_mode == CaptureMode.ColorPicker)
            return; // magnifier is its own layered window, overlay stays static

        if (isSelectionMode)
        {
            // What a click would take stays lit when the button goes down, until dragging selects something else.
            var chosen = _hasSelection ? _selectionRect
                : _isSelecting ? _clickAutoDetectRect
                : _autoDetectActive ? _autoDetectRect : Rectangle.Empty;
            // With nothing chosen a click takes the whole screen, so none of it is dark.
            if (!chosen.IsEmpty)
            {
                var state = g.Save();
                if (showsZoomedCrop)
                {
                    g.ResetTransform();
                    chosen = Rectangle.Round(ToView(chosen));
                }

                SelectionFrameRenderer.DimAround(g, chosen, clip);
                SelectionFrameRenderer.DrawFrame(g, chosen, ClientRectangle);
                g.Restore(state);
            }
        }

        // Selection borders (on top of everything)
        switch (_mode)
        {
            case CaptureMode.Rectangle when _isSelecting && _hasSelection:
            case CaptureMode.Center when _isSelecting && _hasSelection:
            case CaptureMode.Ocr when _isSelecting && _hasSelection:
            case CaptureMode.Scan when _isSelecting && _hasSelection:
            case CaptureMode.Sticker when _isSelecting && _hasSelection:
            case CaptureMode.Rectangle when _hasSelection && !_isSelecting:
            case CaptureMode.Center when _hasSelection && !_isSelecting:
            case CaptureMode.Ocr when _hasSelection && !_isSelecting:
            case CaptureMode.Scan when _hasSelection && !_isSelecting:
            case CaptureMode.Sticker when _hasSelection && !_isSelecting:
                if (_resizer is not null)
                {
                    _resizer.PaintHandles(g);
                    break;
                }

                var rectangleCursor = GetReadoutCursorPoint();
                var labelState = g.Save();
                if (showsZoomedCrop)
                    g.ResetTransform();
                SelectionSizeReadout.Draw(
                    g,
                    showsZoomedCrop ? Point.Round(ToView(new RectangleF(rectangleCursor, SizeF.Empty)).Location) : rectangleCursor,
                    InPicturePixels(_selectionRect),
                    _readoutFont,
                    ClientRectangle,
                    GetSelectionReadoutDetails(rectangleCursor),
                    showsZoomedCrop ? Rectangle.Round(ToView(_selectionRect)) : _selectionRect);
                g.Restore(labelState);
                break;

            case CaptureMode.Freeform when _freeformPoints.Count >= 2:
                SelectionFrameRenderer.DrawFreeform(g, _freeformPoints, closed: ShouldFillFreeformPreview(_freeformPoints), clip);
                if (ShouldFillFreeformPreview(_freeformPoints))
                {
                    var freeformCursor = GetReadoutCursorPoint();
                    SelectionSizeReadout.Draw(
                        g,
                        freeformCursor,
                        GetFreeformBounds(_freeformPoints),
                        _readoutFont,
                        ClientRectangle,
                        GetSelectionReadoutDetails(freeformCursor),
                        onScreen: Rectangle.Empty);
                }
                break;
        }

        DrawCrosshairGuides(g);
        DrawCaptureMagnifier(g);

        g.SmoothingMode = SmoothingMode.Default;

        if (!_firstPaintLogged)
        {
            _firstPaintLogged = true;
            PerformanceTrace.LogElapsed(
                "perf.capture.overlay-first-paint",
                paintStarted,
                $"{ClientSize.Width}x{ClientSize.Height} clip={e.ClipRectangle.Width}x{e.ClipRectangle.Height}");
        }
        else if (_isSelecting)
        {
            var elapsed = PerformanceTrace.ElapsedSince(paintStarted);
            var now = PerformanceTrace.Timestamp();
            if (elapsed >= TimeSpan.FromMilliseconds(16)
                && (_lastDragPaintLogTicks == 0 || PerformanceTrace.ElapsedSince(_lastDragPaintLogTicks) >= TimeSpan.FromMilliseconds(500)))
            {
                _lastDragPaintLogTicks = now;
                AppDiagnostics.LogInfo(
                    "perf.capture.drag-repaint",
                    $"{elapsed.TotalMilliseconds:F1} ms · selection={_selectionRect.Width}x{_selectionRect.Height} clip={e.ClipRectangle.Width}x{e.ClipRectangle.Height}");
            }
        }
    }

    private Rectangle GetFreeformRepaintBounds(IReadOnlyList<Point> points)
    {
        if (points.Count < 2)
            return Rectangle.Empty;

        var bounds = GetFreeformBounds(points);
        var dirty = InflateForRepaint(bounds, 26);

        if (ShouldFillFreeformPreview(points))
        {
            var cursor = points[^1];
            var readoutBounds = SelectionSizeReadout.GetBounds(
                cursor,
                bounds,
                _readoutFont,
                ClientRectangle,
                GetSelectionReadoutDetails(cursor),
                onScreen: Rectangle.Empty);
            if (!readoutBounds.IsEmpty)
                dirty = Rectangle.Union(dirty, InflateForRepaint(readoutBounds, 10));
        }

        return dirty;
    }

    private void InvalidateSelectionChrome(Rectangle oldSelection, Point oldCursor, Rectangle newSelection, Point newCursor)
    {
        // The first or last bit of a selection changes the whole screen: it gets dark around it, or light again.
        if (SelectionFrameRenderer.IsShown(oldSelection) != SelectionFrameRenderer.IsShown(newSelection))
        {
            Invalidate();
            return;
        }

        InvalidateSelectionChromePart(oldSelection, oldCursor);
        InvalidateSelectionChromePart(newSelection, newCursor);
    }

    private void InvalidateSelectionChromePart(Rectangle selection, Point cursor)
    {
        if (selection.Width <= 2 || selection.Height <= 2)
            return;

        var selectionDirty = selection;
        selectionDirty.Inflate(16, 16);
        Invalidate(selectionDirty);

        var readoutBounds = SelectionSizeReadout.GetBounds(
            cursor,
            selection,
            _readoutFont,
            ClientRectangle,
            GetSelectionReadoutDetails(cursor));
        if (!readoutBounds.IsEmpty)
            Invalidate(InflateForRepaint(readoutBounds, 10));
    }

    private static bool ShouldFillFreeformPreview(IReadOnlyList<Point> points)
    {
        if (points.Count < 4)
            return false;

        var bounds = GetFreeformBounds(points);
        return bounds.Width >= 14 && bounds.Height >= 14;
    }

    private static Rectangle GetFreeformBounds(IReadOnlyList<Point> points)
    {
        if (points.Count == 0)
            return Rectangle.Empty;

        int left = points[0].X;
        int top = points[0].Y;
        int right = points[0].X;
        int bottom = points[0].Y;
        for (int i = 1; i < points.Count; i++)
        {
            left = Math.Min(left, points[i].X);
            top = Math.Min(top, points[i].Y);
            right = Math.Max(right, points[i].X);
            bottom = Math.Max(bottom, points[i].Y);
        }

        return Rectangle.FromLTRB(left, top, right, bottom);
    }

    private void DrawCrosshairGuides(Graphics g)
    {
        if (!_crosshairVisible || _crosshairPoint == Point.Empty)
            return;

        var point = _crosshairPoint;
        int gap = 5;
        var line = SketchRenderer.GetToolColorBrush(Color.FromArgb(150, UiChrome.SystemAccent));

        if (point.X - gap > 0)
        {
            g.FillRectangle(line, 0, point.Y, point.X - gap, 1);
        }

        if (point.X + gap < ClientSize.Width)
        {
            int x = point.X + gap;
            g.FillRectangle(line, x, point.Y, ClientSize.Width - x, 1);
        }

        if (point.Y - gap > 0)
        {
            g.FillRectangle(line, point.X, 0, 1, point.Y - gap);
        }

        if (point.Y + gap < ClientSize.Height)
        {
            int y = point.Y + gap;
            g.FillRectangle(line, point.X, y, 1, ClientSize.Height - y);
        }
    }

    private void DrawCaptureMagnifier(Graphics g)
    {
        if (!_captureMagnifierVisible || _captureMagnifierBounds.IsEmpty)
            return;

        var bounds = _captureMagnifierBounds;
        var lensRect = new Rectangle(
            bounds.X + PickerMagnifierForm.Pad,
            bounds.Y + PickerMagnifierForm.Pad,
            PickerMagnifierForm.LensSize,
            PickerMagnifierForm.LensSize);

        PickerMagnifierForm.DrawLens(g, lensRect, _magBitmap);
    }

    private static Pen? _rulerLinePen;
    private static Pen? _rulerTickPen;
    private static SolidBrush? _rulerFgBrush;
    private static Font _rulerFont => UiChrome.SharedFont(UiChrome.SmallText);
    private static int _rulerThemeKey;

    private static void EnsureRulerChrome()
    {
        var text = UiChrome.SurfaceTextPrimary;
        var line = UiChrome.SystemAccent;
        int key = HashCode.Combine(text, line, UiChrome.ScaleFloat(2f));
        if (_rulerLinePen != null && _rulerThemeKey == key) return;

        _rulerLinePen?.Dispose();
        _rulerTickPen?.Dispose();
        _rulerFgBrush?.Dispose();

        _rulerLinePen = new Pen(line, UiChrome.ScaleFloat(2f)) { StartCap = LineCap.Flat, EndCap = LineCap.Flat };
        _rulerTickPen = new Pen(line, UiChrome.ScaleFloat(2f)) { StartCap = LineCap.Round, EndCap = LineCap.Round };
        _rulerFgBrush = new SolidBrush(text);
        _rulerThemeKey = key;
    }

    private void PaintRuler(Graphics g, Point from, Point to)
    {
        float dx = to.X - from.X;
        float dy = to.Y - from.Y;
        float dist = MathF.Sqrt(dx * dx + dy * dy);
        float angle = MathF.Atan2(dy, dx) * 180f / MathF.PI;

        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.TextRenderingHint = System.Drawing.Text.TextRenderingHint.AntiAliasGridFit;

        float nx = 0, ny = 0;
        if (dist > 1) { nx = -dy / dist; ny = dx / dist; }
        float tickHalf = UiChrome.ScaleFloat(6f);

        EnsureRulerChrome();

        g.DrawLine(_rulerLinePen!, from, to);
        g.DrawLine(_rulerTickPen!, from.X - nx * tickHalf, from.Y - ny * tickHalf,
                            from.X + nx * tickHalf, from.Y + ny * tickHalf);
        g.DrawLine(_rulerTickPen!, to.X - nx * tickHalf, to.Y - ny * tickHalf,
                            to.X + nx * tickHalf, to.Y + ny * tickHalf);

        // A picture that is larger than the screen is shown smaller in the editor, but measured in its own pixels.
        float scale = _editorImage is null ? 1f : (float)_editorImage.Width / EditorBounds.Width;
        string text = $"{(int)(dist * scale)}px  \u00b7  {Math.Abs(dx) * scale:0} \u00d7 {Math.Abs(dy) * scale:0}  \u00b7  {angle:0.0}\u00b0";
        var sz = g.MeasureString(text, _rulerFont);
        var label = CursorLabelPlacement.PlaceBesideLine(from, to, new SizeF(sz.Width + UiChrome.ScaleFloat(20f), sz.Height + UiChrome.ScaleFloat(10f)), new RectangleF(0, 0, _bmpW, _bmpH));
        WindowsDockRenderer.PaintSurface(g, label, UiChrome.ScaledControlRadius);
        g.DrawString(text, _rulerFont, _rulerFgBrush!, label.X + UiChrome.ScaleFloat(10f), label.Y + UiChrome.ScaleFloat(5f));

        g.TextRenderingHint = System.Drawing.Text.TextRenderingHint.SystemDefault;
        g.SmoothingMode = SmoothingMode.Default;
    }

    private Graphics GetBlurPreviewGraphics(Size size)
    {
        if (size.Width <= 0 || size.Height <= 0)
            throw new ArgumentOutOfRangeException(nameof(size));

        if (_blurPreviewBitmap == null || _blurPreviewSize != size)
        {
            _blurPreviewGraphics?.Dispose();
            _blurPreviewBitmap?.Dispose();
            _blurPreviewBitmap = new Bitmap(size.Width, size.Height, PixelFormat.Format32bppArgb);
            _blurPreviewGraphics = Graphics.FromImage(_blurPreviewBitmap);
            _blurPreviewSize = size;
        }

        return _blurPreviewGraphics!;
    }

    /// <param name="scale">Larger when the picture was shown smaller while blurring, so the same text stays just as hidden.</param>
    private void PaintBlurRect(Graphics g, Rectangle rect, float scale = 1f)
    {
        if (rect.Width < 3 || rect.Height < 3) return;
        var clamped = Rectangle.Intersect(rect, new Rectangle(0, 0, _bmpW, _bmpH));
        if (clamped.Width < 1 || clamped.Height < 1) return;
        int blockSize = Math.Max(2, (int)Math.Ceiling(Math.Clamp(Math.Min(clamped.Width, clamped.Height) / scale / 12, 6, 18) * scale));
        int sw = Math.Max(1, clamped.Width / blockSize);
        int sh = Math.Max(1, clamped.Height / blockSize);
        var small = GetBlurPreviewGraphics(new Size(sw, sh));
        small.Clear(Color.Transparent);
        small.InterpolationMode = InterpolationMode.NearestNeighbor;
        small.PixelOffsetMode = PixelOffsetMode.Half;
        small.DrawImage(GetSafeScreenshot(), new Rectangle(0, 0, sw, sh), clamped, GraphicsUnit.Pixel);

        var state = g.Save();
        try
        {
            g.InterpolationMode = InterpolationMode.NearestNeighbor;
            g.PixelOffsetMode = PixelOffsetMode.Half;
            g.DrawImage(_blurPreviewBitmap!, clamped);
        }
        finally
        {
            g.Restore(state);
        }
    }

}
