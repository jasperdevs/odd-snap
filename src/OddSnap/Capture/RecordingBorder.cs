using System.Drawing.Imaging;
using System.Windows.Forms;
using OddSnap.Helpers;
using OddSnap.Native;

namespace OddSnap.Capture;

/// <summary>
/// The line around what is being recorded or scrolled. It is made of four windows beside the area, never one across it:
/// KDE gives the mouse to the window on top even where that one lets it through, and pictures of the area would have to
/// hide it each time.
/// </summary>
internal sealed class RecordingBorder : IDisposable
{
    private readonly Side[] _sides;

    /// <param name="color">Red while recording, white while collecting scrolling frames.</param>
    public RecordingBorder(Rectangle area, Color color)
    {
        // Whole pixels, so the color stays solid.
        int line = UiChrome.ScaleInt(2);
        var inner = Rectangle.Inflate(area, 1, 1);
        var middle = Rectangle.Inflate(inner, line, line);
        var outer = Rectangle.Inflate(middle, 1, 1);
        _sides = SelectionFrameRenderer.Around(inner, outer).Select(bounds => new Side(bounds, middle, color)).ToArray();
    }

    internal IReadOnlyList<Form> Windows => _sides;

    public void Show(IWin32Window? owner = null)
    {
        foreach (var side in _sides)
        {
            if (!side.Visible)
                side.Show(owner);
            side.Draw();
        }
    }

    public void Dispose()
    {
        foreach (var side in _sides)
            side.Dispose();
    }

    private sealed class Side : ScreenPixelForm
    {
        private readonly Bitmap _surface;

        /// <param name="colored">Everything outside of it is the dark edge.</param>
        public Side(Rectangle bounds, Rectangle colored, Color color)
        {
            FormBorderStyle = FormBorderStyle.None;
            ShowInTaskbar = false;
            StartPosition = FormStartPosition.Manual;
            Bounds = bounds;
            _surface = new Bitmap(bounds.Width, bounds.Height, PixelFormat.Format32bppPArgb);
            using var g = Graphics.FromImage(_surface);
            g.Clear(SelectionFrameRenderer.EdgeColor);
            colored.Intersect(bounds);
            colored.Offset(-bounds.X, -bounds.Y);
            g.CompositingMode = System.Drawing.Drawing2D.CompositingMode.SourceCopy;
            using var brush = new SolidBrush(color);
            g.FillRectangle(brush, colored);

            // Windows makes a new window at least as high as a title bar, but lets it get smaller afterwards.
            CreateHandle();
            Bounds = bounds;
        }

        public void Draw() => LayeredWindowSurface.Update(Handle, _surface, Bounds);

        protected override bool StaysOnTop => true;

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
        }

        protected override void Dispose(bool disposing)
        {
            if (disposing)
            {
                if (IsHandleCreated)
                    CaptureWindowExclusion.Unregister(Handle);
                _surface.Dispose();
            }

            base.Dispose(disposing);
        }
    }
}
