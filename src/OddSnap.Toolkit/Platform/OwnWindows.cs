using System.Drawing;
using System.Windows.Forms;

namespace OddSnap.Toolkit;

/// <summary>The windows of the app itself, by the handles that the system gave them.</summary>
public static class OwnWindows
{
    private static System.Windows.Window? Find(nint handle) => handle == 0 ? null : System.Windows.Application.OpenWindows.Find(window => window.Host?.Handle == handle);

    public static bool Has(nint handle) => Find(handle) is not null || Form.FromHandle(handle) is not null;
    public static Rectangle? BoundsOf(nint handle) => Find(handle)?.Host?.Bounds_ ?? Form.FromHandle(handle)?.Bounds;
    public static bool IsMinimized(nint handle) => Find(handle)?.WindowState == System.Windows.WindowState.Minimized;
    public static nint ActiveHandle => System.Windows.Application.ActiveWindow?.Host?.Handle ?? Form.ActiveForm?.Handle ?? 0;

    public static bool Move(nint handle, int x, int y)
    {
        if (Find(handle)?.Host is not { } host)
            return false;
        host.PutPixels(x, y);
        return true;
    }

    public static bool Activate(nint handle)
    {
        if (Find(handle) is { } window)
            return window.Activate();
        if (Form.FromHandle(handle) is not { } form)
            return false;
        form.Activate();
        return true;
    }

    public static bool IsVisible(nint handle) => (Find(handle)?.HostWindow ?? Form.FromHandle(handle)?.Window) is { IsVisible: true };

    public static void SetEnabled(nint handle, bool enabled)
    {
        if ((Find(handle)?.HostWindow ?? Form.FromHandle(handle)?.Window) is { } window)
            window.IsEnabled = enabled;
    }
}
