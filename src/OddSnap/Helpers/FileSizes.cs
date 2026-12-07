using System.Globalization;

namespace OddSnap.Helpers;

/// <summary>File sizes as people choose and read them. A megabyte is a million bytes, like upload limits count.</summary>
internal static class FileSizes
{
    /// <summary>10 is Discord without paying, 25 most email.</summary>
    public static readonly int[] Megabytes = [1, 5, 10, 25, 50, 100, 500];

    public static string Format(long bytes) => bytes >= 1_000_000
        ? string.Format(CultureInfo.CurrentCulture, "{0:0.#} MB", bytes / 1_000_000d)
        : string.Format(CultureInfo.CurrentCulture, "{0:N0} KB", Math.Max(1, bytes / 1000));
}
