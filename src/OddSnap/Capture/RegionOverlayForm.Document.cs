using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using OddSnap.Models;
using OddSnap.Services;

namespace OddSnap.Capture;

/// <summary>Hands out the picture and its drawings separately, and opens them again.</summary>
public sealed partial class RegionOverlayForm
{
    private AddedBackdrop? _addedBackdrop;

    /// <summary>The screenshot on the canvas, without a background that was added around it.</summary>
    private Rectangle PictureArea
    {
        get
        {
            if (_addedBackdrop is not { } backdrop || _editorImage is null)
                return CutOutArea;
            float x = (float)EditorBounds.Width / _editorImage.Width, y = (float)EditorBounds.Height / _editorImage.Height;
            return Rectangle.Round(new RectangleF(EditorBounds.X + backdrop.Placement.X * x, EditorBounds.Y + backdrop.Placement.Y * y, backdrop.Placement.Width * x, backdrop.Placement.Height * y));
        }
    }

    /// <summary>The selected part of the screen with its drawings, or null when nothing was drawn there.</summary>
    internal DrawingDocument? CreateDocument(Rectangle selection)
    {
        if (_drawings.Count == 0)
            return null;

        selection = Rectangle.Intersect(selection, new Rectangle(0, 0, _bmpW, _bmpH));
        var drawings = DrawingsWithin(selection).Select(drawing => MoveAnnotation(drawing, -selection.X, -selection.Y)).ToList();
        // The magnifier also has to know where to look.
        drawings = drawings.ConvertAll(drawing => drawing is MagnifierAnnotation glass ? glass with { SrcRect = glass.SrcRect with { X = glass.SrcRect.X - selection.X, Y = glass.SrcRect.Y - selection.Y } } : drawing);
        if (drawings.Count == 0 || selection.Width < 1 || selection.Height < 1)
            return null;

        using var part = _screenshot.Clone(selection, PixelFormat.Format32bppArgb);
        var shown = new Rectangle(Point.Empty, selection.Size);
        var (picture, rest) = BakeBlackouts(part, shown, drawings, GetAnnotationBounds);
        return new DrawingDocument { Picture = picture, Drawings = CopyPictures(rest), Shown = shown, NextStepNumber = _nextStepNumber };
    }

    /// <summary>What is in the editor now. The caller owns it.</summary>
    internal DrawingDocument CreateDocument()
    {
        var (picture, rest) = BakeBlackouts(_editorImage!, EditorBounds, _drawings, GetAnnotationBounds);
        AddedBackdrop? backdrop = null;
        if (_addedBackdrop is { } added)
        {
            // The picture below the background must not show it either.
            var (plain, _) = BakeBlackouts(added.Picture, PictureArea, _drawings, GetAnnotationBounds);
            backdrop = added with { Picture = plain };
        }

        return new DrawingDocument { Picture = picture, Drawings = CopyPictures(rest), Shown = EditorBounds, NextStepNumber = _nextStepNumber, Backdrop = backdrop };
    }

    private static Annotation[] CopyPictures(IEnumerable<Annotation> drawings) =>
        drawings.Select(drawing => drawing is ImageAnnotation image ? image with { Picture = new Bitmap(image.Picture) } : drawing).ToArray();

    /// <summary>Creates the editor with drawings that can still be changed. Takes ownership.</summary>
    internal static RegionOverlayForm CreateEditor(DrawingDocument document, Rectangle workingArea)
    {
        var editor = CreateEditor(document.Picture, workingArea);
        var (from, to) = (document.Shown, editor.EditorBounds);
        float x = (float)to.Width / from.Width, y = (float)to.Height / from.Height;
        foreach (var drawing in document.Drawings)
        {
            if (drawing is ImageAnnotation image)
                editor._ownedPictures.Add(image.Picture);
            if (DrawingTransform.Apply(drawing, p => new PointF(to.X + (p.X - from.X) * x, to.Y + (p.Y - from.Y) * y), x, editor.GetAnnotationBounds) is { } placed)
                editor._drawings.Add(placed);
        }

        if (document.Backdrop is { } backdrop)
        {
            editor._addedBackdrop = backdrop;
            editor._ownedPictures.Add(backdrop.Picture);
        }

        editor._nextStepNumber = document.NextStepNumber;
        editor.SetMode(CaptureMode.Select);
        editor.DrawingsChanged();
        return editor;
    }

    /// <summary>Makes blacked out areas part of the picture. Also drops what is completely behind one.</summary>
    /// <returns>A new picture, and the other drawings.</returns>
    internal static (Bitmap Picture, Annotation[] Others) BakeBlackouts(Bitmap picture, Rectangle shown, IReadOnlyList<Annotation> drawings, Func<Annotation, Rectangle> bounds)
    {
        var result = picture.Clone(new Rectangle(Point.Empty, picture.Size), PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(result))
        {
            g.ScaleTransform((float)picture.Width / shown.Width, (float)picture.Height / shown.Height);
            g.TranslateTransform(-shown.X, -shown.Y);
            foreach (var blackout in drawings.OfType<BlackoutRect>())
                PaintBlackout(g, blackout.Rect);
        }

        return (result, drawings
            .Where((drawing, i) => drawing is not BlackoutRect && !drawings.Skip(i + 1).OfType<BlackoutRect>().Any(blackout => blackout.Rect.Contains(bounds(drawing))))
            .ToArray());
    }

    /// <summary>The drawings that show in a part of the canvas. Magnifiers that look outside of it keep what they show.</summary>
    private IEnumerable<Annotation> DrawingsWithin(Rectangle part)
    {
        foreach (var drawing in _drawings)
        {
            if (!GetAnnotationBounds(drawing).IntersectsWith(part))
                continue;
            yield return drawing is MagnifierAnnotation magnifier && !part.Contains(magnifier.SrcRect) ? Freeze(magnifier) : drawing;
        }
    }

    /// <summary>Turns a magnifier into a picture of itself.</summary>
    private ImageAnnotation Freeze(MagnifierAnnotation magnifier)
    {
        var area = Rectangle.Inflate(GetMagnifierGlass(magnifier), 4, 4);
        var picture = new Bitmap(area.Width, area.Height, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(picture))
        {
            g.TranslateTransform(-area.X, -area.Y);
            PaintMagnifierAt(g, magnifier);
        }

        _ownedPictures.Add(picture);
        return new ImageAnnotation(area, picture);
    }

    /// <summary>Continues with a changed picture and takes the drawings along.</summary>
    /// <param name="map">Where a pixel of the old picture ends up in the new one.</param>
    /// <param name="scale">How much larger things got.</param>
    private void ChangePicture(Bitmap next, Func<PointF, PointF> map, float scale = 1f, IEnumerable<Annotation>? drawings = null, AddedBackdrop? backdrop = null)
    {
        var (canvas, bounds) = BuildEditorCanvas(next, new Size(_bmpW, _bmpH));
        var old = EditorBounds;
        float from = (float)_editorImage!.Width / old.Width, to = (float)bounds.Width / next.Width;
        var moved = (drawings ?? _drawings)
            .Select(drawing => DrawingTransform.Apply(drawing, p =>
            {
                var pixel = map(new PointF((p.X - old.X) * from, (p.Y - old.Y) * from));
                return new PointF(bounds.X + pixel.X * to, bounds.Y + pixel.Y * to);
            }, from * scale * to, GetAnnotationBounds))
            .OfType<Annotation>()
            .ToArray();

        RememberState();
        _drawings.Clear();
        _drawings.AddRange(moved.Where(drawing => GetAnnotationBounds(drawing).IntersectsWith(bounds)));
        _editorImage = next;
        _ownedPictures.Add(next);
        _addedBackdrop = backdrop;
        EditorBounds = bounds;
        ReplaceScreenshot(canvas);
        FitEditor();
    }

    /// <summary>The drawings on another picture than the one shown, like the one without its background.</summary>
    private Bitmap RenderOn(Bitmap picture, Point placement)
    {
        var result = picture.Clone(new Rectangle(Point.Empty, picture.Size), PixelFormat.Format32bppArgb);
        using var g = Graphics.FromImage(result);
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.InterpolationMode = InterpolationMode.HighQualityBicubic;
        g.TranslateTransform(-placement.X, -placement.Y);
        g.ScaleTransform((float)_editorImage!.Width / EditorBounds.Width, (float)_editorImage.Height / EditorBounds.Height);
        g.TranslateTransform(-EditorBounds.X, -EditorBounds.Y);
        RenderAnnotationsTo(g);
        return result;
    }
}
