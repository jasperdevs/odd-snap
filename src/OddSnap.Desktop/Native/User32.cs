using System.Windows.Forms;
using OddSnap.Toolkit;

namespace OddSnap.Native;

/// <summary>The names that the shared capture windows use from Windows, done by the desktop that runs here.</summary>
internal static class User32
{
    public const uint MOD_ALT = 0x0001, MOD_CONTROL = 0x0002, MOD_SHIFT = 0x0004, MOD_WIN = 0x0008;
    public const uint VK_SNAPSHOT = 0x2C, VK_PAUSE = 0x13, VK_SCROLL = 0x91, VK_ESCAPE = 0x1B;
    public const int VK_SHIFT = 0x10, VK_CONTROL = 0x11, VK_MENU = 0x12, VK_LWIN = 0x5B, VK_RWIN = 0x5C;
    public const int SW_HIDE = 0, SW_SHOWNOACTIVATE = 4;
    public const int WS_EX_TOOLWINDOW = 0x80, WS_EX_LAYERED = 0x80000, WS_EX_TRANSPARENT = 0x20, WS_EX_NOACTIVATE = 0x08000000, WS_EX_TOPMOST = 0x8;
    public const uint SWP_NOSIZE = 0x1, SWP_NOMOVE = 0x2, SWP_NOZORDER = 0x4, SWP_NOACTIVATE = 0x10, SWP_FRAMECHANGED = 0x20, SWP_SHOWWINDOW = 0x40;
    public static readonly IntPtr HWND_TOPMOST = -1;

    public struct POINT(int x, int y)
    {
        public int X = x, Y = y;
    }

    public struct RECT
    {
        public int Left, Top, Right, Bottom;
        public readonly Rectangle ToRectangle() => Rectangle.FromLTRB(Left, Top, Right, Bottom);
    }

    /// <summary>A pen reports every point it was at, also through Avalonia, but not that it is one.</summary>
    public static bool IsPenInput() => false;

    public static bool GetCursorPos(out POINT point)
    {
        var at = Desktop.Current.PointerPosition;
        point = new POINT(at.X, at.Y);
        return true;
    }

    public static short GetAsyncKeyState(int key) => Desktop.Current.IsKeyDown((uint)key) ? short.MinValue : (short)0;
    public static short GetKeyState(int key) => GetAsyncKeyState(key);
    public static bool CanScrollWheel => Desktop.Current.CanScrollWheel;

    public static void ScrollWheel(int amount, bool sideways = false) => Desktop.Current.ScrollWheel(amount, sideways);
    public static IntPtr GetForegroundWindow() => Desktop.Current.ActiveWindow;
    public static IntPtr GetActiveWindow() => OwnWindows.ActiveHandle;
    public static bool EnableWindow(IntPtr window, bool enabled)
    {
        OwnWindows.SetEnabled(window, enabled);
        return true;
    }

    public static uint GetWindowThreadProcessId(IntPtr window, out uint process)
    {
        process = (uint)(OwnWindows.Has(window) ? Environment.ProcessId : Desktop.Current.GetWindows().FirstOrDefault(other => other.Handle == window)?.ProcessId ?? 0);
        return process;
    }

    public static bool IsIconic(IntPtr window) => OwnWindows.IsMinimized(window);

    public static bool GetWindowRect(IntPtr window, out RECT rect)
    {
        if ((OwnWindows.BoundsOf(window) ?? Desktop.Current.GetWindows().FirstOrDefault(other => other.Handle == window)?.Bounds) is not { } bounds)
        {
            rect = default;
            return false;
        }

        rect = new RECT { Left = bounds.Left, Top = bounds.Top, Right = bounds.Right, Bottom = bounds.Bottom };
        return true;
    }

    public static bool SetForegroundWindow(IntPtr window)
    {
        if (!OwnWindows.Activate(window))
            Desktop.Current.Activate(window);
        return true;
    }

    public static bool SetWindowPos(IntPtr window, IntPtr after, int x, int y, int width, int height, uint flags)
    {
        if (Form.FromHandle(window) is not { } form)
            return (flags & SWP_NOMOVE) != 0 || OwnWindows.Move(window, x, y);
        if ((flags & SWP_SHOWWINDOW) != 0)
            form.Show();
        if (after == HWND_TOPMOST)
            form.TopMost = true;
        else if (after != IntPtr.Zero && (flags & SWP_NOZORDER) == 0)
            Toolkit.Desktop.Current.SetBelow(window, after);
        return true;
    }

    public static bool ShowWindow(IntPtr window, int command)
    {
        if (Form.FromHandle(window) is not { } form)
            return false;
        bool wasVisible = form.Visible;
        if (command == SW_HIDE)
            form.Hide();
        else
            form.Show();
        return wasVisible;
    }
}
