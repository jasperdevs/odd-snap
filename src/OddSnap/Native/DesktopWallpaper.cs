using System.Runtime.InteropServices;

namespace OddSnap.Native;

internal static class DesktopWallpaper
{
    private const uint GetDesktopWallpaper = 0x73;

    /// <summary>The picture behind the desktop, or null for a plain color.</summary>
    public static string? GetPath()
    {
        var path = new char[520];
        return SystemParametersInfo(GetDesktopWallpaper, (uint)path.Length, path, 0) && path[0] != 0
            ? new string(path, 0, Array.IndexOf(path, '\0'))
            : null;
    }

    /// <summary>Whether it can be read without the system asking the user first.</summary>
    public static bool CanRead => System.IO.File.Exists(GetPath());

    [DllImport("user32.dll", CharSet = CharSet.Unicode, EntryPoint = "SystemParametersInfoW")]
    private static extern bool SystemParametersInfo(uint action, uint size, [Out] char[] value, uint flags);
}
