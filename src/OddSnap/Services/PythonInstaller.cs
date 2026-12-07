namespace OddSnap.Services;

/// <summary>Gets the Python that stickers and offline translation run on.</summary>
internal static class PythonInstaller
{
    private const string PackageId = "Python.Python.3.13";
    // The launcher is for every user by default, which asks for an administrator.
    private const string InstallerArguments = "InstallLauncherAllUsers=0";
    private static readonly TimeSpan Timeout = TimeSpan.FromMinutes(15);
    private static readonly SemaphoreSlim Gate = new(1, 1);
    private static object _progress = default(InstallProgress);

    private static bool _updating;

    public static InstallProgress Progress => (InstallProgress)Volatile.Read(ref _progress);

    /// <summary>Stopping an update while the old version is being replaced could leave none at all.</summary>
    public static bool CanCancel => !(Volatile.Read(ref _updating) && Progress.Replacing);

    /// <summary>Installs Python, unless there is one that OddSnap can use.</summary>
    public static async Task EnsureInstalledAsync(CancellationToken cancellationToken, IProgress<string>? progress = null)
    {
        // Stickers and translation can be installed at the same time.
        await Gate.WaitAsync(cancellationToken).ConfigureAwait(false);
        try
        {
            if (await FindAsync(cancellationToken).ConfigureAwait(false) is not null)
                return;

            var result = await RunAsync(PackageId, WingetPackages.InstallArguments(PackageId, InstallerArguments), progress, cancellationToken).ConfigureAwait(false);
            if (await FindAsync(cancellationToken).ConfigureAwait(false) is null)
                throw Failed("install", result);
        }
        finally
        {
            Gate.Release();
        }
    }

    public static async Task UpdateAsync(InstalledDependency python, CancellationToken cancellationToken, IProgress<string>? progress = null)
    {
        await Gate.WaitAsync(cancellationToken).ConfigureAwait(false);
        try
        {
            Volatile.Write(ref _updating, true);
            var packageId = python.PackageId ?? throw new ArgumentException("Nothing can update this Python.", nameof(python));
            if (python.FromStore)
            {
                Volatile.Write(ref _progress, default(InstallProgress));
                await StoreUpdates.UpdateAsync(packageId, now => Report(now, progress), cancellationToken).ConfigureAwait(false);
                return;
            }

            var result = await RunAsync(packageId, WingetPackages.UpdateArguments(packageId), progress, cancellationToken).ConfigureAwait(false);
            if (result.ExitCode != 0)
                throw Failed("update", result);
        }
        finally
        {
            Volatile.Write(ref _updating, false);
            Gate.Release();
        }
    }

    public static async Task<PythonLauncherSelector.LauncherEntry?> FindAsync(CancellationToken cancellationToken)
    {
        var installed = await PythonRuntimeEnvironment.ListAvailableLaunchersAsync(cancellationToken).ConfigureAwait(false);
        var argument = PrivatePythonEnvironment.SelectLauncherArgument(installed);
        return installed.FirstOrDefault(entry => entry.LauncherArgument == argument);
    }

    /// <summary>The same words for every download.</summary>
    internal static string Describe(InstallProgress progress) => progress switch
    {
        { Downloaded: { } done } => string.Format(LocalizationService.Translate("Downloading... {0}%"), (int)(done * 100)),
        { Replacing: true } => LocalizationService.Translate("Installing..."),
        _ => LocalizationService.Translate("This can take a minute. You can keep working.")
    };

    private static async Task<ProcessRunResult> RunAsync(string packageId, IReadOnlyList<string> arguments, IProgress<string>? progress, CancellationToken cancellationToken)
    {
        Volatile.Write(ref _progress, default(InstallProgress));
        using var timeout = CancellationTokenSource.CreateLinkedTokenSource(cancellationToken);
        timeout.CancelAfter(Timeout);
        try
        {
            return await WingetPackages.RunAsync(packageId, arguments, now => Report(now, progress), timeout.Token).ConfigureAwait(false);
        }
        catch (OperationCanceledException) when (!cancellationToken.IsCancellationRequested)
        {
            return new ProcessRunResult(-1, "", "Timed out.");
        }
    }

    private static void Report(InstallProgress now, IProgress<string>? progress)
    {
        Volatile.Write(ref _progress, now);
        progress?.Report(Describe(now));
    }

    private static InvalidOperationException Failed(string action, ProcessRunResult result)
    {
        AppDiagnostics.LogWarning($"python.{action}", $"winget exit={result.ExitCode} {result.StdErr} {result.StdOut}");
        return new InvalidOperationException($"Windows could not {action} Python. Get Python 3.13 from python.org and try again.");
    }
}
