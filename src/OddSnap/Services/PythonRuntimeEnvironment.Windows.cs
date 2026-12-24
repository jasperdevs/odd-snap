using System.IO;

namespace OddSnap.Services;

internal static partial class PythonRuntimeEnvironment
{
    /// <summary>A launcher installed while OddSnap is running is not on its PATH until OddSnap restarts.</summary>
    private static (string Python, IEnumerable<string> Arguments) FindLauncher(IEnumerable<string> arguments) => (FindPy(), arguments);

    private static string FindPy()
    {
        var own = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Programs", "Python", "Launcher", "py.exe");
        bool onPath = (Environment.GetEnvironmentVariable("PATH") ?? "")
            .Split(Path.PathSeparator, StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries)
            .Append(Environment.GetFolderPath(Environment.SpecialFolder.Windows))
            .Any(directory => File.Exists(Path.Combine(directory, "py.exe")));
        return !onPath && File.Exists(own) ? own : "py";
    }

    public static async Task<IReadOnlyList<PythonLauncherSelector.LauncherEntry>> ListAvailableLaunchersAsync(CancellationToken cancellationToken)
    {
        var result = await RunLauncherAsync(["--list-paths"], cancellationToken).ConfigureAwait(false);
        var entries = PythonLauncherSelector.ParseLauncherListOutput($"{result.StdOut}{Environment.NewLine}{result.StdErr}");
        if (entries.Count > 0)
            return entries;

        result = await RunLauncherAsync(["-0p"], cancellationToken).ConfigureAwait(false);
        return PythonLauncherSelector.ParseLauncherListOutput($"{result.StdOut}{Environment.NewLine}{result.StdErr}");
    }

    /// <summary>The Python of an environment of its own.</summary>
    public static string PythonIn(string environment) => Path.Combine(environment, "Scripts", "python.exe");
}
