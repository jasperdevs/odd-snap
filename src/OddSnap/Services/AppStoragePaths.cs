using System.IO;

namespace OddSnap.Services;

/// <summary>
/// Where OddSnap keeps its files. An installed copy uses the usual Windows places (AppData,
/// Pictures), and one from the Microsoft Store its package's own folder instead of AppData.
/// A portable copy keeps everything next to itself and leaves no trace elsewhere.
/// </summary>
internal static class AppStoragePaths
{
    private const string DataFolderName = "OddSnap";

    /// <summary>Also when it was not made yet, like on a new Linux.</summary>
    internal static string AppData { get; } = Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData, Environment.SpecialFolderOption.DoNotVerify);

    private static readonly string RoamingOddSnapDirectory = Path.Combine(AppData, DataFolderName);

    private static readonly Lazy<StorageLayout> Layout = new(ResolveLayout);

    /// <summary>True for the portable zip (or any copy that is not installed).</summary>
    public static bool IsPortable => Layout.Value.Portable;

    /// <summary>Settings, logs, caches and optional runtimes.</summary>
    public static string DataDirectory => Layout.Value.DataDirectory;

    public static string SettingsPath => Path.Combine(DataDirectory, "settings.json");
    public static string LogDirectory => Path.Combine(DataDirectory, "logs");

    /// <summary>Also when it was not made yet, like on a new Linux.</summary>
    private static string Pictures => Environment.GetFolderPath(Environment.SpecialFolder.MyPictures, Environment.SpecialFolderOption.DoNotVerify);

    /// <summary>Capture history (database, stickers, thumbnails).</summary>
    public static string HistoryDirectory => IsPortable
        ? Path.Combine(DataDirectory, "History")
        : Path.Combine(Pictures, "OddSnap History");

    /// <summary>Default folder for saved captures.</summary>
    public static string DefaultSaveDirectory => IsPortable
        ? Path.Combine(Layout.Value.PortableRoot, "Screenshots")
        : Path.Combine(Pictures, "OddSnap");

    /// <summary>Folder for an optional, downloaded runtime (rembg, translation...).</summary>
    public static string RuntimeDirectory(string name) => Path.Combine(DataDirectory, name);

    public static string ResolveSettingsPath(string? explicitSettingsPath)
    {
        if (!string.IsNullOrWhiteSpace(explicitSettingsPath))
            return Path.GetFullPath(explicitSettingsPath);

        return Path.GetFullPath(SettingsPath);
    }

    internal static string ResolveStorageDirectory(string? runningDirectory, bool isInstalled)
    {
        if (isInstalled || string.IsNullOrWhiteSpace(runningDirectory))
            return RoamingOddSnapDirectory;

        // On Linux and macOS the program next to it has that name already.
        var folder = Path.Combine(Path.GetFullPath(runningDirectory), DataFolderName);
        return File.Exists(folder) ? folder + " Data" : folder;
    }

    private sealed record StorageLayout(bool Portable, string DataDirectory, string PortableRoot);

    private static StorageLayout ResolveLayout()
    {
        var runningDirectory = InstallService.GetRunningAppDirectory();
        if (PackagedApp.IsPackaged)
            return new StorageLayout(false, PackagedApp.DataDirectory, runningDirectory);

#if !STORE
        // Velopack knows whether this is the installed app or the portable zip.
        try
        {
            if (Velopack.Locators.VelopackLocator.IsCurrentSet &&
                Velopack.Locators.VelopackLocator.Current is { CurrentlyInstalledVersion: not null } locator)
            {
                if (!locator.IsPortable)
                    return new StorageLayout(false, RoamingOddSnapDirectory, runningDirectory);

                // Before 0.10 a portable copy kept everything where an installed one does. Moving it
                // here started those people over, so they keep using what is already there.
                if (HasDataFromEarlierVersions(AppData))
                    return new StorageLayout(false, RoamingOddSnapDirectory, runningDirectory);

                // The portable app runs from <folder>\current, which updates replace, so keep
                // data in <folder> itself.
                var root = locator.RootAppDir ?? runningDirectory;
                var data = Path.Combine(root, DataFolderName);
                MoveDataOutOfUpdateFolder(Path.Combine(runningDirectory, DataFolderName), data);
                return new StorageLayout(true, data, root);
            }
        }
        catch (Exception)
        {
            // Not started through Velopack (tests, development builds): decide below.
        }
#endif

        bool installed = InstallService.IsInstalled();
        return new StorageLayout(
            !installed,
            ResolveStorageDirectory(runningDirectory, installed),
            runningDirectory);
    }

    /// <summary>Settings left in AppData by any earlier OddSnap or Yoink, installed or portable.</summary>
    internal static bool HasDataFromEarlierVersions(string appData) =>
        File.Exists(Path.Combine(appData, DataFolderName, "settings.json")) ||
        File.Exists(Path.Combine(appData, "Yoink", "settings.json"));

#if !STORE
    /// <summary>Older portable builds kept data inside the update folder; move it out once.</summary>
    private static void MoveDataOutOfUpdateFolder(string oldDirectory, string newDirectory)
    {
        try
        {
            if (Directory.Exists(oldDirectory) && !Directory.Exists(newDirectory) &&
                !string.Equals(Path.GetFullPath(oldDirectory), Path.GetFullPath(newDirectory), StringComparison.OrdinalIgnoreCase))
            {
                Directory.Move(oldDirectory, newDirectory);
            }
        }
        catch (Exception)
        {
            // Keep going with the new location; the old data stays where it was.
        }
    }
#endif
}
