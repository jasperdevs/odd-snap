using System.Windows.Interop;
using OddSnap.Native;
using OddSnap.Services;
using TextBox = System.Windows.Controls.TextBox;

namespace OddSnap.UI;

internal static class WindowsShortcutRecording
{
    /// <summary>
    /// Lets a box that records a shortcut get the ones Windows uses itself, such as Win+Shift+S, for as long as
    /// it has the keyboard. Without this, pressing them there opens what Windows has them for.
    /// </summary>
    public static void Attach(TextBox box)
    {
        WindowsShortcutHook? hook = null;

        void Stop()
        {
            hook?.Dispose();
            hook = null;
        }

        box.GotKeyboardFocus += (_, _) =>
        {
            Stop();
            if (System.Windows.PresentationSource.FromVisual(box) is not HwndSource { Handle: var window } || window == IntPtr.Zero)
                return;

            hook = WindowsShortcutHook.Install((_, key) =>
            {
                // The box reads it like any other key; the modifiers were not held back.
                User32.PostMessage(window, User32.WM_KEYDOWN, (IntPtr)key, 1);
                User32.PressKey(User32.VK_UNASSIGNED); // or letting go of the Windows key opens Start
                return true;
            });
        };
        box.LostKeyboardFocus += (_, _) => Stop();
        box.Unloaded += (_, _) => Stop();
    }
}
