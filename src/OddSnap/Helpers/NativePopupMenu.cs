using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using System.Windows.Forms;

namespace OddSnap.Helpers;

/// <summary>
/// A real Win32 popup menu (TrackPopupMenuEx). Windows draws it, so it matches the
/// system's own context menus exactly: rounded corners, Windows 11 spacing and hover,
/// and dark mode when OddSnap is dark.
/// </summary>
internal sealed class NativePopupMenu : IDisposable
{
    private readonly IntPtr _menu = CreatePopupMenu();
    private readonly List<Action> _actions = new();
    private readonly List<IntPtr> _bitmaps = new();

    public void Add(string text, string? shortcut, Bitmap? icon, Action onClick)
    {
        _actions.Add(onClick);
        uint id = (uint)_actions.Count;
        var label = string.IsNullOrEmpty(shortcut) ? text : text + "\t" + shortcut;
        AppendMenuW(_menu, MF_STRING, (UIntPtr)id, label);
        if (icon is null)
            return;

        var hbmp = CreatePremultipliedBitmap(icon);
        if (hbmp == IntPtr.Zero)
            return;
        _bitmaps.Add(hbmp);
        var info = new MENUITEMINFOW { cbSize = (uint)Marshal.SizeOf<MENUITEMINFOW>(), fMask = MIIM_BITMAP, hbmpItem = hbmp };
        SetMenuItemInfoW(_menu, id, false, ref info);
    }

    public void AddSeparator() => AppendMenuW(_menu, MF_SEPARATOR, UIntPtr.Zero, null);

    /// <summary>Shows the menu at the cursor and runs the chosen item's action.</summary>
    public void ShowAtCursor(bool dark)
    {
        ApplyMenuTheme(dark);
        using var owner = new OwnerWindow();
        GetCursorPos(out var pt);
        // Required for tray menus: without a foreground owner the menu won't dismiss on outside clicks.
        SetForegroundWindow(owner.Handle);
        uint cmd = TrackPopupMenuEx(_menu, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY, pt.X, pt.Y, owner.Handle, IntPtr.Zero);
        PostMessageW(owner.Handle, WM_NULL, IntPtr.Zero, IntPtr.Zero);
        if (cmd >= 1 && cmd <= _actions.Count)
            _actions[(int)cmd - 1]();
    }

    public void Dispose()
    {
        DestroyMenu(_menu);
        foreach (var b in _bitmaps)
            DeleteObject(b);
        _bitmaps.Clear();
    }

    // Menus follow the process "preferred app mode" (uxtheme ordinal 135); flush so the change applies now.
    private static void ApplyMenuTheme(bool dark)
    {
        try
        {
            SetPreferredAppMode(dark ? 2 /* ForceDark */ : 3 /* ForceLight */);
            FlushMenuThemes();
        }
        catch (EntryPointNotFoundException)
        {
            // Older Windows without dark menus: Windows' default light menu is still correct.
        }
    }

    // Menu bitmaps must be 32bpp premultiplied-alpha DIBs to blend correctly.
    private static IntPtr CreatePremultipliedBitmap(Bitmap source)
    {
        int w = source.Width, h = source.Height;
        var bmi = new BITMAPINFO { biSize = 40, biWidth = w, biHeight = -h, biPlanes = 1, biBitCount = 32 };
        var hbmp = CreateDIBSection(IntPtr.Zero, ref bmi, 0, out var bits, IntPtr.Zero, 0);
        if (hbmp == IntPtr.Zero)
            return IntPtr.Zero;

        var data = source.LockBits(new Rectangle(0, 0, w, h), ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
        try
        {
            var row = new byte[w * 4];
            for (int y = 0; y < h; y++)
            {
                Marshal.Copy(data.Scan0 + y * data.Stride, row, 0, row.Length);
                for (int i = 0; i < row.Length; i += 4)
                {
                    int a = row[i + 3];
                    row[i] = (byte)(row[i] * a / 255);
                    row[i + 1] = (byte)(row[i + 1] * a / 255);
                    row[i + 2] = (byte)(row[i + 2] * a / 255);
                }
                Marshal.Copy(row, 0, bits + y * w * 4, row.Length);
            }
        }
        finally
        {
            source.UnlockBits(data);
        }
        return hbmp;
    }

    private sealed class OwnerWindow : NativeWindow, IDisposable
    {
        public OwnerWindow() => CreateHandle(new CreateParams());
        public void Dispose() => DestroyHandle();
    }

    private const uint MF_STRING = 0x0000, MF_SEPARATOR = 0x0800;
    private const uint MIIM_BITMAP = 0x0080;
    private const uint TPM_RIGHTBUTTON = 0x0002, TPM_NONOTIFY = 0x0080, TPM_RETURNCMD = 0x0100;
    private const uint WM_NULL = 0x0000;

    [StructLayout(LayoutKind.Sequential)]
    private struct POINT { public int X, Y; }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private struct MENUITEMINFOW
    {
        public uint cbSize, fMask, fType, fState, wID;
        public IntPtr hSubMenu, hbmpChecked, hbmpUnchecked, dwItemData, dwTypeData;
        public uint cch;
        public IntPtr hbmpItem;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct BITMAPINFO
    {
        public int biSize, biWidth, biHeight;
        public short biPlanes, biBitCount;
        public int biCompression, biSizeImage, biXPelsPerMeter, biYPelsPerMeter, biClrUsed, biClrImportant;
        public int bmiColors;
    }

    [DllImport("user32.dll")] private static extern IntPtr CreatePopupMenu();
    [DllImport("user32.dll")] private static extern bool DestroyMenu(IntPtr hMenu);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] private static extern bool AppendMenuW(IntPtr hMenu, uint uFlags, UIntPtr uIDNewItem, string? lpNewItem);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] private static extern bool SetMenuItemInfoW(IntPtr hMenu, uint item, bool fByPosition, ref MENUITEMINFOW lpmii);
    [DllImport("user32.dll")] private static extern uint TrackPopupMenuEx(IntPtr hMenu, uint uFlags, int x, int y, IntPtr hwnd, IntPtr lptpm);
    [DllImport("user32.dll")] private static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")] private static extern bool PostMessageW(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam);
    [DllImport("user32.dll")] private static extern bool GetCursorPos(out POINT lpPoint);
    [DllImport("gdi32.dll")] private static extern IntPtr CreateDIBSection(IntPtr hdc, ref BITMAPINFO pbmi, uint usage, out IntPtr bits, IntPtr hSection, uint offset);
    [DllImport("gdi32.dll")] private static extern bool DeleteObject(IntPtr hObject);
    [DllImport("uxtheme.dll", EntryPoint = "#135")] private static extern int SetPreferredAppMode(int mode);
    [DllImport("uxtheme.dll", EntryPoint = "#136")] private static extern void FlushMenuThemes();
}
