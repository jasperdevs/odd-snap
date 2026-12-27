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
            PaintZoomedEditor(g, clip);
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
        if (IsEditor && !IsEditorZoomed)
        {
            ForgetZoomedPicture();
            PaintAroundEditorImage(g);
        }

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

    private static Font RulerFont => UiChrome.SharedFont(UiChrome.SmallText, FontStyle.Bold);
    private static Font RulerDetailFont => UiChrome.SharedFont(UiChrome.SmallText);
    private static float RulerPadding => UiChrome.ScaleFloat(10f);
    private static float RulerTextGap => UiChrome.ScaleFloat(8f);

    /// <summary>A picture that is larger than the screen is shown smaller in the editor, but measured in its own pixels.</summary>
    private float RulerScale => _editorImage is null ? 1f : (float)_editorImage.Width / EditorBounds.Width;

    /// <summary>The length, and for a slanted line also how wide, how high and how steep it is. Up is positive.</summary>
    internal static (string Length, string Details) DescribeRuler(Point from, Point to, float scale)
    {
        float dx = to.X - from.X, dy = to.Y - from.Y;
        string length = $"{MathF.Round(MathF.Sqrt(dx * dx + dy * dy) * scale):0} px";
        if (dx == 0 || dy == 0)
            return (length, "");

        // The same line has the same angle, from whichever end it was drawn.
        float angle = MathF.Atan(-dy / dx) * 180f / MathF.PI;
        return (length, $"{Math.Abs(dx) * scale:0} \u00d7 {Math.Abs(dy) * scale:0}   {angle:0.0}\u00b0");
    }

    private (RectangleF Bounds, string Length, string Details, float LengthWidth) GetRulerLabel(Point from, Point to)
    {
        var (length, details) = DescribeRuler(from, to, RulerScale);
        SizeF lengthSize, detailSize;
        lock (TextMeasureGraphics)
        {
            lengthSize = TextMeasureGraphics.MeasureString(length, RulerFont);
            detailSize = TextMeasureGraphics.MeasureString(details, RulerDetailFont);
        }

        float width = lengthSize.Width + (details.Length == 0 ? 0 : RulerTextGap + detailSize.Width);
        var size = new SizeF(width + RulerPadding * 2, lengthSize.Height + RulerPadding);
        return (CursorLabelPlacement.PlaceBesideLine(from, to, size, new RectangleF(0, 0, _bmpW, _bmpH)), length, details, lengthSize.Width);
    }

    private void PaintRuler(Graphics g, Point from, Point to)
    {
        var state = g.Save();
        g.SmoothingMode = SmoothingMode.AntiAlias;
        // From here on whole numbers lie between pixels, so a line of two pixels is sharp when it is straight.
        g.PixelOffsetMode = PixelOffsetMode.Half;
        g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;

        var label = GetRulerLabel(from, to);
        float dx = to.X - from.X, dy = to.Y - from.Y;
        float length = MathF.Sqrt(dx * dx + dy * dy);
        if (length >= 1)
        {
            float ux = dx / length, uy = dy / length;
            // Across the line, away from the label.
            float nx = -uy, ny = ux;
            if (nx * (label.Bounds.X + label.Bounds.Width / 2 - (from.X + to.X) / 2f) + ny * (label.Bounds.Y + label.Bounds.Height / 2 - (from.Y + to.Y) / 2f) > 0)
                (nx, ny) = (-nx, -ny);

            float thick = MathF.Max(2f, MathF.Round(UiChrome.ScaleFloat(2f))), thin = MathF.Max(1f, MathF.Round(UiChrome.ScaleFloat(1f)));
            using var marks = new GraphicsPath();
            using var line = new GraphicsPath();
            void Add(GraphicsPath path, float along, float near, float far)
            {
                // Half a pixel along the line, so that a mark of one pixel is sharp on a straight ruler.
                float at = path == marks && thin % 2 == 1 ? along + 0.5f : along;
                path.StartFigure();
                path.AddLine(from.X + ux * at + nx * near, from.Y + uy * at + ny * near, from.X + ux * at + nx * far, from.Y + uy * at + ny * far);
            }

            // A mark every 10 pixels, longer at 50 and at 100, like on a real ruler.
            float step = 10f / RulerScale;
            int every = step >= UiChrome.ScaleFloat(5f) ? 1 : 5;
            float end = UiChrome.ScaleFloat(9f);
            for (int i = every; i * step < length - step / 2; i += every)
                Add(marks, i * step, 0, UiChrome.ScaleFloat(i % 10 == 0 ? 11f : i % 5 == 0 ? 8f : 5f));

            line.AddLine(from.X, from.Y, to.X, to.Y);
            Add(line, 0, -end, end);
            Add(line, length, -end, end);

            // White with a dark edge can be seen on every picture.
            var edge = Color.FromArgb(200, 0, 0, 0);
            using (var pen = new Pen(edge, thin + 2f))
                g.DrawPath(pen, marks);
            using (var pen = new Pen(edge, thick + 2f) { StartCap = LineCap.Round, EndCap = LineCap.Round })
                g.DrawPath(pen, line);
            using (var pen = new Pen(Color.White, thin))
                g.DrawPath(pen, marks);
            using (var pen = new Pen(Color.White, thick) { StartCap = LineCap.Round, EndCap = LineCap.Round })
                g.DrawPath(pen, line);
        }

        g.PixelOffsetMode = PixelOffsetMode.Default;
        WindowsDockRenderer.PaintSurface(g, label.Bounds, UiChrome.ScaledControlRadius);
        float x = label.Bounds.X + RulerPadding, y = label.Bounds.Y + RulerPadding / 2;
        using (var text = new SolidBrush(UiChrome.SurfaceTextPrimary))
            g.DrawString(label.Length, RulerFont, text, x, y);
        using (var text = new SolidBrush(UiChrome.SurfaceTextSecondary))
            g.DrawString(label.Details, RulerDetailFont, text, x + label.LengthWidth + RulerTextGap, y);
        g.Restore(state);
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
