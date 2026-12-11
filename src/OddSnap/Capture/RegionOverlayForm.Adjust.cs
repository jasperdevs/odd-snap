using System.Drawing;
using System.Windows.Forms;

namespace OddSnap.Capture;

/// <summary>Resizing the area of a screenshot before it is taken, for those who turned that on.</summary>
public sealed partial class RegionOverlayForm
{
    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    public bool AdjustsArea { get; set; }

    private AreaResizer? _resizer;
    private CaptureControlBar? _adjustBar;

    private Rectangle SelectionOnScreen => new(_selectionRect.X + _virtualBounds.X, _selectionRect.Y + _virtualBounds.Y, _selectionRect.Width, _selectionRect.Height);

    /// <summary>The area was chosen: capture it, or resize it first.</summary>
    private void ChooseRegion(Rectangle region)
    {
        if (!AdjustsArea || IsEditor)
        {
            RegionSelected?.Invoke(region);
            return;
        }

        ResetAutoDetectUpdateQueue();
        ClearCrosshairGuides();
        _autoDetectActive = false;
        _autoDetectRect = Rectangle.Empty;
        _resizer = new AreaResizer(region, new Rectangle(0, 0, _bmpW, _bmpH));
        _selectionRect = _resizer.Area;
        _hasSelection = true;
        _adjustBar = new CaptureControlBar(
            SelectionOnScreen,
            FormatSelectionSize(),
            [
                new CaptureBarButton("check", "Capture", "Enter", Primary: true, FinishAdjusting),
                new CaptureBarButton("close", "Cancel", "Esc", Primary: false, Cancel, Labeled: false)
            ]);
        _adjustBar.Show(this);
        Invalidate();
    }

    private string FormatSelectionSize() => $"{_selectionRect.Width} × {_selectionRect.Height}";

    private void FinishAdjusting()
    {
        if (_resizer is not { } resizer)
            return;

        StopAdjusting();
        RegionSelected?.Invoke(resizer.Area);
    }

    private void StopAdjusting()
    {
        _resizer = null;
        _adjustBar?.Dispose();
        _adjustBar = null;
    }

    /// <returns>False for a press outside of the area, which chooses another one.</returns>
    private bool BeginAdjusting(Point location)
    {
        if (_resizer is null)
            return false;
        if (_resizer.Begin(location))
            return true;

        StopAdjusting();
        return false;
    }

    private bool ContinueAdjusting(Point location)
    {
        if (_resizer is null)
            return false;

        if (_resizer.IsDragging)
        {
            _resizer.DragTo(location);
            AdjustedAreaChanged();
        }

        Cursor = _resizer.CursorAt(location);
        return true;
    }

    private bool EndAdjusting()
    {
        if (_resizer is null)
            return false;

        _resizer.End();
        _adjustBar?.MoveBeside(SelectionOnScreen);
        return true;
    }

    private bool HandleAdjustingKey(KeyEventArgs e)
    {
        if (_resizer is null)
            return false;

        if (e.KeyCode == Keys.Enter)
        {
            FinishAdjusting();
        }
        else if (AreaResizer.StepFor(e.KeyCode) is { } step)
        {
            _resizer.Nudge(step.X, step.Y, resize: e.Shift);
            AdjustedAreaChanged();
            _adjustBar?.MoveBeside(SelectionOnScreen);
        }

        e.Handled = e.SuppressKeyPress = true;
        return true;
    }

    private void AdjustedAreaChanged()
    {
        var before = _selectionRect;
        _selectionRect = _resizer!.Area;
        if (before == _selectionRect)
            return;

        _adjustBar?.SetStatus(FormatSelectionSize());
        Invalidate(Rectangle.Inflate(Rectangle.Union(before, _selectionRect), AreaResizer.PaintReach, AreaResizer.PaintReach));
    }
}
