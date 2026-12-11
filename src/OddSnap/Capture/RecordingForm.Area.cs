using System.Drawing;
using System.Windows.Forms;
using OddSnap.Helpers;
using OddSnap.Services;

namespace OddSnap.Capture;

/// <summary>Between choosing an area and recording it: resizing the area, then a countdown.</summary>
public sealed partial class RecordingForm
{
    /// <summary>Whether the area can be resized before recording starts.</summary>
    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    public bool AdjustsArea { get; init; }

    /// <summary>How long to wait before recording. 0 to start right away.</summary>
    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    public int CountdownSeconds { get; init; }

    private AreaResizer? _resizer;
    private RecordingCountdownForm? _countdown;
    private System.Windows.Forms.Timer? _countdownTimer;

    private Rectangle ScreenSelection => new(_selection.X + _virtualBounds.X, _selection.Y + _virtualBounds.Y, _selection.Width, _selection.Height);

    private void AreaChosen()
    {
        if (AdjustsArea)
            StartAdjusting();
        else
            StartCountdown();
    }

    private void StartAdjusting()
    {
        _state = State.Adjusting;
        _magHelper?.Close();
        _resizer = new AreaResizer(_selection, ClientRectangle);
        _selection = _resizer.Area;
        ShowControlBar(
            FormatAreaSize(),
            [
                new CaptureBarButton("record", "Record", "Enter", Primary: true, StartCountdown),
                CancelRecordingButton
            ],
            indicator: null);
        _controlBar!.MoveBeside(ScreenSelection);
        Cursor = _resizer.CursorAt(PointToClient(Cursor.Position));
        Invalidate();
    }

    private CaptureBarButton CancelRecordingButton => new("close", "Cancel", "Esc", Primary: false, CancelFromEscape, Labeled: false);

    private string FormatAreaSize() => $"{_selection.Width} × {_selection.Height}";

    /// <summary>The area is wrong altogether: choose another one.</summary>
    private void ChooseAgain()
    {
        _state = State.Selecting;
        _resizer = null;
        _controlBar?.Hide();
        Invalidate();
    }

    private void DragArea(Point location)
    {
        if (_resizer is null)
            return;

        if (_resizer.IsDragging)
        {
            _resizer.DragTo(location);
            AreaChanged();
        }

        Cursor = _resizer.CursorAt(location);
    }

    private void EndDraggingArea()
    {
        if (_resizer is not { IsDragging: true })
            return;

        _resizer.End();
        _controlBar?.MoveBeside(ScreenSelection);
    }

    private bool HandleAreaKey(Keys keyData)
    {
        if (_state == State.CountingDown && keyData == Keys.Enter)
        {
            StartRecording();
            return true;
        }

        if (_state != State.Adjusting || _resizer is null)
            return false;

        if (keyData == Keys.Enter)
        {
            StartCountdown();
            return true;
        }

        if (AreaResizer.StepFor(keyData & Keys.KeyCode) is not { } step)
            return false;

        _resizer.Nudge(step.X, step.Y, resize: keyData.HasFlag(Keys.Shift));
        AreaChanged();
        _controlBar?.MoveBeside(ScreenSelection);
        return true;
    }

    private void AreaChanged()
    {
        var before = _selection;
        _selection = _resizer!.Area;
        if (before == _selection)
            return;

        _controlBar?.SetStatus(FormatAreaSize());
        UpdateLiveSelectionAdorner();
        Invalidate(Rectangle.Inflate(Rectangle.Union(before, _selection), AreaResizer.PaintReach, AreaResizer.PaintReach));
    }

    private void StartCountdown()
    {
        if (_state is not (State.Selecting or State.Adjusting))
            return;

        _resizer = null;
        if (CountdownSeconds <= 0)
        {
            StartRecording();
            return;
        }

        _state = State.CountingDown;
        LeaveSelection();
        ShowControlBar(
            LocalizationService.Translate("Get ready"),
            [
                new CaptureBarButton("record", "Start now", "Enter", Primary: true, StartRecording),
                CancelRecordingButton
            ],
            indicator: null);

        int left = CountdownSeconds;
        _countdown = new RecordingCountdownForm(ScreenSelection, left);
        _countdown.Show(this);
        _countdownTimer = new System.Windows.Forms.Timer { Interval = 1000 };
        _countdownTimer.Tick += (_, _) =>
        {
            if (--left > 0)
                _countdown?.SetSeconds(left);
            else
                StartRecording();
        };
        _countdownTimer.Start();
    }

    /// <summary>From here on the screen shows what is on it now, instead of the picture the area was chosen on.</summary>
    private void LeaveSelection()
    {
        if (_leftSelection)
            return;

        _leftSelection = true;
        _windowSnapshotCts.Cancel();
        WindowDetector.ClearSnapshot();
        _magHelper?.Close();
        _selectionAdorner?.Close();
        _selectionAdorner?.Dispose();
        _selectionAdorner = null;
        Cursor = Cursors.Default;
        TransitionToRecordingSurface(ScreenSelection);
    }

    private bool _leftSelection;

    private void EndCountdown()
    {
        _countdownTimer?.Dispose();
        _countdownTimer = null;
        _countdown?.Dispose();
        _countdown = null;
    }
}
