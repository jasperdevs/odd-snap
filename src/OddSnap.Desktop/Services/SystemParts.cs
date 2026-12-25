using System.Diagnostics;
using System.IO;
using System.Text.RegularExpressions;
using System.Windows.Forms;

namespace OddSnap.Services;

/// <summary>Only Windows shows its own error window when a helper program fails to start.</summary>
internal readonly struct WindowsErrorModeScope : IDisposable
{
    public static WindowsErrorModeScope SuppressSystemDialogs() => default;
    public void Dispose() { }
}

/// <summary>Only Windows has a store that OddSnap is in.</summary>
internal static class PackagedApp
{
    public static bool IsPackaged => false;
    public static string DataDirectory => throw new PlatformNotSupportedException();
    public static bool StartedWithWindows => false;
    public static bool StartsWithWindows() => false;
}

public static class InstallService
{
    public static string GetRunningAppDirectory() => AppContext.BaseDirectory;
    public static string DefaultInstallPath => AppContext.BaseDirectory;

    /// <summary>Everything goes to the places the system has for it, except what a build that is being worked on or tested keeps.</summary>
    public static bool IsInstalled() => !LooksLikeBuildOutputPath(AppContext.BaseDirectory);

    internal static bool LooksLikeBuildOutputPath(string path)
        => path.Replace('\\', '/').TrimEnd('/') + '/' is var folder && (folder.Contains("/bin/Debug/") || folder.Contains("/bin/Release/") || folder.Contains("/obj/"));
}

internal static class StoreUpdates
{
    public static Task<bool> HasUpdateAsync(string productId, CancellationToken cancellationToken) => Task.FromResult(false);
    public static Task UpdateAsync(string productId, Action<InstallProgress> report, CancellationToken cancellationToken) => throw new PlatformNotSupportedException();
}

/// <summary>
/// Installs programs with what the system has for that: Homebrew on a Mac, the package manager of the distribution on
/// Linux. That one asks for the password itself. FFmpeg is downloaded, because most Macs have no Homebrew, and some
/// distributions have no FFmpeg that can make every format.
/// </summary>
internal static class WingetPackages
{
    private sealed record Manager(string Program, string[] Install, string[] Update, string[] Python);

    private static readonly Manager[] Managers =
    [
        new("brew", ["install"], ["upgrade"], ["python@3.13"]),
        new("apt-get", ["install", "-y"], ["install", "-y", "--only-upgrade"], ["python3", "python3-venv"]),
        new("dnf", ["install", "-y"], ["upgrade", "-y"], ["python3"]),
        new("pacman", ["-S", "--noconfirm"], ["-S", "--noconfirm"], ["python"]),
        new("zypper", ["--non-interactive", "install"], ["--non-interactive", "update"], ["python3"]),
    ];

    private static (string Path, Manager Manager)? Find()
    {
        foreach (var manager in Managers)
            if (Programs.Find(manager.Program) is { } path)
                return (path, manager);
        return null;
    }

    internal static IReadOnlyList<string> InstallArguments(string packageId, string? installerArguments = null)
        => Find() is { } found ? [.. found.Manager.Install, .. found.Manager.Python] : [];

    internal static IReadOnlyList<string> UpdateArguments(string packageId)
        => Find() is { } found ? [.. found.Manager.Update, .. found.Manager.Python] : [];

    internal static async Task<ProcessRunResult> RunAsync(string packageId, IReadOnlyList<string> arguments, Action<InstallProgress> report, CancellationToken cancellationToken)
    {
        if (packageId == FfmpegInstaller.PackageId)
        {
            try
            {
                await FfmpegDownload.GetAsync(AppStoragePaths.DataDirectory, report, cancellationToken).ConfigureAwait(false);
                return new ProcessRunResult(0, "", "");
            }
            catch (Exception ex) when (ex is not OperationCanceledException)
            {
                return new ProcessRunResult(-1, "", ex.Message);
            }
        }

        if (Find() is not var (path, manager))
            return new ProcessRunResult(-1, "", "No package manager was found.");
        report(new InstallProgress(null, Replacing: false));
        return manager.Program == "brew"
            ? await ProcessRunner.RunAsync(path, arguments, cancellationToken).ConfigureAwait(false)
            : await ProcessRunner.RunAsync("pkexec", [path, .. arguments], cancellationToken).ConfigureAwait(false);
    }

    // The system keeps its programs up to date by itself.
    public static Task<string?> FindUpdateAsync(string packageId, CancellationToken cancellationToken) => Task.FromResult<string?>(null);
    public static Task<string?> FindNewestAsync(string packageId, CancellationToken cancellationToken) => Task.FromResult<string?>(null);
    internal static string? PackageIdFromPath(string path) => null;
}

/// <summary>Finds programs, also when OddSnap was started from the desktop, which knows fewer folders than a terminal.</summary>
internal static class Programs
{
    private static readonly string[] MoreFolders = ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin", "/snap/bin", "/opt/local/bin"];

    public static IEnumerable<string> Folders => (Environment.GetEnvironmentVariable("PATH") ?? "")
        .Split(Path.PathSeparator, StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries).Concat(MoreFolders).Distinct();

    public static string? Find(string name) => Folders.Select(folder => Path.Combine(folder, name)).FirstOrDefault(File.Exists);
}

internal static partial class PythonRuntimeEnvironment
{
    /// <summary>The py launcher of Windows takes the version first, like -3.13. Here every version is a program of its own.</summary>
    private static (string Python, IEnumerable<string> Arguments) FindLauncher(IEnumerable<string> arguments)
    {
        var all = arguments.ToList();
        if (all.Count == 0 || !Version().IsMatch(all[0]))
            return (Programs.Find("python3") ?? "python3", all);
        string program = "python" + all[0][1..];
        return (Programs.Find(program) ?? Programs.Find("python3") ?? "python3", all.Skip(1));
    }

    public static async Task<IReadOnlyList<PythonLauncherSelector.LauncherEntry>> ListAvailableLaunchersAsync(CancellationToken cancellationToken)
    {
        var found = new Dictionary<string, PythonLauncherSelector.LauncherEntry>();
        foreach (var name in (string[])["python3", "python3.14", "python3.13", "python3.12", "python3.11"])
        {
            if (Programs.Find(name) is not { } path)
                continue;
            var result = await ProcessRunner.RunAsync(path, ["-c", "import sys, venv, ensurepip; print('%d.%d' % sys.version_info[:2])"], cancellationToken).ConfigureAwait(false);
            string version = result.StdOut.Trim();
            if (result.ExitCode == 0 && Version().IsMatch("-" + version))
                found.TryAdd(version, new PythonLauncherSelector.LauncherEntry("-" + version, version, path, name == "python3"));
        }

        return [.. found.Values];
    }

    /// <summary>The Python of an environment of its own.</summary>
    public static string PythonIn(string environment) => Path.Combine(environment, "bin", "python");

    [GeneratedRegex(@"^-3(\.\d+)?$")]
    private static partial Regex Version();
}

public static partial class SingleInstanceActivationService
{
    private static string UserId => Environment.UserName;
}

internal static partial class WebpCodec
{
    public static bool IsReady => true;

    /// <summary>Skia, which is always there, reads it.</summary>
    private static Bitmap? ReadWithWindows(Stream input) => null;
}

/// <summary>Prints through what the system has for that.</summary>
internal static class PrintService
{
    public static bool Print(Bitmap picture, IWin32Window? owner = null)
    {
        // The viewer needs the file for as long as it is open, so the ones from other days go now.
        foreach (var old in new DirectoryInfo(Path.GetTempPath()).EnumerateFiles("OddSnap print *.pdf").Where(file => file.LastWriteTimeUtc < DateTime.UtcNow.AddDays(-1)))
            try { old.Delete(); } catch (Exception ex) when (ex is IOException or UnauthorizedAccessException) { }
        string path = Path.Combine(Path.GetTempPath(), string.Create(System.Globalization.CultureInfo.InvariantCulture, $"OddSnap print {DateTime.Now:yyyy-MM-dd HH-mm-ss}.pdf"));
        using (picture)
        using (var file = File.Create(path))
            PdfWriter.Write(picture, file);
        // The viewer has the print window of the system.
        Process.Start(new ProcessStartInfo(path) { UseShellExecute = true })?.Dispose();
        return true;
    }
}
