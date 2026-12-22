using System.Drawing;
using System.Windows.Forms;

namespace OddSnap.Capture;

/// <summary>
/// Turning the mouse wheel while a window is outlined steps into it: first a pane of the window, then what is
/// in that pane, down to a single button or picture. Turning it back steps out again.
/// </summary>
public sealed partial class RegionOverlayForm
{
    /// <summary>How many steps inside the outlined window the outline is. 0 is the whole window.</summary>
    private int _partSteps;
    /// <summary>The parts around <see cref="_partsAt"/>, the largest first, in the overlay's own pixels.</summary>
    private List<Rectangle> _parts = [];
    private Rectangle _partsWindow;
    private Point _partsAt;
    private bool _partsKnown;
    private bool _readingParts;

    /// <summary>The window, or the part of it that was stepped into.</summary>
    private Rectangle PartOrWindow(Rectangle window, Point location)
    {
        if (_partSteps == 0 || window.IsEmpty)
            return window;

        ReadParts(window, location);
        return _partsWindow == window ? WindowParts.PartAt(_parts, _partSteps, location, window) : window;
    }

    /// <summary>Steps into the outlined window or back out of it.</summary>
    /// <returns>False when the wheel has nothing to do with windows right now.</returns>
    private bool StepThroughParts(int wheelDelta, Point location)
    {
        if (IsEditor || _isSelecting || !_autoDetectActive || IsPointInOverlayUi(location) || _windowDetectionMode == Models.WindowDetectionMode.Off ||
            _mode is not (Models.CaptureMode.Rectangle or Models.CaptureMode.Ocr or Models.CaptureMode.Scan or Models.CaptureMode.Sticker))
            return false;

        // Away from you is further in, like zooming in.
        int steps = _partSteps + (wheelDelta > 0 ? 1 : -1);
        // No further in than there are parts, once they are known.
        if (_partsKnown && _partsAt == location)
            steps = Math.Min(steps, _parts.Count);
        _partSteps = Math.Max(0, steps);
        UpdateAutoDetectRect(location);
        return true;
    }

    /// <summary>Asks the program of the window what is at the pointer. That can take a moment, so it happens next to the overlay.</summary>
    private void ReadParts(Rectangle window, Point location)
    {
        if (_readingParts || (_partsKnown && _partsWindow == window && _partsAt == location))
            return;

        _readingParts = true;
        var bounds = _virtualBounds;
        _ = Task.Run(() =>
        {
            using var pixels = new Native.PerMonitorDpiScope();
            var parts = new List<Rectangle>();
            try
            {
                var handle = WindowDetector.FindWindow(window, bounds);
                if (handle != IntPtr.Zero)
                {
                    var onScreen = new Rectangle(window.X + bounds.X, window.Y + bounds.Y, window.Width, window.Height);
                    parts = WindowParts.Around(handle, new Point(location.X + bounds.X, location.Y + bounds.Y), onScreen)
                        .ConvertAll(part => new Rectangle(part.X - bounds.X, part.Y - bounds.Y, part.Width, part.Height));
                }
            }
            catch (Exception ex)
            {
                Services.AppDiagnostics.LogWarning("capture.window-parts", ex.Message, ex);
            }

            try
            {
                if (!IsDisposed && IsHandleCreated)
                    BeginInvoke(() => PartsRead(window, location, parts));
            }
            catch (Exception ex) when (ex is ObjectDisposedException or InvalidOperationException)
            {
                // The overlay closed meanwhile.
            }
        });
    }

    private void PartsRead(Rectangle window, Point location, List<Rectangle> parts)
    {
        _readingParts = false;
        if (IsDisposed || _partSteps == 0)
            return;

        (_parts, _partsWindow, _partsAt, _partsKnown) = (parts, window, location, true);
        _partSteps = Math.Min(_partSteps, Math.Max(1, parts.Count));
        // The pointer may be somewhere else by now: this outlines what is known and asks again for there.
        if (!_isSelecting && _autoDetectActive)
            UpdateAutoDetectRect(PointToClient(Cursor.Position));
    }
}
