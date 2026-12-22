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

/// <summary>Shows mouse clicks and pressed keys in a recording. Only watches while the recording runs.</summary>
public sealed class RecordingInputOverlay : IDisposable
{
    private static readonly TimeSpan ClickDuration = TimeSpan.FromMilliseconds(450);
    private static readonly TimeSpan KeyDuration = TimeSpan.FromMilliseconds(1500);
    private static readonly TimeSpan KeyFade = TimeSpan.FromMilliseconds(250);
    private static readonly Color LeftClick = Color.FromArgb(255, 200, 0);
    private static readonly Color OtherClick = Color.FromArgb(60, 150, 255);

    private readonly bool _clicks;
    private readonly RecordingKeys? _keys;
    private readonly object _gate = new();
    private readonly List<Click> _recentClicks = [];
    private readonly RecordedKeys _pressed;
    private readonly Thread? _thread;
    private readonly User32.LowLevelKeyboardProc _mouseProc;
    private readonly User32.LowLevelKeyboardProc _keyboardProc;
    private uint _threadId;
    private long _lastKey;

    private sealed record Click(Point Position, bool Left, long Time) { public bool Held { get; set; } = true; }

    public RecordingInputOverlay(bool clicks, RecordingKeys? keys, bool watch = true)
    {
        _clicks = clicks;
        _keys = keys;
        _pressed = new RecordedKeys(keys ?? RecordingKeys.Shortcuts);
        _mouseProc = OnMouse;
        _keyboardProc = OnKeyboard;
        if (!watch)
            return;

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
        IntPtr mouse = _clicks ? User32.SetWindowsHookEx(User32.WH_MOUSE_LL, _mouseProc, module, 0) : IntPtr.Zero;
        IntPtr keyboard = _keys is not null ? User32.SetWindowsHookEx(User32.WH_KEYBOARD_LL, _keyboardProc, module, 0) : IntPtr.Zero;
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

    internal void AddClick(Point position, bool left)
    {
        lock (_gate)
        {
            _recentClicks.RemoveAll(click => !click.Held && Stopwatch.GetElapsedTime(click.Time) > ClickDuration);
            _recentClicks.Add(new Click(position, left, Stopwatch.GetTimestamp()));
        }
    }

    internal void ReleaseClicks()
    {
        lock (_gate)
            _recentClicks.ForEach(click => click.Held = false);
    }

    internal void AddKey(uint modifiers, uint key, string? typed)
    {
        lock (_gate)
        {
            bool fresh = Stopwatch.GetElapsedTime(_lastKey) > KeyDuration;
            if (_pressed.Add(modifiers, key, typed, fresh))
                _lastKey = Stopwatch.GetTimestamp();
        }
    }

    /// <summary>Draws what is happening now. <paramref name="region"/> is the recorded part of the desktop.</summary>
    public void Draw(Graphics graphics, Rectangle region)
    {
        Click[] clicks;
        string keys;
        TimeSpan keyAge;
        lock (_gate)
        {
            clicks = _recentClicks.Where(click => click.Held || Stopwatch.GetElapsedTime(click.Time) < ClickDuration).ToArray();
            keys = _pressed.Text;
            keyAge = Stopwatch.GetElapsedTime(_lastKey);
        }

        bool showKeys = keys.Length > 0 && _lastKey != 0 && keyAge < KeyDuration;
        if (clicks.Length == 0 && !showKeys)
            return;

        var state = graphics.Save();
        graphics.SmoothingMode = SmoothingMode.AntiAlias;
        graphics.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;
        // Big enough to read when a large recording is watched in a small player.
        float scale = Math.Clamp(Math.Min(region.Width, region.Height) / 900f, 0.8f, 2.2f);
        foreach (var click in clicks)
            DrawClick(graphics, click, region, scale);
        if (showKeys)
            DrawKeys(graphics, keys, region, scale, (float)Math.Clamp((KeyDuration - keyAge) / KeyFade, 0, 1));
        graphics.Restore(state);
    }

    private static void DrawClick(Graphics graphics, Click click, Rectangle region, float scale)
    {
        var at = click.Held && User32.GetCursorPos(out var cursor) ? new Point(cursor.X, cursor.Y) : click.Position;
        float progress = (float)Math.Clamp(Stopwatch.GetElapsedTime(click.Time) / ClickDuration, 0, 1);
        float eased = 1 - (1 - progress) * (1 - progress);
        float x = at.X - region.X, y = at.Y - region.Y;
        var color = click.Left ? LeftClick : OtherClick;

        if (click.Held)
        {
            float held = 17 * scale;
            using var fill = new SolidBrush(Color.FromArgb(110, color));
            graphics.FillEllipse(fill, x - held, y - held, held * 2, held * 2);
        }

        if (progress < 1)
        {
            float radius = (12 + 22 * eased) * scale;
            using var ring = new Pen(Color.FromArgb((int)(230 * (1 - progress)), color), 4 * scale);
            graphics.DrawEllipse(ring, x - radius, y - radius, radius * 2, radius * 2);
        }
    }

    private static void DrawKeys(Graphics graphics, string keys, Rectangle region, float scale, float opacity)
    {
        using var font = new Font("Segoe UI Semibold", 26 * scale, GraphicsUnit.Pixel);
        using var format = new StringFormat(StringFormat.GenericTypographic) { FormatFlags = StringFormatFlags.NoWrap | StringFormatFlags.MeasureTrailingSpaces };
        var size = graphics.MeasureString(keys, font, PointF.Empty, format);
        float padX = 18 * scale, padY = 9 * scale;
        float width = size.Width + padX * 2, height = size.Height + padY * 2;
        // A narrow recording shrinks the text instead of cutting it off.
        float fit = Math.Min(1, (region.Width - 16) / width);
        graphics.TranslateTransform(region.Width / 2f, region.Height - 28 * scale - height * fit);
        graphics.ScaleTransform(fit, fit);

        using var path = WindowsDockRenderer.RoundedRect(new RectangleF(-width / 2, 0, width, height), 8 * scale);
        using var back = new SolidBrush(Color.FromArgb((int)(225 * opacity), 24, 24, 24));
        using var edge = new Pen(Color.FromArgb((int)(60 * opacity), 255, 255, 255), Math.Max(1, scale));
        using var ink = new SolidBrush(Color.FromArgb((int)(255 * opacity), 255, 255, 255));
        graphics.FillPath(back, path);
        graphics.DrawPath(edge, path);
        graphics.DrawString(keys, font, ink, -size.Width / 2, padY, format);
    }

    public void Dispose()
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

/// <summary>Decides which key presses a recording shows, and how.</summary>
internal sealed class RecordedKeys(RecordingKeys keys)
{
    private const int MaxTyped = 28;
    private string _shown = "";
    private bool _typing;
    private int _times;

    public string Text => _times > 1 ? $"{_shown} ×{_times}" : _shown;

    /// <param name="typed">The text the key types, when everything is shown.</param>
    /// <param name="fresh">Whether the last key is no longer on screen.</param>
    /// <returns>False when this key is not shown.</returns>
    public bool Add(uint modifiers, uint key, string? typed, bool fresh)
    {
        if (key is 0x10 or 0x11 or 0x12 or 0x5B or 0x5C or (>= 0xA0 and <= 0xA5) or 0x14 or 0x90 or 0x91)
            return false; // a modifier or lock key by itself

        // AltGr counts as Ctrl+Alt, but types a character.
        bool shortcut = (modifiers & (User32.MOD_CONTROL | User32.MOD_ALT | User32.MOD_WIN)) != 0 && typed is null;
        bool named = key is 0x08 or 0x09 or 0x0D or 0x1B or (>= 0x21 and <= 0x28) or 0x2C or 0x2D or 0x2E or (>= 0x70 and <= 0x87);
        if (shortcut || named)
        {
            string name = HotkeyFormatter.Format(modifiers, key).Replace("+", " + ");
            _times = !fresh && !_typing && name == _shown ? _times + 1 : 1;
            _shown = name;
            _typing = false;
            return true;
        }

        if (keys != RecordingKeys.All || typed is null)
            return false;

        _shown = fresh || !_typing ? typed : _shown + typed;
        if (_shown.Length > MaxTyped)
            _shown = _shown[^MaxTyped..];
        _typing = true;
        _times = 1;
        return true;
    }
}
