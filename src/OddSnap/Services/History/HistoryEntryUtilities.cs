using System.IO;
using System.Security.Cryptography;
using System.Text;

namespace OddSnap.Services;

/// <summary>What happens to the file of a capture that is cleared from history by its age.</summary>
internal enum ClearedFileAction
{
    Keep,
    Delete,
    Recycle
}

/// <summary>Tells captures that were deleted from those on a drive that is not connected right now.</summary>
internal sealed class CaptureFiles
{
    // Asking an offline network drive about every file on it would take minutes.
    private readonly HashSet<string> _disconnected = new(StringComparer.OrdinalIgnoreCase);

    private readonly HashSet<string> _connected = new(StringComparer.OrdinalIgnoreCase);

    /// <summary>Whether the drive of the file is there. Asks about each drive once.</summary>
    public bool IsConnected(string path)
    {
        var root = RootOf(path);
        if (_disconnected.Contains(root))
            return false;
        if (_connected.Contains(root))
            return true;

        bool connected = root.Length == 0 || Directory.Exists(root);
        (connected ? _connected : _disconnected).Add(root);
        return connected;
    }

    public bool Exists(string path) => !_disconnected.Contains(RootOf(path)) && File.Exists(path);

    public bool IsDeleted(string path)
    {
        if (Exists(path))
            return false;

        var root = RootOf(path);
        if (root.Length == 0)
            return true;
        if (!_disconnected.Contains(root) && Directory.Exists(root))
            return true;

        _disconnected.Add(root);
        return false;
    }

    private static string RootOf(string path) => Path.GetPathRoot(path) ?? "";
}

internal static class HistoryEntryUtilities
{
    /// <summary>
    /// Pictures that were only kept in history go with it. Those saved to a folder belong to the user, who can
    /// ask for them to be moved to the Recycle Bin as well.
    /// </summary>
    public static ClearedFileAction GetClearedFileAction(string path, string historyDirectory, bool recycleSavedFiles)
        => IsPathWithinDirectory(path, historyDirectory) ? ClearedFileAction.Delete
            : recycleSavedFiles ? ClearedFileAction.Recycle
            : ClearedFileAction.Keep;

    public static string GetStablePathKey(string path)
    {
        var normalizedPath = Path.GetFullPath(path).TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar);
        return Convert.ToHexString(SHA1.HashData(Encoding.UTF8.GetBytes(normalizedPath))).ToLowerInvariant();
    }

    public static bool IsSupportedHistoryFile(string path)
    {
        var ext = Path.GetExtension(path).ToLowerInvariant();
        return ext is ".png" or ".jpg" or ".jpeg" or ".bmp" or ".gif" or ".webp" or ".mp4" or ".webm" or ".mkv";
    }

    public static HistoryEntry CloneEntry(HistoryEntry entry)
    {
        return new HistoryEntry
        {
            FileName = entry.FileName,
            FilePath = entry.FilePath,
            CapturedAt = entry.CapturedAt,
            Width = entry.Width,
            Height = entry.Height,
            FileSizeBytes = entry.FileSizeBytes,
            Kind = entry.Kind,
            UploadUrl = entry.UploadUrl,
            UploadProvider = entry.UploadProvider,
            UploadError = entry.UploadError
        };
    }

    public static bool IsSame(HistoryEntry? one, HistoryEntry other)
        => one is not null &&
           (one.FileName, one.FilePath, one.CapturedAt, one.Width, one.Height, one.FileSizeBytes, one.Kind) ==
           (other.FileName, other.FilePath, other.CapturedAt, other.Width, other.Height, other.FileSizeBytes, other.Kind) &&
           (one.UploadUrl, one.UploadProvider, one.UploadError) == (other.UploadUrl, other.UploadProvider, other.UploadError);

    public static HistoryKind GetKindForPath(string path, HistoryKind? fallback = null, params string[] stickerDirs)
    {
        foreach (var stickerDir in stickerDirs)
        {
            if (!string.IsNullOrWhiteSpace(stickerDir) &&
                IsPathWithinDirectory(path, stickerDir))
            {
                return HistoryKind.Sticker;
            }
        }

        if (Path.GetExtension(path).Equals(".gif", StringComparison.OrdinalIgnoreCase))
            return HistoryKind.Gif;

        if (IsVideoPath(path))
            return HistoryKind.Video;

        return fallback ?? HistoryKind.Image;
    }

    internal static bool IsPathWithinDirectory(string path, string directory)
    {
        try
        {
            var relativePath = Path.GetRelativePath(
                Path.GetFullPath(directory),
                Path.GetFullPath(path));

            return !Path.IsPathRooted(relativePath) &&
                   !relativePath.Equals("..", StringComparison.Ordinal) &&
                   !relativePath.StartsWith($"..{Path.DirectorySeparatorChar}", StringComparison.Ordinal) &&
                   !relativePath.StartsWith($"..{Path.AltDirectorySeparatorChar}", StringComparison.Ordinal);
        }
        catch (Exception ex) when (ex is ArgumentException or NotSupportedException or PathTooLongException)
        {
            return false;
        }
    }

    private static bool IsVideoPath(string path)
    {
        var ext = Path.GetExtension(path);
        return ext.Equals(".mp4", StringComparison.OrdinalIgnoreCase) ||
               ext.Equals(".webm", StringComparison.OrdinalIgnoreCase) ||
               ext.Equals(".mkv", StringComparison.OrdinalIgnoreCase);
    }
}
