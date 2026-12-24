using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Text;
using System.Runtime.InteropServices;
using System.Windows.Forms;
using OddSnap.Helpers;
using OddSnap.Models;
using OddSnap.Native;
using OddSnap.Services;

namespace OddSnap.Capture;

public sealed partial class RecordingInputOverlay
{
    private Thread? _thread;
    private User32.LowLevelKeyboardProc? _mouseProc;
    private User32.LowLevelKeyboardProc? _keyboardProc;
    private uint _threadId;

    private partial void StartWatching()
    {
        _mouseProc = OnMouse;
        _keyboardProc = OnKeyboard;
        // Windows waits for a hook on every click and key, so it gets a thread that does nothing else.
        using var ready = new ManualResetEventSlim();
        _thread = new Thread(() => Watch(ready)) { IsBackground = true, Name = "RecordingInput" };
        _thread.SetApartmentState(ApartmentState.STA);
        _thread.Start();
        ready.Wait(TimeSpan.FromSeconds(1));
    }

    private void Watch(ManualResetEventSlim ready)
    {
        using var screenPixels = new Native.PerMonitorDpiScope();
        IntPtr module = Kernel32.GetModuleHandle(null);
        IntPtr mouse = _clicks ? User32.SetWindowsHookEx(User32.WH_MOUSE_LL, _mouseProc!, module, 0) : IntPtr.Zero;
        IntPtr keyboard = _keys is not null ? User32.SetWindowsHookEx(User32.WH_KEYBOARD_LL, _keyboardProc!, module, 0) : IntPtr.Zero;
        if ((_clicks && mouse == IntPtr.Zero) || (_keys is not null && keyboard == IntPtr.Zero))
            AppDiagnostics.LogWarning("recording.input-overlay", $"Could not watch input (error {Marshal.GetLastWin32Error()}).");

        _threadId = GetCurrentThreadId();
        try { ready.Set(); } catch (ObjectDisposedException) { }
        System.Windows.Forms.Application.Run();

        if (mouse != IntPtr.Zero)
            User32.UnhookWindowsHookEx(mouse);
        if (keyboard != IntPtr.Zero)
            User32.UnhookWindowsHookEx(keyboard);
    }

    private IntPtr OnMouse(int code, IntPtr message, IntPtr data)
    {
        if (code >= 0)
        {
            const int leftDown = 0x201, leftUp = 0x202, rightDown = 0x204, rightUp = 0x205, middleDown = 0x207, middleUp = 0x208;
            switch ((int)message)
            {
                case leftDown or rightDown or middleDown:
                    var point = Marshal.PtrToStructure<User32.POINT>(data);
                    // The recording's own Stop and Pause buttons are not part of what is being shown.
                    User32.GetWindowThreadProcessId(User32.WindowFromPoint(point), out uint process);
                    if (process != Environment.ProcessId)
                        AddClick(new Point(point.X, point.Y), (int)message == leftDown);
                    break;
                case leftUp or rightUp or middleUp:
                    ReleaseClicks();
                    break;
            }
        }

        return User32.CallNextHookEx(IntPtr.Zero, code, message, data);
    }

    private IntPtr OnKeyboard(int code, IntPtr message, IntPtr data)
    {
        if (code >= 0 && (message == User32.WM_KEYDOWN || message == User32.WM_SYSKEYDOWN))
        {
            uint key = (uint)Marshal.ReadInt32(data);
            uint scan = (uint)Marshal.ReadInt32(data, 4);
            static bool Down(int vk) => (User32.GetAsyncKeyState(vk) & 0x8000) != 0;
            uint modifiers = (Down(0x11) ? User32.MOD_CONTROL : 0) | (Down(0x12) ? User32.MOD_ALT : 0) |
                (Down(0x10) ? User32.MOD_SHIFT : 0) | (Down(0x5B) || Down(0x5C) ? User32.MOD_WIN : 0);
            AddKey(modifiers, key, _keys == RecordingKeys.All ? TypedText.Get(key, scan, modifiers) : null);
        }

        return User32.CallNextHookEx(IntPtr.Zero, code, message, data);
    }

    private partial void StopWatching()
    {
        if (_thread is null)
            return;

        const uint quit = 0x12;
        PostThreadMessage(_threadId, quit, 0, 0);
        _thread.Join(TimeSpan.FromSeconds(1));
    }

    [DllImport("kernel32.dll")]
    private static extern uint GetCurrentThreadId();
    [DllImport("user32.dll")]
    private static extern bool PostThreadMessage(uint thread, uint message, nint first, nint second);

    /// <summary>The text a key types on the current keyboard.</summary>
    private static class TypedText
    {
        private const uint LeaveKeyboardStateAlone = 1 << 2;

        public static string? Get(uint key, uint scan, uint modifiers)
        {
            var state = new byte[256];
            if ((modifiers & User32.MOD_SHIFT) != 0) state[0x10] = 0x80;
            if ((modifiers & User32.MOD_CONTROL) != 0) state[0x11] = 0x80;
            if ((modifiers & User32.MOD_ALT) != 0) state[0x12] = 0x80;
            if ((User32.GetKeyState(0x14) & 1) != 0) state[0x14] = 1;

            uint thread = User32.GetWindowThreadProcessId(User32.GetForegroundWindow(), out _);
            var buffer = new char[8];
            int length = ToUnicodeEx(key, scan, state, buffer, buffer.Length, LeaveKeyboardStateAlone, GetKeyboardLayout(thread));
            return length > 0 && !char.IsControl(buffer[0]) ? new string(buffer, 0, length) : null;
        }

        [DllImport("user32.dll")]
        private static extern int ToUnicodeEx(uint key, uint scan, byte[] state, [Out] char[] buffer, int size, uint flags, nint layout);
        [DllImport("user32.dll")]
        private static extern nint GetKeyboardLayout(uint thread);
    }
}
