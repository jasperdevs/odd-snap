using System.IO;
using Microsoft.VisualBasic.FileIO;

namespace OddSnap.Services;

/// <summary>Throws files away. They can still be taken out of the Recycle Bin.</summary>
internal static class RecordingDeletion
{
    private static readonly TimeSpan Patience = TimeSpan.FromSeconds(5);

    public static async Task DeleteAsync(string path)
    {
        // The editor that was just closed may still be reading it.
        var giveUp = DateTime.UtcNow + Patience;
        while (File.Exists(path) && IsInUse(path) && DateTime.UtcNow < giveUp)
            await Task.Delay(100).ConfigureAwait(false);

        if (!File.Exists(path))
            return;
        if (IsInUse(path))
            throw new IOException(LocalizationService.Translate("Another app is still using this recording."));

        await Task.Run(() => FileSystem.DeleteFile(path, UIOption.OnlyErrorDialogs, RecycleOption.SendToRecycleBin)).ConfigureAwait(false);
    }

    /// <summary>Only for drives with a Recycle Bin: on others, Windows would delete the files for good.</summary>
    public static void RecycleAll(IEnumerable<string> paths)
    {
        foreach (var path in paths)
        {
            try
            {
                if (File.Exists(path) && HasRecycleBin(path))
                    FileSystem.DeleteFile(path, UIOption.OnlyErrorDialogs, RecycleOption.SendToRecycleBin);
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogWarning("history.recycle", $"Failed to move {Path.GetFileName(path)} to the Recycle Bin: {ex.Message}", ex);
            }
        }
    }

    internal static bool HasRecycleBin(string path)
        => Path.GetPathRoot(path) is { Length: 3 } drive && new DriveInfo(drive).DriveType == DriveType.Fixed;

    private static bool IsInUse(string path)
    {
        try
        {
            using var file = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.None);
            return false;
        }
        catch (IOException)
        {
            return true;
        }
    }
}
