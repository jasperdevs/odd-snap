using System.Drawing;
using System.Runtime.InteropServices;
using Microsoft.Win32;

namespace OddSnap.Native;

/// <summary>
/// The mouse pointer as it looks on the screen. Someone can make it larger in Windows, but apps are still handed
/// the small one, so drawing what Windows returns would put a tiny pointer in the picture.
/// </summary>
internal static class ScreenPointer
{
    private const int NormalSize = 32, SM_CXCURSOR = 13;
    private const uint IMAGE_CURSOR = 2, LR_LOADFROMFILE = 0x10;

    /// <summary>The pointers of Windows itself, and what their files are listed under.</summary>
    private static readonly (int Id, string Name)[] SystemPointers =
    [
        (32512, "Arrow"), (32513, "IBeam"), (32514, "Wait"), (32515, "Crosshair"), (32516, "UpArrow"), (32642, "SizeNWSE"), (32643, "SizeNESW"),
        (32644, "SizeWE"), (32645, "SizeNS"), (32646, "SizeAll"), (32648, "No"), (32649, "Hand"), (32650, "AppStarting"), (32651, "Help"),
    ];

    private static readonly object Gate = new();
    private static (IntPtr Pointer, int Size) _loadedFor;
    private static IntPtr _loaded;

    /// <param name="At">Where it points to, on the given part of the screen.</param>
    /// <param name="Scale">How much larger than the normal size it is on the screen.</param>
    internal readonly record struct State(IntPtr Pointer, Point At, double Scale);

    /// <summary>Draws the pointer onto a picture of the given part of the screen.</summary>
    public static void Draw(IntPtr hdc, Rectangle screen)
    {
        if (Observe(screen) is { } now)
            Draw(hdc, now, now.At);
    }

    /// <summary>The pointer as it is now, if it is on this part of the screen.</summary>
    public static State? Observe(Rectangle screen)
    {
        var info = new User32.CURSORINFO { cbSize = Marshal.SizeOf<User32.CURSORINFO>() };
        if (!User32.GetCursorInfo(ref info) || (info.flags & User32.CURSOR_SHOWING) == 0 || info.hCursor == IntPtr.Zero)
            return null;

        var at = new Point(info.ptScreenPos.X, info.ptScreenPos.Y);
        if (!screen.Contains(at))
            return null;

        return new State(info.hCursor, new Point(at.X - screen.X, at.Y - screen.Y), FindName(info.hCursor) is null ? 1 : GetScale(info.ptScreenPos));
    }

    /// <param name="at">Where it points to in the picture.</param>
    public static void Draw(IntPtr hdc, State pointer, Point at)
    {
        lock (Gate)
            Draw(hdc, pointer.Pointer, at, pointer.Scale);
    }

    /// <summary>Everything the pointer can cover. The same one can point from another place at another size.</summary>
    public static Rectangle GetArea(State pointer)
    {
        var small = Measure(pointer.Pointer).Size;
        int reach = (int)Math.Ceiling(Math.Max(small.Width, small.Height) * Math.Max(1, pointer.Scale)) + 1;
        return new Rectangle(pointer.At.X - reach, pointer.At.Y - reach, reach * 2, reach * 2);
    }

    /// <param name="scale">How much larger than the normal size it is on the screen.</param>
    internal static void Draw(IntPtr hdc, IntPtr pointer, Point at, double scale)
    {
        var (small, hotSpot) = Measure(pointer);
        if (small.IsEmpty)
            return;

        var size = scale > 1 ? new Size((int)Math.Round(small.Width * scale), (int)Math.Round(small.Height * scale)) : small;
        if (size != small && LoadLarge(pointer, size.Width) is var large && large != IntPtr.Zero)
        {
            // The file has it at this size too, which is sharper than stretching the small one.
            var (found, tip) = Measure(large);
            if (found == size)
            {
                User32.DrawIconEx(hdc, at.X - tip.X, at.Y - tip.Y, large, size.Width, size.Height, 0, IntPtr.Zero, User32.DI_NORMAL);
                return;
            }
        }

        User32.DrawIconEx(hdc, at.X - hotSpot.X * size.Width / small.Width, at.Y - hotSpot.Y * size.Height / small.Height,
            pointer, size.Width, size.Height, 0, IntPtr.Zero, User32.DI_NORMAL);
    }

    /// <summary>Only the pointers of Windows are made larger. One that an app brings along is shown as it is.</summary>
    private static string? FindName(IntPtr pointer)
    {
        foreach (var (id, name) in SystemPointers)
        {
            if (LoadCursor(IntPtr.Zero, id) == pointer)
                return name;
        }

        return null;
    }

    private static double GetScale(User32.POINT at)
    {
        try
        {
            using var key = Registry.CurrentUser.OpenSubKey(@"Control Panel\Cursors");
            int chosen = key?.GetValue("CursorBaseSize") is int size ? size : NormalSize;
            var monitor = User32.MonitorFromPoint(at, 2 /* MONITOR_DEFAULTTONEAREST */);
            int normal = Shcore.GetDpiForMonitor(monitor, Shcore.MonitorDpiType.EffectiveDpi, out uint dpi, out _) == 0
                ? GetSystemMetricsForDpi(SM_CXCURSOR, dpi)
                : NormalSize;
            // What apps are handed may already be larger, for the main monitor.
            int handed = Math.Max(1, GetSystemMetricsForDpi(SM_CXCURSOR, GetDpiForSystem()));
            return GetScale(chosen, normal, handed);
        }
        catch (Exception ex) when (ex is System.Security.SecurityException or UnauthorizedAccessException or System.IO.IOException)
        {
            return 1;
        }
    }

    internal static double GetScale(int chosen, int normalOnMonitor, int handed) =>
        Math.Clamp(chosen, NormalSize, 256) / (double)NormalSize * normalOnMonitor / handed;

    private static (Size Size, Point HotSpot) Measure(IntPtr pointer)
    {
        if (!User32.GetIconInfo(pointer, out var info))
            return default;
        try
        {
            bool color = info.hbmColor != IntPtr.Zero;
            if (GetObject(color ? info.hbmColor : info.hbmMask, Marshal.SizeOf<BITMAP>(), out var bitmap) == 0)
                return default;
            // Without colors, the mask holds two pictures on top of each other.
            return (new Size(bitmap.Width, color ? bitmap.Height : bitmap.Height / 2), new Point((int)info.xHotspot, (int)info.yHotspot));
        }
        finally
        {
            if (info.hbmMask != IntPtr.Zero)
                Gdi32.DeleteObject(info.hbmMask);
            if (info.hbmColor != IntPtr.Zero)
                Gdi32.DeleteObject(info.hbmColor);
        }
    }

    /// <summary>The same pointer at another size, or nothing for one that is not from Windows. Kept, as a recording asks for every picture.</summary>
    private static IntPtr LoadLarge(IntPtr pointer, int size)
    {
        if (_loadedFor == (pointer, size))
            return _loaded;

        if (_loaded != IntPtr.Zero)
            DestroyCursor(_loaded);
        _loadedFor = (pointer, size);
        _loaded = IntPtr.Zero;
        if (FindName(pointer) is { } name)
        {
            using var key = Registry.CurrentUser.OpenSubKey(@"Control Panel\Cursors");
            if (key?.GetValue(name) is string { Length: > 0 } path)
                _loaded = LoadImage(IntPtr.Zero, Environment.ExpandEnvironmentVariables(path), IMAGE_CURSOR, size, size, LR_LOADFROMFILE);
        }

        return _loaded;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct BITMAP
    {
        public int Type, Width, Height, WidthBytes;
        public short Planes, BitsPixel;
        public IntPtr Bits;
    }

    [DllImport("gdi32.dll", EntryPoint = "GetObjectW")]
    private static extern int GetObject(IntPtr handle, int size, out BITMAP bitmap);

    [DllImport("user32.dll", EntryPoint = "LoadCursorW")]
    private static extern IntPtr LoadCursor(IntPtr instance, nint id);

    [DllImport("user32.dll", CharSet = CharSet.Unicode, EntryPoint = "LoadImageW")]
    private static extern IntPtr LoadImage(IntPtr instance, string name, uint type, int width, int height, uint flags);

    [DllImport("user32.dll")]
    private static extern bool DestroyCursor(IntPtr cursor);

    [DllImport("user32.dll")]
    private static extern int GetSystemMetricsForDpi(int index, uint dpi);

    [DllImport("user32.dll")]
    private static extern uint GetDpiForSystem();
}
