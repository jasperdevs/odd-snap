using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using Windows.ApplicationModel;
using Windows.ApplicationModel.Activation;
using Windows.Storage;

namespace OddSnap.Services;

/// <summary>
/// The copy from the Microsoft Store. Windows installs, updates and removes that one and starts it with
/// Windows, so OddSnap leaves those to it. The package itself is made by scripts/msix/Build-Msix.ps1.
/// </summary>
internal static class PackagedApp
{
    /// <summary>As in scripts/msix/AppxManifest.xml.</summary>
    internal const string StartupTaskId = "OddSnapStartup";

    private static readonly Lazy<bool> Packaged = new(() => IsInside(CurrentPackageFolder(), Environment.ProcessPath));

    public static bool IsPackaged => Packaged.Value;

    /// <summary>
    /// A package folder alone does not tell: a program started from a packaged one, such as PowerShell from the
    /// Store, counts as part of that package. Only the OddSnap in the package's own folder is the packaged one.
    /// </summary>
    internal static bool IsInside(string? packageFolder, string? exe)
    {
        if (string.IsNullOrWhiteSpace(packageFolder) || string.IsNullOrWhiteSpace(exe))
            return false;

        var folder = Path.TrimEndingDirectorySeparator(Path.GetFullPath(packageFolder)) + Path.DirectorySeparatorChar;
        return Path.GetFullPath(exe).StartsWith(folder, StringComparison.OrdinalIgnoreCase);
    }

    /// <summary>
    /// The package's own data folder. In the usual AppData folder, Windows would show new files only to OddSnap and
    /// not to File Explorer or Python. This one is real for everyone, and goes when OddSnap is uninstalled.
    /// </summary>
    public static string DataDirectory => ApplicationData.Current.LocalFolder.Path;

    /// <summary>True when Windows started OddSnap at sign-in, rather than the user.</summary>
    public static bool StartedWithWindows
    {
        get
        {
            try
            {
                return IsPackaged && AppInstance.GetActivatedEventArgs()?.Kind == ActivationKind.StartupTask;
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogWarning("packaged.activation", ex.Message, ex);
                return false;
            }
        }
    }

    public static bool StartsWithWindows() => IsOn(OnWorkerThread(async () => (await StartupTask.GetAsync(StartupTaskId)).State));

    /// <exception cref="InvalidOperationException">The user or an administrator turned it off in Windows, and only they can turn it on.</exception>
    public static void SetStartWithWindows(bool enabled)
    {
        var state = OnWorkerThread(async () =>
        {
            var task = await StartupTask.GetAsync(StartupTaskId);
            if (enabled)
                return await task.RequestEnableAsync();

            task.Disable();
            return task.State;
        });

        if (enabled && !IsOn(state))
            throw new InvalidOperationException(LocalizationService.Translate("OddSnap is turned off under Startup apps in Windows Settings. Turn it on there."));
    }

    internal static bool IsOn(StartupTaskState state) => state is StartupTaskState.Enabled or StartupTaskState.EnabledByPolicy;

    // Waiting for Windows on the interface's own thread could block what is being waited for.
    private static T OnWorkerThread<T>(Func<Task<T>> work) => Task.Run(work).GetAwaiter().GetResult();

    private static string? CurrentPackageFolder()
    {
        uint length = 0;
        if (GetCurrentPackagePath(ref length, null) != ErrorInsufficientBuffer)
            return null;

        var path = new StringBuilder((int)length);
        return GetCurrentPackagePath(ref length, path) == 0 ? path.ToString() : null;
    }

    private const int ErrorInsufficientBuffer = 122;

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, ExactSpelling = true)]
    private static extern int GetCurrentPackagePath(ref uint length, StringBuilder? path);
}
