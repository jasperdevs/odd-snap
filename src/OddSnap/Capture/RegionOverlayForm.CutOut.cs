using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using OddSnap.Models;

namespace OddSnap.Capture;

/// <summary>
/// Cut out tool: drag across the image to remove a horizontal band (drag up/down) or a
/// vertical band (drag sideways). The parts on either side close the gap. Annotations made so
/// far are baked in first; Ctrl+Z undoes later annotations and then the cut itself.
/// </summary>
public sealed partial class RegionOverlayForm
{
    private static readonly Color CutPreviewFill = Color.FromArgb(90, 232, 17, 35);
    private static readonly Color CutPreviewEdge = Color.FromArgb(230, 232, 17, 35);

    private sealed record CutOutState(Bitmap Screenshot, Annotation[] Annotations, Rectangle EditorBounds, int NextStepNumber, Bitmap? EditorImage);

    private readonly Stack<CutOutState> _cutOutHistory = new();
    private readonly List<Bitmap> _cutOutBitmaps = new();
    private bool _isCuttingOut;
    private Point _cutOutStart;

    /// <summary>The area cuts apply to: the edited image, or the whole capture.</summary>
    private Rectangle CutOutArea => EditorBounds.IsEmpty ? new Rectangle(0, 0, _bmpW, _bmpH) : EditorBounds;

    /// <summary>The band to remove for a drag, clipped to the cut area. Empty when too thin.</summary>
    private Rectangle GetCutOutBand(Point from, Point to, out bool horizontal)
    {
        var area = CutOutArea;
        horizontal = Math.Abs(to.Y - from.Y) >= Math.Abs(to.X - from.X);
        Rectangle band;
        if (horizontal)
        {
            int top = Math.Clamp(Math.Min(from.Y, to.Y), area.Top, area.Bottom);
            int bottom = Math.Clamp(Math.Max(from.Y, to.Y), area.Top, area.Bottom);
            band = new Rectangle(area.X, top, area.Width, bottom - top);
        }
        else
        {
            int left = Math.Clamp(Math.Min(from.X, to.X), area.Left, area.Right);
            int right = Math.Clamp(Math.Max(from.X, to.X), area.Left, area.Right);
            band = new Rectangle(left, area.Y, right - left, area.Height);
        }

        bool tooThin = horizontal ? band.Height < 2 : band.Width < 2;
        bool wholeArea = horizontal ? band.Height >= area.Height : band.Width >= area.Width;
        return tooThin || wholeArea ? Rectangle.Empty : band;
    }

    private void BeginCutOut(Point p)
    {
        _isCuttingOut = true;
        _cutOutStart = p;
    }

    private void PaintCutOutPreview(Graphics g, Point cursor)
    {
        if (!_isCuttingOut)
            return;

        var band = GetCutOutBand(_cutOutStart, cursor, out bool horizontal);
        if (band.IsEmpty)
            return;

        using var fill = new SolidBrush(CutPreviewFill);
        g.FillRectangle(fill, band);
        using var edge = new Pen(CutPreviewEdge, 2f) { DashStyle = DashStyle.Dash };
        if (horizontal)
        {
            g.DrawLine(edge, band.Left, band.Top, band.Right, band.Top);
            g.DrawLine(edge, band.Left, band.Bottom, band.Right, band.Bottom);
        }
        else
        {
            g.DrawLine(edge, band.Left, band.Top, band.Left, band.Bottom);
            g.DrawLine(edge, band.Right, band.Top, band.Right, band.Bottom);
        }
    }

    private Rectangle GetCutOutPreviewExtent(Point cursor)
    {
        if (!_isCuttingOut)
            return Rectangle.Empty;
        // The band always spans the full area, so repaint the area.
        return CutOutArea;
    }

    private void FinishCutOut(Point p)
    {
        if (!_isCuttingOut)
            return;

        _isCuttingOut = false;
        var band = GetCutOutBand(_cutOutStart, p, out bool horizontal);
        if (!band.IsEmpty)
            ApplyCutOut(band, horizontal);
        Invalidate();
    }

    private void ApplyCutOut(Rectangle band, bool horizontal)
    {
        if (IsEditor)
        {
            CutOutOfEditor(band, horizontal);
            return;
        }

        var area = CutOutArea;
        using var baked = RenderAnnotatedBitmap();
        var next = new Bitmap(_bmpW, _bmpH, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(next))
        {
            g.CompositingMode = CompositingMode.SourceCopy;
            g.InterpolationMode = InterpolationMode.NearestNeighbor;
            g.PixelOffsetMode = PixelOffsetMode.Half;
            g.DrawImageUnscaled(baked, 0, 0);

            Rectangle source, freed;
            Point target;
            if (horizontal)
            {
                source = new Rectangle(area.X, band.Bottom, area.Width, area.Bottom - band.Bottom);
                target = new Point(area.X, band.Top);
                freed = new Rectangle(area.X, area.Bottom - band.Height, area.Width, band.Height);
            }
            else
            {
                source = new Rectangle(band.Right, area.Y, area.Right - band.Right, area.Height);
                target = new Point(band.Left, area.Y);
                freed = new Rectangle(area.Right - band.Width, area.Y, band.Width, area.Height);
            }

            if (source.Width > 0 && source.Height > 0)
                g.DrawImage(baked, new Rectangle(target, source.Size), source, GraphicsUnit.Pixel);
            g.FillRectangle(Brushes.Black, freed);
        }

        PushCutOutState(next);
    }

    /// <summary>Remembers the current picture and its annotations for undo, and continues with a new one.</summary>
    private void PushCutOutState(Bitmap next)
    {
        _cutOutHistory.Push(new CutOutState(_screenshot, _undoStack.ToArray(), EditorBounds, _nextStepNumber, _editorImage));
        _cutOutBitmaps.Add(next);
        _screenshot = next;
        _undoStack.Clear();
        _redoStack.Clear();
        _selectedAnnotationIndex = -1;
        DisposeCommittedAnnotationsBitmap();
        MarkCommittedAnnotationsDirty();
    }

    /// <summary>Undoes the last cut once there are no later annotations left to undo.</summary>
    private bool TryUndoCutOut()
    {
        if (_undoStack.Count > 0 || _cutOutHistory.Count == 0)
            return false;

        var state = _cutOutHistory.Pop();
        var current = _screenshot;
        _screenshot = state.Screenshot;
        _undoStack.AddRange(state.Annotations);
        _redoStack.Clear();
        _nextStepNumber = state.NextStepNumber;
        EditorBounds = state.EditorBounds;
        if (IsEditor)
        {
            _editorImage!.Dispose();
            _editorImage = state.EditorImage;
            FitEditor();
        }
        _selectedAnnotationIndex = -1;
        if (_cutOutBitmaps.Remove(current))
            current.Dispose();
        DisposeCommittedAnnotationsBitmap();
        MarkCommittedAnnotationsDirty();
        Invalidate();
        return true;
    }

    private void DisposeCutOutBitmaps()
    {
        DisposeEditorImages();
        foreach (var bitmap in _cutOutBitmaps)
            bitmap.Dispose();
        _cutOutBitmaps.Clear();
        _cutOutHistory.Clear();
    }
}
