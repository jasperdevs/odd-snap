using System.Windows.Forms;

namespace OddSnap.Capture;

/// <summary>
/// A window placed and drawn in real screen pixels. Windows tells it when it gets onto a monitor with another
/// scaling, and WinForms would then resize it, so an overlay across several monitors would no longer fit them.
/// </summary>
public abstract class ScreenPixelForm : Form
{
    internal const int WM_DPICHANGED = 0x02E0;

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
