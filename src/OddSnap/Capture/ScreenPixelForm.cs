using System.Windows.Forms;

namespace OddSnap.Capture;

/// <summary>
/// A window placed and drawn in real screen pixels. Windows tells it when it gets onto a monitor with another
/// scaling, and WinForms would then resize it, so an overlay across several monitors would no longer fit them.
/// </summary>
public abstract class ScreenPixelForm : Form
{
    internal const int WM_DPICHANGED = 0x02E0;

    /// <summary>
    /// For the small windows that belong to a capture: above everything, without ever taking the keyboard. TopMost
    /// can't do that. It makes the window active for a moment, even with ShowWithoutActivation, and when the capture
    /// then takes the keyboard back, everything flashes.
    /// </summary>
    protected virtual bool StaysOnTop => false;

    protected override CreateParams CreateParams
    {
        get
        {
            var cp = base.CreateParams;
            if (StaysOnTop)
                cp.ExStyle |= Native.User32.WS_EX_TOPMOST;
            return cp;
        }
    }

    protected override void WndProc(ref Message m)
    {
        if (m.Msg == WM_DPICHANGED)
        {
            m.Result = IntPtr.Zero;
            OnMonitorScaleChanged();
            return;
        }

        base.WndProc(ref m);
    }

    /// <summary>The window is on a monitor with another scaling now. Its size stayed the same.</summary>
    protected virtual void OnMonitorScaleChanged()
    {
    }
}
