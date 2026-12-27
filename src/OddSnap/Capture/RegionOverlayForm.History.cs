using System.Drawing;
using OddSnap.Models;
using OddSnap.Services;

namespace OddSnap.Capture;

/// <summary>
/// Undo and redo. Every change remembers how things were before it, so moving, recoloring, deleting and cropping
/// can all be undone, each in one step.
/// </summary>
public sealed partial class RegionOverlayForm
{
    private const int MaxRemembered = 200;
    private static readonly TimeSpan SameChangeWithin = TimeSpan.FromSeconds(1);

    private sealed record EditState(Bitmap Screenshot, Bitmap? EditorImage, Rectangle EditorBounds, Annotation[] Drawings, int NextStepNumber, AddedBackdrop? Backdrop);

    private readonly List<EditState> _past = new();
    private readonly List<EditState> _future = new();
    /// <summary>Pictures made while editing. They live until no state needs them any more.</summary>
    private readonly List<Bitmap> _ownedPictures = new();
    private string? _lastChange;
    private long _lastChangeAt;
    private bool _hasUnusedPictures;

    private EditState CurrentState => new(_screenshot, _editorImage, EditorBounds, _drawings.ToArray(), _nextStepNumber, _addedBackdrop);

    /// <summary>Call before changing anything.</summary>
    /// <param name="change">Changes with the same name right after each other, like dragging through colors, are one step.</param>
    private void RememberState(string? change = null)
    {
        long now = Environment.TickCount64;
        bool same = change is not null && change == _lastChange && now - _lastChangeAt < SameChangeWithin.TotalMilliseconds && _past.Count > 0;
        _lastChange = change;
        _lastChangeAt = now;
        // Not now: the change may be about to use a picture that no state knows yet.
        _hasUnusedPictures |= _future.Count > 0;
        _future.Clear();
        if (!same)
        {
            _past.Add(CurrentState);
            if (_past.Count > MaxRemembered)
            {
                _past.RemoveAt(0);
                _hasUnusedPictures = true;
            }
        }

        RefreshEditorBar();
    }

    private void Undo() => Travel(_past, _future);

    private void Redo() => Travel(_future, _past);

    private void Travel(List<EditState> from, List<EditState> to)
    {
        if (_isTyping)
            CommitText();
        CancelActivePointerInteraction();
        if (from.Count == 0)
            return;

        to.Add(CurrentState);
        var state = from[^1];
        from.RemoveAt(from.Count - 1);
        _lastChange = null;

        bool otherPicture = state.EditorBounds != EditorBounds;
        _screenshot = state.Screenshot;
        _editorImage = state.EditorImage;
        EditorBounds = state.EditorBounds;
        _nextStepNumber = state.NextStepNumber;
        _addedBackdrop = state.Backdrop;
        _drawings.Clear();
        _drawings.AddRange(state.Drawings);
        Deselect();
        DrawingsChanged();
        if (IsEditor && otherPicture)
            FitEditor();
        RefreshEditorBar();
    }

    /// <summary>Call when a change is complete.</summary>
    private void DrawingsChanged()
    {
        if (_hasUnusedPictures)
            DisposeUnusedPictures();
        MarkCommittedAnnotationsDirty();
        // Its outline and handles, where they are now and where they will be.
        InvalidatePart(_selectionChrome);
        InvalidatePart(GetSelectionChrome());
        // What was being drawn, and what follows the mouse from here on.
        InvalidatePart(_lastLivePreviewPaintExtent);
        InvalidatePart(ComputeCurrentLivePreviewExtent());
        // It gets sharper or softer with something selected.
        if (_crosshairVisible)
            InvalidateCrosshair(_crosshairPoint);
    }

    /// <summary>Continues with another picture. The state before it has to be remembered first.</summary>
    private void ReplaceScreenshot(Bitmap next)
    {
        _ownedPictures.Add(next);
        _screenshot = next;
        Deselect();
        DisposeCommittedPicture();
        DrawingsChanged();
    }

    private void DisposeUnusedPictures()
    {
        _hasUnusedPictures = false;
        var used = new HashSet<Bitmap>(ReferenceEqualityComparer.Instance);
        foreach (var state in _past.Concat(_future).Append(CurrentState))
        {
            used.Add(state.Screenshot);
            if (state.EditorImage is not null)
                used.Add(state.EditorImage);
            if (state.Backdrop is not null)
                used.Add(state.Backdrop.Picture);
            foreach (var image in state.Drawings.OfType<ImageAnnotation>())
                used.Add(image.Picture);
        }

        foreach (var picture in _ownedPictures.Where(picture => !used.Contains(picture)).ToArray())
        {
            _ownedPictures.Remove(picture);
            picture.Dispose();
        }
    }

    private void DisposeOwnedPictures()
    {
        _past.Clear();
        _future.Clear();
        foreach (var picture in _ownedPictures)
            picture.Dispose();
        _ownedPictures.Clear();
        _editorMenu?.Dispose();
    }
}
