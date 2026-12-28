using System.Collections.Concurrent;
using System.IO;
using System.IO.Enumeration;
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

    private const int ManyInOneFolder = 8;
    private const int OthersPerCapture = 8;

    // Folders with too many other files, and how many captures they had. Windows needs a while for even the first
    // name in a very large one, so that is not tried every time.
    private static readonly ConcurrentDictionary<string, int> Crowded = new(StringComparer.Ordinal);

    // Those seen in the list of their folder, which says nothing about the ones that are not in here.
    private readonly Dictionary<string, (long Length, long Written)> _listed = new(StringComparer.Ordinal);

    /// <param name="paths">
    /// The captures it will be asked about. A folder with many of them is listed once, which takes a fraction of the
    /// time of asking about every file.
    /// </param>
    public CaptureFiles(IEnumerable<string> paths)
    {
        // On Linux and macOS asking is the fast way: listing took twice as long on a Mac.
        if (!OperatingSystem.IsWindows())
            return;

        foreach (var folder in paths.GroupBy(path => Path.GetDirectoryName(path) ?? "", StringComparer.Ordinal))
        {
            int count = folder.Count();
            if (count < ManyInOneFolder || count <= Crowded.GetValueOrDefault(folder.Key) * 2)
                continue;

            // Windows drops a dot or space at the end, so another folder would be listed.
            if (Path.IsPathFullyQualified(folder.Key) && folder.Key[^1] is not ('.' or ' ') && IsConnected(folder.Key))
                List(folder.Key, folder);
        }
    }

    private void List(string folder, IEnumerable<string> paths)
    {
        // Only the same spelling counts: whether another one is the same file depends on the system and the folder.
        var captures = new Dictionary<string, string>(StringComparer.Ordinal);
        foreach (var path in paths)
            captures.TryAdd(Path.GetFileName(path), path);
        var byName = captures.GetAlternateLookup<ReadOnlySpan<char>>();

        try
        {
            int left = captures.Count, others = captures.Count * OthersPerCapture;
            foreach (var (path, length, written) in new FileSystemEnumerable<(string? Path, long Length, long Written)>(
                folder,
                (ref FileSystemEntry entry) => byName.TryGetValue(entry.FileName, out var path) && !entry.IsDirectory
                    ? (path, entry.Length, entry.LastWriteTimeUtc.UtcTicks)
                    : default,
                new EnumerationOptions { AttributesToSkip = 0 })) // hidden files count as well
            {
                if (path is not null)
                    _listed[path] = (length, written);

                // Among very many other files, asking about each capture is faster.
                if (path is null && --others < 0)
                {
                    Crowded[folder] = captures.Count;
                    break;
                }

                if (path is not null && --left == 0)
                    break;
            }
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or ArgumentException)
        {
            // The rest is asked about one by one, unless the drive is gone by now.
            _connected.Remove(RootOf(folder));
        }
    }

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

    /// <summary>
    /// The size and date of the file, or null when it is not there. For a file with a second name (a hard link) that was
    /// changed under the other one, these can be the ones from before.
    /// </summary>
    public (long Length, long Written)? Find(string path)
    {
        if (_listed.TryGetValue(path, out var listed))
            return listed;

        return IsConnected(path) && new FileInfo(path) is { Exists: true } file ? (file.Length, file.LastWriteTimeUtc.Ticks) : null;
    }

    public bool Exists(string path) => _listed.ContainsKey(path) || !_disconnected.Contains(RootOf(path)) && File.Exists(path);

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
