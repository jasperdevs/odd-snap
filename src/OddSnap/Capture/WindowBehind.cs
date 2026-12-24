using System.Windows.Forms;
using OddSnap.Native;

namespace OddSnap.Capture;

/// <summary>The window that was in use when a capture or recording started, like a game.</summary>
internal sealed class WindowBehind
{
    private readonly IntPtr _handle = User32.GetForegroundWindow();

    /// <summary>Some fullscreen games put themselves back on top, which hides the overlay while it still takes the input.</summary>
    public void KeepBelow(IntPtr overlay)
    {
        if (_handle == IntPtr.Zero)
            return;

        for (var above = User32.GetWindow(overlay, User32.GW_HWNDPREV);
             above != IntPtr.Zero;
             above = User32.GetWindow(above, User32.GW_HWNDPREV))
        {
            if (above != _handle)
                continue;

            User32.SetWindowPos(overlay, User32.HWND_TOPMOST, 0, 0, 0, 0,
                User32.SWP_NOMOVE | User32.SWP_NOSIZE | User32.SWP_NOACTIVATE);
            return;
        }
    }

    /// <summary>Windows gives it the mouse wherever the overlay is see-through.</summary>
    public void GiveMouseBack(Form overlay) { }

    /// <summary>Back to the game: the keys go to it again, and one that minimized itself for OddSnap returns.</summary>
    public void GiveFocusBack()
    {
        if (_handle == IntPtr.Zero || !User32.IsWindow(_handle) || !User32.IsWindowVisible(_handle) ||
            User32.GetWindowThreadProcessId(_handle, out uint process) == 0 || process == Environment.ProcessId)
            return;

        // Asynchronous, so a game that does not answer cannot hold up the recording.
        if (User32.IsIconic(_handle))
            User32.ShowWindowAsync(_handle, User32.SW_RESTORE);
        User32.SetForegroundWindow(_handle);
    }
}
