using System.Drawing;
using System.Drawing.Drawing2D;
using OddSnap.Helpers;
using OddSnap.Models;

namespace OddSnap.Capture;

/// <summary>
/// The screenshot with all finished drawings on it, kept as one picture so that painting the window is only a copy.
/// After a change just the part that can look different is drawn again and repainted. When it is not certain which
/// part that is, all of it is.
/// </summary>
public sealed partial class RegionOverlayForm
{
    /// <summary>What the drawings looked like: which there were, the one that is painted live instead, and all else they depend on.</summary>
    private sealed record PaintedState(Annotation[] Drawings, int Skipped, object Surroundings)
    {
        public Annotation[] Shown { get; } = Drawings.Where((_, i) => i != Skipped).ToArray();
    }

    private GdiPicture? _committedPicture;
    /// <summary>The part of the kept picture that is out of date.</summary>
    private Rectangle _committedStale;
    private PaintedState? _markedState;

    private Rectangle WholePicture => new(0, 0, _bmpW, _bmpH);

    private object Surroundings => (_screenshot, _editorImage, EditorBounds, _addedBackdrop, AnnotationStrokeShadow,
        UiChrome.UiScale, UiChrome.SurfaceElevated, UiChrome.SurfaceBorderStrong, UiChrome.SurfaceTextPrimary, UiChrome.SurfaceTextSecondary);

    private bool ShouldKeepCommittedPicture()
        => (long)_bmpW * _bmpH <= MaxCommittedAnnotationCachePixels;

    /// <summary>Call after changing the drawings, or which one is painted live. Repaints what looks different now.</summary>
    private void MarkCommittedAnnotationsDirty()
    {
        var now = new PaintedState(_drawings.ToArray(), _renderSkipIndex, Surroundings);
        var changed = ChangedPart(_markedState ?? new PaintedState([], -1, now.Surroundings), now);
        _markedState = now;
        _committedStale = Cover(_committedStale, changed);
        if (IsEditorZoomed)
            Invalidate();
        else
            InvalidatePart(changed);
    }

    private void InvalidatePart(Rectangle part)
    {
        if (part.Width > 0 && part.Height > 0)
            Invalidate(part);
    }

    private static Rectangle Cover(Rectangle a, Rectangle b) => a.IsEmpty ? b : b.IsEmpty ? a : Rectangle.Union(a, b);

    /// <summary>The kept picture, up to date. Null when it is the same as the screenshot and there is none yet.</summary>
    private GdiPicture? GetCommittedPicture()
    {
        if (_committedPicture is null)
        {
            if (_drawings.Count == 0)
                return null;
            _committedPicture = new GdiPicture(new Size(_bmpW, _bmpH));
            _committedStale = WholePicture;
            // From now on this one is painted.
            _backgroundBlit.Dispose();
        }

        if (!_committedStale.IsEmpty)
        {
            var part = WithWholeDrawings(_committedStale);
            using (var g = Graphics.FromImage(_committedPicture.Bitmap))
            {
                g.SetClip(part);
                DrawCommitted(g, part);
            }

            _committedStale = Rectangle.Empty;
        }

        return _committedPicture;
    }

    /// <summary>
    /// Some drawings get slightly different pixels when only a part of them is drawn, so they are never cut. How a
    /// picture is turned can even depend on everything that is drawn with it.
    /// </summary>
    private Rectangle WithWholeDrawings(Rectangle part)
    {
        var uncut = _drawings.Where(drawing => !GdiPicture.CutsShapes || drawing is ImageAnnotation or EmojiAnnotation or BlurRect)
            .Select(drawing => (Drawing: drawing, Bounds: drawing is SpotlightAnnotation ? WholePicture : GetPaintBounds(drawing))).ToList();
        while (uncut.FindIndex(next => next.Bounds.IntersectsWith(part)) is >= 0 and var index)
        {
            if (uncut[index].Drawing is ImageAnnotation { Rotation: not 0 } or EmojiAnnotation { Rotation: not 0 })
                return WholePicture;
            part = Rectangle.Union(part, uncut[index].Bounds);
            uncut.RemoveAt(index);
        }

        return Rectangle.Intersect(part, WholePicture);
    }

    private void DisposeCommittedPicture()
    {
        _committedPicture?.Dispose();
        _committedPicture = null;
    }

    private void DrawCommitted(Graphics g, Rectangle? part = null)
    {
        g.CompositingMode = CompositingMode.SourceCopy;
        g.DrawImageUnscaled(_screenshot, 0, 0);
        g.CompositingMode = CompositingMode.SourceOver;
        RenderAnnotationsTo(g, part);
    }

    private Rectangle ChangedPart(PaintedState before, PaintedState now)
    {
        if (!before.Surroundings.Equals(now.Surroundings))
            return WholePicture;

        // Everything outside of a spotlight is dark, and while another drawing is moved they are painted twice.
        if ((before.Skipped != now.Skipped || !SameOf<SpotlightAnnotation>(before.Shown, now.Shown))
            && (before.Drawings.OfType<SpotlightAnnotation>().Any() || now.Drawings.OfType<SpotlightAnnotation>().Any()))
            return WholePicture;

        var old = new HashSet<Annotation>(before.Shown, ReferenceEqualityComparer.Instance);
        var current = new HashSet<Annotation>(now.Shown, ReferenceEqualityComparer.Instance);
        // What stayed has to lie in the same order.
        if (old.Count != before.Shown.Length || current.Count != now.Shown.Length
            || !before.Shown.Where(current.Contains).SequenceEqual(now.Shown.Where(old.Contains), ReferenceEqualityComparer.Instance))
            return WholePicture;

        var changed = before.Shown.Where(drawing => !current.Contains(drawing)).Concat(now.Shown.Where(drawing => !old.Contains(drawing))).ToList();
        // Highlights of one color are drawn together, at the place of the first one in the order.
        foreach (var color in changed.OfType<HighlightAnnotation>().Select(highlight => highlight.Color.ToArgb()).Distinct().ToArray())
        {
            var highlights = before.Shown.Concat(now.Shown).OfType<HighlightAnnotation>().Where(highlight => highlight.Color.ToArgb() == color).ToArray();
            if (!ReferenceEquals(FirstOf(before.Shown, color), FirstOf(now.Shown, color)))
                changed.AddRange(highlights);
        }

        // These show the screenshot as it is with everything blacked out, also what is about to be moved.
        if (!SameOf<BlackoutRect>(before.Drawings, now.Drawings))
            changed.AddRange(now.Shown.Where(drawing => drawing is BlurRect or MagnifierAnnotation));

        var part = Rectangle.Empty;
        foreach (var drawing in changed)
            part = Cover(part, GetPaintBounds(drawing));
        return Rectangle.Intersect(part, WholePicture);
    }

    private static bool SameOf<T>(Annotation[] a, Annotation[] b) where T : Annotation => a.OfType<T>().SequenceEqual(b.OfType<T>());

    private static HighlightAnnotation? FirstOf(Annotation[] drawings, int color) =>
        drawings.OfType<HighlightAnnotation>().FirstOrDefault(highlight => highlight.Color.ToArgb() == color);

    /// <summary>Everything a drawing can paint on, with its shadow, outline and wobble. Rather too much than too little.</summary>
    private Rectangle GetPaintBounds(Annotation drawing)
    {
        var box = GetUnturnedBounds(drawing);
        int x = 24 + (int)Math.Ceiling(16 * drawing.Thickness), y = x;
        switch (drawing)
        {
            case TextAnnotation text:
                // Letters can reach out of their line, like accents on top of each other or a slanted f.
                x = y = x + (int)Math.Ceiling(text.FontSize);
                break;
            case EmojiAnnotation emoji:
                x = y = x + (int)Math.Ceiling(emoji.Size / 2);
                break;
            case DrawStroke or CurvedArrowAnnotation:
                // A curve swings out past the points it goes through.
                (x, y) = (x + box.Width / 7, y + box.Height / 7);
                break;
            case RulerAnnotation ruler:
                box = Rectangle.Union(box, Rectangle.Ceiling(GetRulerLabel(ruler.From, ruler.To).Bounds));
                break;
        }

        return DrawingTurn.BoundsOf(Rectangle.Inflate(box, x, y), drawing.Rotation);
    }
}
