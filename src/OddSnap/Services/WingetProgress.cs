using System.ComponentModel;
using System.IO;
using System.Runtime.InteropServices;

namespace OddSnap.Services;

/// <param name="Downloaded">From 0 to 1, or null when that is not known.</param>
/// <param name="Replacing">The download is done and the program itself is being changed.</param>
internal readonly record struct InstallProgress(double? Downloaded, bool Replacing);

/// <summary>
/// winget only shows its progress in a terminal. Its download is a file that has its full size early on
/// and is filled in from there, so how much of it takes up space on the disk is how far it is.
/// </summary>
internal static partial class WingetProgress
{
    private const long SmallestInstaller = 1_000_000;
    private static readonly TimeSpan Interval = TimeSpan.FromMilliseconds(300);

    private static string Root => Path.Combine(Path.GetTempPath(), "WinGet");

    /// <summary>Reports until cancelled, and only when something changed.</summary>
    public static async Task WatchAsync(string packageId, Action<InstallProgress> report, CancellationToken cancellationToken)
    {
        InstallProgress last = default;
        while (!cancellationToken.IsCancellationRequested)
        {
            var now = Read(Root, packageId);
            if (now != last)
                report(last = now);
            await Task.Delay(Interval, cancellationToken).ConfigureAwait(ConfigureAwaitOptions.SuppressThrowing);
        }
    }

    internal static InstallProgress Read(string root, string packageId)
    {
        try
        {
            if (!Directory.Exists(root))
                return default;

            // One folder for each version that was ever downloaded.
            var folder = new DirectoryInfo(root).EnumerateDirectories(packageId + ".*").MaxBy(directory => directory.LastWriteTimeUtc);
            if (folder is null)
                return default;

            var files = folder.GetFiles();
            if (files.Where(file => file.Extension.Equals(".tmp", StringComparison.OrdinalIgnoreCase)).MaxBy(file => file.LastWriteTimeUtc) is { } download)
                return new InstallProgress(Fraction(download), Replacing: false);

            return new InstallProgress(null, Replacing: files.Any(file => file.Length > SmallestInstaller));
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or Win32Exception)
        {
            return default; // it moved just now
        }
    }

    private static double? Fraction(FileInfo download)
    {
        // A folder lists old sizes for a file that is still being written.
        download.Refresh();
        // Another kind of download just grows, which says nothing about how much is left.
        if (download.Length < SmallestInstaller || !download.Attributes.HasFlag(FileAttributes.SparseFile))
            return null;

        uint low = GetCompressedFileSize(download.FullName, out uint high);
        if (low == uint.MaxValue && Marshal.GetLastPInvokeError() is not 0 and var error)
            throw new Win32Exception(error);

        double fraction = (double)(((ulong)high << 32) | low) / download.Length;
        return Math.Round(Math.Clamp(fraction, 0, 0.99), 2);
    }

    [LibraryImport("kernel32.dll", EntryPoint = "GetCompressedFileSizeW", SetLastError = true, StringMarshalling = StringMarshalling.Utf16)]
    private static partial uint GetCompressedFileSize(string fileName, out uint fileSizeHigh);
}
