using System.Drawing;
using System.Drawing.Drawing2D;
using System.Windows.Forms;
using OddSnap.Capture;

namespace OddSnap.Helpers;

public sealed class WindowsToolTip : ScreenPixelForm
{
    // WinUI ToolTip: 12px text, 9,6,9,8 padding, 320 max width, 4px corners.
    private static int MaxWidth => UiChrome.ScaleInt(320);
    private static int PadX => UiChrome.ScaleInt(8);
    private static int PadY => UiChrome.ScaleInt(6);
    private static bool WindowsRoundsCorners => OddSnap.Native.Dwm.IsWindows11;
    private static Font _font => UiChrome.SharedFont(UiChrome.SmallText);
    // Like Windows: a short delay for the first tooltip, none when moving between neighbors.
    private readonly System.Windows.Forms.Timer _showTimer = new() { Interval = UiChrome.ToolTipDelay };
    private IWin32Window? _pendingOwner;
    private string _text = "";

    public WindowsToolTip()
    {
        FormBorderStyle = FormBorderStyle.None;
        ShowInTaskbar = false;
        StartPosition = FormStartPosition.Manual;
        DoubleBuffered = true;
        BackColor = UiChrome.SurfaceTooltip;
        ForeColor = UiChrome.SurfaceTextPrimary;
        _showTimer.Tick += (_, _) =>
        {
            _showTimer.Stop();
            if (!IsDisposed && !Visible && _pendingOwner is not Control { IsDisposed: true })
                ShowPainted(() => Show(_pendingOwner));
        };
    }

    /// <summary>A window is on screen before it is painted, which is a flash of white or of the last text. So it is kept back until then.</summary>
    private void ShowPainted(Action change)
    {
        bool cloaked = OddSnap.Native.Dwm.TrySetCloak(Handle, true);
        try
        {
            change();
            Invalidate();
            Update();
        }
        finally
        {
            if (cloaked)
                OddSnap.Native.Dwm.TrySetCloak(Handle, false);
        }
    }

    public new void Hide()
    {
        _showTimer.Stop();
        base.Hide();
    }

    protected override bool ShowWithoutActivation => true;

    protected override bool StaysOnTop => true;

    protected override CreateParams CreateParams
    {
        get
        {
            var cp = base.CreateParams;
            cp.ExStyle |= 0x80;       // WS_EX_TOOLWINDOW
            cp.ExStyle |= 0x08000000; // WS_EX_NOACTIVATE
            return cp;
        }
    }

    protected override void OnHandleCreated(EventArgs e)
    {
        base.OnHandleCreated(e);
        OddSnap.Native.Dwm.TrySetWindowCornerPreference(Handle, OddSnap.Native.Dwm.DWMWCP_ROUNDSMALL);
        OddSnap.Native.Dwm.TryRemoveOutline(Handle);
        CaptureWindowExclusion.Apply(this);
    }

    public void ShowNear(IWin32Window owner, string text, Rectangle anchorScreenBounds, bool above)
    {
        if (string.IsNullOrWhiteSpace(text))
        {
            Hide();
            return;
        }

        Theme.Refresh();
        _text = text;
        BackColor = UiChrome.SurfaceTooltip;
        ForeColor = UiChrome.SurfaceTextPrimary;

        var preferred = TextRenderer.MeasureText(
            text,
            _font,
            new Size(MaxWidth - PadX * 2, 0),
            TextFormatFlags.NoPadding | TextFormatFlags.WordBreak);
        int width = Math.Min(MaxWidth, Math.Max(1, preferred.Width + PadX * 2));
        int height = Math.Max(1, preferred.Height + PadY * 2);

        int x = anchorScreenBounds.Left + (anchorScreenBounds.Width - width) / 2;
        int y = above
            ? anchorScreenBounds.Top - height - 8
            : anchorScreenBounds.Bottom + 8;

        var screen = Screen.FromRectangle(anchorScreenBounds).WorkingArea;
        x = Math.Clamp(x, screen.Left + 4, Math.Max(screen.Left + 4, screen.Right - width - 4));
        y = Math.Clamp(y, screen.Top + 4, Math.Max(screen.Top + 4, screen.Bottom - height - 4));

        var bounds = new Rectangle(x, y, width, height);
        if (Visible)
            ShowPainted(() => Bounds = bounds);
        else
            Bounds = bounds;
        if (!WindowsRoundsCorners && Theme.Contrast is not null)
        {
            Region?.Dispose();
            using var path = WindowsDockRenderer.RoundedRect(new RectangleF(0, 0, width, height), UiChrome.ScaledControlRadius);
            Region = new Region(path);
        }

        OddSnap.Native.Dwm.TrySetImmersiveDarkMode(Handle, UiChrome.IsDark);
        if (!Visible)
        {
            _pendingOwner = owner;
            _showTimer.Stop();
            _showTimer.Start();
        }
    }

    protected override void WndProc(ref Message m)
    {
        const int WM_NCHITTEST = 0x0084, HTTRANSPARENT = -1;
        if (m.Msg == WM_NCHITTEST)
        {
            m.Result = HTTRANSPARENT; // next to a button it can lie on the next one, which must still notice the pointer
            return;
        }

        base.WndProc(ref m);
    }

    protected override void OnPaint(PaintEventArgs e)
    {
        var g = e.Graphics;
        g.Clear(UiChrome.SurfaceTooltip);
        if (!WindowsRoundsCorners && Theme.Contrast is not null)
        {
            g.SmoothingMode = SmoothingMode.AntiAlias;
            using var path = WindowsDockRenderer.RoundedRect(new RectangleF(0.5f, 0.5f, Width - 1, Height - 1), UiChrome.ScaledControlRadius);
            using var stroke = new Pen(UiChrome.SurfaceStroke);
            g.DrawPath(stroke, path);
        }

        var textRect = new Rectangle(PadX, PadY, Width - PadX * 2, Height - PadY * 2);
        TextRenderer.DrawText(
            g,
            _text,
            _font,
            textRect,
            UiChrome.SurfaceTextPrimary,
            TextFormatFlags.Left | TextFormatFlags.VerticalCenter | TextFormatFlags.NoPadding | TextFormatFlags.WordBreak);
    }

    protected override void Dispose(bool disposing)
    {
        if (disposing)
        {
            if (IsHandleCreated)
                CaptureWindowExclusion.Unregister(Handle);
            _showTimer.Dispose();
            Region?.Dispose();
        }
        base.Dispose(disposing);
    }
}
