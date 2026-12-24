using System.Diagnostics;

namespace OddSnap.Helpers;

/// <summary>The folder of a file, with the file selected.</summary>
internal static class FileLocation
{
    public static void Show(string path)
    {
        using var _ = Process.Start(new ProcessStartInfo("explorer.exe", $"/select,\"{path}\"") { UseShellExecute = true });
    }
}
