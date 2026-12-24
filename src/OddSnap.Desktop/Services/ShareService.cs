namespace OddSnap.Services;

/// <summary>The share menu of a Mac. Linux has none, and the button is not there then.</summary>
internal static class ShareService
{
    public static bool IsSupported => OperatingSystem.IsMacOS();

    /// <param name="monitor">Where the menu opens when there is no window for it, in screen pixels.</param>
    public static void Show(string path, Rectangle monitor) => Platform.Mac.ShareMenu.Show(path);
}
