using System.IO;
using Microsoft.VisualBasic.FileIO;

namespace OddSnap.Services;

/// <summary>Throws a recording away. It can still be taken out of the Recycle Bin.</summary>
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
