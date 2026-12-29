using System.IO;

namespace OddSnap.Services;

/// <summary>
/// A Python environment that belongs to one OddSnap feature. Packages never go into the user's own
/// Python, where changing a version can break their other programs.
/// </summary>
internal sealed class PrivatePythonEnvironment(string directory, string diagnosticCategory)
{
    // Newest first, except 3.14: some packages were slower to support it.
    private static readonly string[] PreferredVersions = ["3.13", "3.12", "3.11", "3.14"];

    private string PythonPath => PythonRuntimeEnvironment.PythonIn(directory);
    private string MarkerPath => Path.Combine(directory, ".oddsnap-packages");

    /// <summary>True once an install with exactly these packages has finished.</summary>
    public bool IsInstalled(IReadOnlyList<string> packages)
    {
        try
        {
            return File.Exists(PythonPath) && File.Exists(MarkerPath) && File.ReadAllText(MarkerPath) == string.Join('\n', packages);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            AppDiagnostics.LogWarning(diagnosticCategory, ex.Message, ex);
            return false;
        }
    }

    /// <param name="again">Also when it was finished before, because it does not work any more.</param>
    public async Task InstallAsync(IReadOnlyList<string> packages, CancellationToken cancellationToken, bool again = false)
    {
        if (!again && IsInstalled(packages))
            return;

        // Start clean: a half-finished install is not worth repairing.
        if (Directory.Exists(directory))
            Directory.Delete(directory, recursive: true);

        try
        {
            await CreateAsync(packages, cancellationToken).ConfigureAwait(false);
        }
        catch when (cancellationToken.IsCancellationRequested)
        {
            // Give back the disk space. Windows can hold on to files of a stopped process for a moment.
            await Task.Delay(500, CancellationToken.None).ConfigureAwait(false);
            PythonRuntimeEnvironment.TryDeleteDirectory(directory, diagnosticCategory, "unfinished Python environment");
            throw;
        }
    }

    private async Task CreateAsync(IReadOnlyList<string> packages, CancellationToken cancellationToken)
    {
        var create = await PythonRuntimeEnvironment.RunLauncherAsync(
            [await FindLauncherArgumentAsync(cancellationToken).ConfigureAwait(false), "-m", "venv", directory],
            cancellationToken).ConfigureAwait(false);
        if (create.ExitCode != 0)
            throw new InvalidOperationException(ProcessRunner.GetFailureMessage(create, "Couldn't create the isolated Python environment."));

        var install = await RunAsync(
            ["-m", "pip", "install", "--disable-pip-version-check", .. packages],
            cancellationToken).ConfigureAwait(false);
        if (install.ExitCode != 0)
            throw new InvalidOperationException(ProcessRunner.GetFailureMessage(install, "Couldn't install the local translation runtime."));

        File.WriteAllText(MarkerPath, string.Join('\n', packages));
    }

    private Task<ProcessRunResult> RunAsync(IEnumerable<string> arguments, CancellationToken cancellationToken)
        => ProcessRunner.RunAsync(Command(arguments), cancellationToken);

    public ProcessCommand Command(IEnumerable<string> arguments)
        => new(
            PythonPath,
            arguments,
            Configure: psi =>
            {
                psi.EnvironmentVariables["PYTHONUTF8"] = "1";
                // Keep packages from the user's own Python out of this environment.
                psi.EnvironmentVariables["PYTHONNOUSERSITE"] = "1";
                psi.EnvironmentVariables.Remove("PYTHONPATH");
                psi.EnvironmentVariables.Remove("PYTHONHOME");
                psi.StandardOutputEncoding = System.Text.Encoding.UTF8;
                psi.StandardErrorEncoding = System.Text.Encoding.UTF8;
            },
            StartFailureMessage: "Could not start Python.",
            OnStartFailure: message => AppDiagnostics.LogWarning(diagnosticCategory, message));

    private static async Task<string> FindLauncherArgumentAsync(CancellationToken cancellationToken)
    {
        await PythonInstaller.EnsureInstalledAsync(cancellationToken).ConfigureAwait(false);
        return (await PythonInstaller.FindAsync(cancellationToken).ConfigureAwait(false))?.LauncherArgument
            ?? throw new InvalidOperationException("Local translation needs Python 3.11, 3.12, 3.13 or 3.14. Install it from python.org and try again.");
    }

    internal static string? SelectLauncherArgument(IReadOnlyList<PythonLauncherSelector.LauncherEntry> installed)
        => PreferredVersions
            .Select(version => installed.FirstOrDefault(entry => entry.Version == version)?.LauncherArgument)
            .FirstOrDefault(argument => argument is not null);
}
