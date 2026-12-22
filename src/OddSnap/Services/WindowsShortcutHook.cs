using System.Runtime.InteropServices;
using System.Windows.Threading;
using OddSnap.Native;

namespace OddSnap.Services;

/// <summary>
/// Receives shortcuts with the Windows key before Windows does, such as Win+Shift+S, which Windows keeps for
/// its own Snipping Tool. Only installed while such a shortcut is in use or being chosen. It has a thread of
/// its own, so typing never waits for the interface.
/// </summary>
internal sealed class WindowsShortcutHook : IDisposable
{
    private readonly Func<uint, uint, bool> _pressed;
    private readonly User32.LowLevelKeyboardProc _proc;
    private Dispatcher? _dispatcher;
    private volatile bool _disposed;

    // Shared: a shortcut that was just chosen is in use at once, while its keys are still down. The new hook
    // must not take their repeats for a press.
    private static readonly HashSet<uint> Held = [];

    /// <param name="pressed">Gets the modifiers and the key, on the hook's thread. True keeps the key from everything else.</param>
    internal WindowsShortcutHook(Func<uint, uint, bool> pressed)
    {
        _pressed = pressed;
        _proc = HookProc;
    }

    /// <summary>Null when Windows does not allow the hook.</summary>
    public static WindowsShortcutHook? Install(Func<uint, uint, bool> pressed)
    {
        var hook = new WindowsShortcutHook(pressed);
        using var ready = new ManualResetEventSlim();
        bool installed = false;
        var thread = new Thread(() =>
        {
            hook._dispatcher = Dispatcher.CurrentDispatcher;
            IntPtr handle = User32.SetWindowsHookEx(User32.WH_KEYBOARD_LL, hook._proc, Kernel32.GetModuleHandle(null), 0);
            installed = handle != IntPtr.Zero;
            ready.Set();
            if (!installed)
                return;

            Dispatcher.Run();
            User32.UnhookWindowsHookEx(handle);
        })
        {
            IsBackground = true,
            Name = "Windows shortcuts",
            Priority = ThreadPriority.AboveNormal
        };
        thread.SetApartmentState(ApartmentState.STA);
        thread.Start();
        ready.Wait();
        return installed ? hook : null;
    }

    private IntPtr HookProc(int code, IntPtr message, IntPtr data)
    {
        if (code >= 0)
        {
            bool down = message == User32.WM_KEYDOWN || message == User32.WM_SYSKEYDOWN;
            if (Takes((uint)Marshal.ReadInt32(data), down, vk => (User32.GetAsyncKeyState(vk) & 0x8000) != 0))
                return 1;
        }

        return User32.CallNextHookEx(IntPtr.Zero, code, message, data);
    }

    /// <summary>True when the key is for OddSnap. Its repeats and its release then are as well.</summary>
    internal bool Takes(uint key, bool down, Func<int, bool> isDown)
    {
        lock (Held)
        {
            if (!down)
                return Held.Remove(key);
            if (Held.Contains(key))
                return true;
        }

        if (_disposed || IsModifier(key) || !(isDown(User32.VK_LWIN) || isDown(User32.VK_RWIN)))
            return false;

        uint modifiers = User32.MOD_WIN
            | (isDown(User32.VK_CONTROL) ? User32.MOD_CONTROL : 0)
            | (isDown(User32.VK_MENU) ? User32.MOD_ALT : 0)
            | (isDown(User32.VK_SHIFT) ? User32.MOD_SHIFT : 0);
        if (!_pressed(modifiers, key))
            return false;

        lock (Held)
            Held.Add(key);
        return true;
    }

    private static bool IsModifier(uint key) =>
        key is 0x10 or 0x11 or 0x12 or User32.VK_LWIN or User32.VK_RWIN or (>= 0xA0 and <= 0xA5);

    /// <summary>Takes no more shortcuts, but stays until the keys are let go: Windows would act on their repeats.</summary>
    public void Dispose()
    {
        if (_disposed)
            return;

        _disposed = true;
        _dispatcher?.BeginInvoke(() =>
        {
            long until = Environment.TickCount64 + 5000;
            var timer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(50) };
            void StopWhenReleased()
            {
                lock (Held)
                {
                    if (Held.Count > 0 && Environment.TickCount64 < until)
                        return;
                }

                timer.Stop();
                _dispatcher.BeginInvokeShutdown(DispatcherPriority.Send);
            }

            timer.Tick += (_, _) => StopWhenReleased();
            timer.Start();
            StopWhenReleased();
        });
    }
}
