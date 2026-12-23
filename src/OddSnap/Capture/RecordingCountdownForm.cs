using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Windows.Forms;
using OddSnap.Helpers;
using OddSnap.Native;

namespace OddSnap.Capture;

/// <summary>The seconds left until recording starts, in the middle of the area. Clicks go through it.</summary>
internal sealed class RecordingCountdownForm : ScreenPixelForm
{
    private int _seconds;

    public RecordingCountdownForm(Rectangle area, int seconds)
    {
        _seconds = seconds;
        FormBorderStyle = FormBorderStyle.None;
        ShowInTaskbar = false;
        StartPosition = FormStartPosition.Manual;
        int side = Math.Clamp(Math.Min(area.Width, area.Height) / 2, UiChrome.ScaleInt(48), UiChrome.ScaleInt(128));
        Bounds = new Rectangle(area.X + (area.Width - side) / 2, area.Y + (area.Height - side) / 2, side, side);
    }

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

    protected override void OnShown(EventArgs e)
    {
        base.OnShown(e);
        UpdateSurface();
    }

    public void SetSeconds(int seconds)
    {
        _seconds = seconds;
        UpdateSurface();
    }

    private void UpdateSurface()
    {
        if (IsDisposed || !IsHandleCreated)
            return;

        using var surface = new Bitmap(Width, Height, PixelFormat.Format32bppPArgb);
        using (var g = Graphics.FromImage(surface))
            Draw(g, new Rectangle(0, 0, Width, Height), _seconds);
        LayeredWindowSurface.Update(Handle, surface, Bounds);
    }

    /// <summary>Dark in every theme, because it has to be readable on whatever is recorded.</summary>
    internal static void Draw(Graphics g, Rectangle bounds, int seconds)
    {
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.PixelOffsetMode = PixelOffsetMode.HighQuality;
        g.FillEllipse(SketchRenderer.GetToolColorBrush(Color.FromArgb(200, 24, 24, 24)), bounds);
        // By its outline: as text it would be centered together with the empty space above and below it.
        using var family = new FontFamily(UiChrome.DefaultFontFamily);
        using var digits = new GraphicsPath();
        digits.AddString(seconds.ToString(System.Globalization.CultureInfo.CurrentCulture), family, (int)FontStyle.Bold, bounds.Height * 0.5f, PointF.Empty, StringFormat.GenericTypographic);
        var size = digits.GetBounds();
        using var center = new Matrix();
        center.Translate(bounds.X + (bounds.Width - size.Width) / 2f - size.X, bounds.Y + (bounds.Height - size.Height) / 2f - size.Y);
        digits.Transform(center);
        g.FillPath(Brushes.White, digits);
    }

    protected override void Dispose(bool disposing)
    {
        if (disposing && IsHandleCreated)
            CaptureWindowExclusion.Unregister(Handle);
        base.Dispose(disposing);
    }
}
