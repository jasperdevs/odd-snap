using System.Runtime.InteropServices;

namespace OddSnap.Native;

internal static class Shell32
{
    private const int NIM_MODIFY = 1;
    private const int NIF_INFO = 0x10;
    private const int NIIF_USER = 4, NIIF_NOSOUND = 0x10, NIIF_RESPECT_QUIET_TIME = 0x80;

    /// <summary>Shows a message at an icon next to the clock.</summary>
    public static bool ShowNotification(IntPtr window, uint icon, string title, string text)
    {
        var data = new NOTIFYICONDATAW
        {
            cbSize = Marshal.SizeOf<NOTIFYICONDATAW>(),
            hWnd = window,
            uID = icon,
            uFlags = NIF_INFO,
            szTip = "",
            szInfoTitle = Shorten(title, 63),
            szInfo = Shorten(text, 255),
            dwInfoFlags = NIIF_USER | NIIF_NOSOUND | NIIF_RESPECT_QUIET_TIME
        };
        return Shell_NotifyIconW(NIM_MODIFY, ref data);

        static string Shorten(string text, int length) => text.Length <= length ? text : text[..length];
    }

    [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
    private static extern bool Shell_NotifyIconW(int message, ref NOTIFYICONDATAW data);

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private struct NOTIFYICONDATAW
    {
        public int cbSize;
        public IntPtr hWnd;
        public uint uID;
        public int uFlags;
        public int uCallbackMessage;
        public IntPtr hIcon;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string szTip;
        public int dwState;
        public int dwStateMask;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 256)] public string szInfo;
        public int uTimeoutOrVersion;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 64)] public string szInfoTitle;
        public int dwInfoFlags;
        public Guid guidItem;
        public IntPtr hBalloonIcon;
    }
}
