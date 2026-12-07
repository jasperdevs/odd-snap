using System.Text.RegularExpressions;

namespace OddSnap.Services;

/// <summary>Installs and updates programs through winget, which ships with Windows and checks every download.</summary>
internal static partial class WingetPackages
{
    private static readonly string[] Quiet =
        ["--silent", "--accept-package-agreements", "--accept-source-agreements", "--disable-interactivity"];

    /// <summary>Installs into the user's own folder, so no administrator prompt is needed.</summary>
    internal static IReadOnlyList<string> InstallArguments(string packageId, string? installerArguments = null) =>
    [
        "install", "--id", packageId, "--exact", "--source", "winget", "--scope", "user", .. Quiet,
        .. installerArguments is null ? Array.Empty<string>() : ["--custom", installerArguments]
    ];

    internal static IReadOnlyList<string> UpdateArguments(string packageId) =>
        ["upgrade", "--id", packageId, "--exact", "--source", "winget", .. Quiet];

    internal static Task<ProcessRunResult> RunAsync(IReadOnlyList<string> arguments, CancellationToken cancellationToken)
        => ProcessRunner.RunAsync("winget", arguments, cancellationToken);

    /// <param name="report">How far it is, on any thread.</param>
    internal static async Task<ProcessRunResult> RunAsync(string packageId, IReadOnlyList<string> arguments, Action<InstallProgress> report, CancellationToken cancellationToken)
    {
        using var done = new CancellationTokenSource();
        var watching = WingetProgress.WatchAsync(packageId, report, done.Token);
        try
        {
            return await RunAsync(arguments, cancellationToken).ConfigureAwait(false);
        }
        finally
        {
            await done.CancelAsync().ConfigureAwait(false);
            await watching.ConfigureAwait(false);
        }
    }

    /// <summary>The newer version of an installed package, or null when there is none.</summary>
    /// <exception cref="InvalidOperationException">winget could not tell, which is not the same as none.</exception>
    public static async Task<string?> FindUpdateAsync(string packageId, CancellationToken cancellationToken)
    {
        var result = await RunAsync(
            ["list", "--id", packageId, "--exact", "--upgrade-available", "--source", "winget", "--accept-source-agreements", "--disable-interactivity"],
            cancellationToken).ConfigureAwait(false);
        return ParseAvailableVersion(OutputOf(result), packageId);
    }

    /// <summary>The newest version there is, whether it is installed or not.</summary>
    public static async Task<string?> FindNewestAsync(string packageId, CancellationToken cancellationToken)
    {
        var result = await RunAsync(
            ["search", "--id", packageId, "--exact", "--source", "winget", "--accept-source-agreements", "--disable-interactivity"],
            cancellationToken).ConfigureAwait(false);
        return ParseVersion(OutputOf(result), packageId);
    }

    private static string OutputOf(ProcessRunResult result)
        => result.ExitCode == 0 ? result.StdOut : throw new InvalidOperationException($"winget exit={result.ExitCode} {result.StdErr} {result.StdOut}".Trim());

    internal static string? ParseVersion(string output, string packageId)
        => output.Split(['\r', '\n'], StringSplitOptions.RemoveEmptyEntries)
            .Select(line => line.Split(' ', StringSplitOptions.RemoveEmptyEntries))
            .Select(columns => columns.SkipWhile(column => !column.Equals(packageId, StringComparison.OrdinalIgnoreCase)).ElementAtOrDefault(1))
            .FirstOrDefault(version => version is not null);

    /// <summary>Reads the row of the package. The headings are in the language of Windows, the row is not.</summary>
    internal static string? ParseAvailableVersion(string output, string packageId)
    {
        foreach (var line in output.Split(['\r', '\n'], StringSplitOptions.RemoveEmptyEntries))
        {
            var columns = line.Split(' ', StringSplitOptions.RemoveEmptyEntries);
            int id = Array.FindIndex(columns, column => column.Equals(packageId, StringComparison.OrdinalIgnoreCase));
            if (id < 0)
                continue;

            // An installed version can be shown as "< 1.2".
            int installed = id + 1 < columns.Length && columns[id + 1] is "<" or ">" ? id + 2 : id + 1;
            return installed + 1 < columns.Length ? columns[installed + 1] : null;
        }

        return null;
    }

    /// <summary>The package a file belongs to, when winget unpacked it itself.</summary>
    internal static string? PackageIdFromPath(string path)
    {
        var match = PackageFolder().Match(path);
        return match.Success ? match.Groups["id"].Value : null;
    }

    [GeneratedRegex(@"\\WinGet\\Packages\\(?<id>[^\\]+)_Microsoft\.Winget\.Source_[^\\]+\\", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant)]
    private static partial Regex PackageFolder();
}
