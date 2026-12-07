using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using OddSnap.Models;

namespace OddSnap.Capture;

/// <summary>
/// Blackout tool: solid black over anything secret. Nothing under it may reach the result, so the edges are
/// hard, and tools that copy from the screenshot (blur, magnifier) only ever see it already blacked out.
/// </summary>
public sealed partial class RegionOverlayForm
{
    private Bitmap? _redactedScreenshot;
    private Bitmap? _redactedFrom;
    private Rectangle[] _redactedAreas = [];

    /// <summary>The screenshot to copy pixels from: without whatever has been blacked out.</summary>
    private Bitmap GetSafeScreenshot()
    {
        var areas = _undoStack.OfType<BlackoutRect>().Select(blackout => blackout.Rect).ToArray();
        if (areas.Length == 0)
            return _screenshot;

        if (_redactedScreenshot is not null && ReferenceEquals(_redactedFrom, _screenshot) && areas.SequenceEqual(_redactedAreas))
            return _redactedScreenshot;

        DisposeRedactedScreenshot();
        var copy = new Bitmap(_bmpW, _bmpH, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(copy))
        {
            g.CompositingMode = CompositingMode.SourceCopy;
            g.DrawImageUnscaled(_screenshot, 0, 0);
            foreach (var area in areas)
                PaintBlackout(g, area);
        }

        _redactedScreenshot = copy;
        _redactedFrom = _screenshot;
        _redactedAreas = areas;
        return copy;
    }

    /// <summary>Fills every pixel the area touches, whatever the zoom, without soft edges or transparency.</summary>
    internal static void PaintBlackout(Graphics g, Rectangle area)
    {
        if (area.Width <= 0 || area.Height <= 0)
            return;

        PointF[] corners = [new(area.Left, area.Top), new(area.Right, area.Bottom)];
        using (var transform = g.Transform)
            transform.TransformPoints(corners);
        // Tolerance: 100.00001 is still pixel 100.
        var pixels = Rectangle.FromLTRB(
            (int)Math.Floor(corners[0].X + 0.001f), (int)Math.Floor(corners[0].Y + 0.001f),
            (int)Math.Ceiling(corners[1].X - 0.001f), (int)Math.Ceiling(corners[1].Y - 0.001f));

        var state = g.Save();
        try
        {
            g.ResetTransform();
            g.SmoothingMode = SmoothingMode.None;
            g.PixelOffsetMode = PixelOffsetMode.None;
            g.CompositingMode = CompositingMode.SourceCopy;
            g.FillRectangle(Brushes.Black, pixels);
        }
        finally
        {
            g.Restore(state);
        }
    }

    private void DisposeRedactedScreenshot()
    {
        _redactedScreenshot?.Dispose();
        _redactedScreenshot = null;
        _redactedFrom = null;
        _redactedAreas = [];
    }
}
