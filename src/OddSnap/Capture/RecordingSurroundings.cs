using System.Drawing;
using System.Windows.Forms;
using OddSnap.Native;

namespace OddSnap.Capture;

/// <summary>
/// Darkens the screen around what is being recorded or scrolled. It is made of panes beside the area, never one across it:
/// on some systems a pane over the area leaves the recording blank. Clicks go through them, and captures do not show them.
/// </summary>
internal sealed class RecordingSurroundings : IDisposable
{
    private readonly Pane[] _panes;

    /// <param name="below">The window to stay under, so the panes never cover the controls. Zero for the top.</param>
    public RecordingSurroundings(Rectangle area, IntPtr below)
    {
        _panes = PanesAround(area, Screen.AllScreens.Select(screen => screen.Bounds)).Select(bounds => new Pane(bounds)).ToArray();
        foreach (var pane in _panes)
        {
            pane.Show();
            if (below != IntPtr.Zero)
                User32.SetWindowPos(pane.Handle, below, 0, 0, 0, 0, User32.SWP_NOMOVE | User32.SWP_NOSIZE | User32.SWP_NOACTIVATE);
        }
    }

    /// <summary>Other monitors stay as they are, because people keep working there.</summary>
    internal static IEnumerable<Rectangle> PanesAround(Rectangle area, IEnumerable<Rectangle> screens) =>
        screens.Where(screen => screen.IntersectsWith(area)).SelectMany(screen => SelectionFrameRenderer.Around(area, screen));

    public void Dispose()
    {
        foreach (var pane in _panes)
            pane.Dispose();
    }

    private sealed class Pane : ScreenPixelForm
    {
        public Pane(Rectangle bounds)
        {
            FormBorderStyle = FormBorderStyle.None;
            ShowInTaskbar = false;
            TopMost = true;
            StartPosition = FormStartPosition.Manual;
            BackColor = Color.Black;
            Opacity = SelectionFrameRenderer.DimAlpha / 255d;
            Bounds = bounds;
        }

        protected override CreateParams CreateParams
        {
            get
            {
                var cp = base.CreateParams;
                cp.ExStyle |= User32.WS_EX_TOOLWINDOW | User32.WS_EX_NOACTIVATE | User32.WS_EX_LAYERED | User32.WS_EX_TRANSPARENT;
                return cp;
            }
        }

        protected override bool ShowWithoutActivation => true;

        protected override void OnHandleCreated(EventArgs e)
        {
            base.OnHandleCreated(e);
            CaptureWindowExclusion.Apply(this);
            WindowDetector.RegisterIgnoredWindow(Handle);
        }

        protected override void Dispose(bool disposing)
        {
            if (disposing && IsHandleCreated)
            {
                CaptureWindowExclusion.Unregister(Handle);
                WindowDetector.UnregisterIgnoredWindow(Handle);
            }

            base.Dispose(disposing);
        }
    }
}
