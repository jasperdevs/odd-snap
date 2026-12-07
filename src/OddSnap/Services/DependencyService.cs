using System.ComponentModel;
using System.Diagnostics;
using System.IO;
using System.Text.RegularExpressions;
using OddSnap.Capture;

namespace OddSnap.Services;

/// <param name="PackageId">What winget or the store can update it as, or null when something else installed it.</param>
internal sealed record InstalledDependency(string Version, string? PackageId, bool FromStore = false);

internal enum UpdateState { Unknown, UpToDate, Available }

/// <summary>Finds the programs OddSnap uses but does not come with.</summary>
internal static partial class DependencyService
{
    public static async Task<InstalledDependency?> GetFfmpegAsync(CancellationToken cancellationToken)
    {
        if (VideoRecorder.FindFfmpeg() is not { } path)
            return null;

        var result = await ProcessRunner.RunAsync(path, ["-hide_banner", "-version"], cancellationToken).ConfigureAwait(false);
        return new InstalledDependency(ParseFfmpegVersion(result.StdOut) ?? "?", WingetPackages.PackageIdFromPath(FollowLink(path)));
    }

    /// <summary>Windows can't replace a program while it runs. Video editors and scripts often share this one.</summary>
    public static bool IsFfmpegInUse()
    {
        if (VideoRecorder.FindFfmpeg() is not { } path || Path.GetDirectoryName(FollowLink(path)) is not { } folder)
            return false;

        bool inUse = false;
        foreach (var process in new[] { "ffmpeg", "ffprobe", "ffplay" }.SelectMany(Process.GetProcessesByName))
        {
            using (process)
            {
                try
                {
                    inUse |= folder.Equals(Path.GetDirectoryName(process.MainModule?.FileName), StringComparison.OrdinalIgnoreCase);
                }
                catch (Exception ex) when (ex is Win32Exception or InvalidOperationException)
                {
                    // It just ended, or belongs to an administrator.
                }
            }
        }

        return inUse;
    }

    public static async Task<InstalledDependency?> GetPythonAsync(CancellationToken cancellationToken)
    {
        if (await PythonInstaller.FindAsync(cancellationToken).ConfigureAwait(false) is not { } python)
            return null;

        var result = await PythonRuntimeEnvironment.RunLauncherAsync([python.LauncherArgument, "--version"], cancellationToken).ConfigureAwait(false);
        var version = result.ExitCode == 0 ? result.StdOut.Replace("Python", "").Trim() : python.Version;
        bool fromStore = python.Path.Contains(@"\WindowsApps\", StringComparison.OrdinalIgnoreCase);
        return new InstalledDependency(version, fromStore ? StoreIdOfPython(python.Version) : $"Python.Python.{python.Version}", fromStore);
    }

    /// <summary>The store has an app for each version.</summary>
    internal static string? StoreIdOfPython(string version) => version switch
    {
        "3.12" => "9NCVDN91XZQP",
        "3.13" => "9PNRBTZXMB4Z",
        _ => null
    };

    /// <param name="newestPackage">What to compare with when nothing on this PC can tell.</param>
    public static async Task<UpdateState> CheckAsync(InstalledDependency installed, string newestPackage, CancellationToken cancellationToken)
    {
        try
        {
            if (installed is { FromStore: true, PackageId: { } product })
                return await StoreUpdates.HasUpdateAsync(product, cancellationToken).ConfigureAwait(false) ? UpdateState.Available : UpdateState.UpToDate;
            if (installed is { FromStore: false, PackageId: { } package })
                return await WingetPackages.FindUpdateAsync(package, cancellationToken).ConfigureAwait(false) is null ? UpdateState.UpToDate : UpdateState.Available;

            return Compare(installed.Version, await WingetPackages.FindNewestAsync(newestPackage, cancellationToken).ConfigureAwait(false));
        }
        catch (Exception ex) when (ex is not OperationCanceledException)
        {
            AppDiagnostics.LogWarning("dependencies.check", $"{installed}: {ex.Message}", ex);
            return UpdateState.Unknown;
        }
    }

    internal static UpdateState Compare(string installed, string? newest)
        => !Version.TryParse(installed, out var have) || !Version.TryParse(newest, out var latest) ? UpdateState.Unknown
            : have < latest ? UpdateState.Available
            : UpdateState.UpToDate;

    /// <summary>"8.0.1" out of "ffmpeg version 8.0.1-essentials_build-www.gyan.dev". Builds between releases only have a long name.</summary>
    internal static string? ParseFfmpegVersion(string output)
    {
        var match = FfmpegVersion().Match(output);
        return match.Success ? match.Groups["version"].Value : null;
    }

    private static string FollowLink(string path)
    {
        try
        {
            return File.ResolveLinkTarget(path, returnFinalTarget: true)?.FullName ?? path;
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            return path;
        }
    }

    [GeneratedRegex(@"^ffmpeg version (?:n?(?<version>\d+(?:\.\d+)+)|(?<version>\S+))", RegexOptions.CultureInvariant)]
    private static partial Regex FfmpegVersion();
}
