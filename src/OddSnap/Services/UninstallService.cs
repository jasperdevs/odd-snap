using System.IO;

namespace OddSnap.Services;

/// <summary>Everything OddSnap puts outside of its own folder: starting with the system, menu entries and data.</summary>
public static partial class UninstallService
{
    /// <summary>
    /// True when a registered path (startup entry, shortcut) points at this exe or at one that no
    /// longer exists, so this copy may remove it without breaking another copy.
    /// </summary>
    internal static bool BelongsToThisCopyOrIsStale(string? registeredExe, string? runningExe = null)
    {
        runningExe ??= Environment.ProcessPath;
        var target = registeredExe?.Trim().Trim('"');
        if (string.IsNullOrWhiteSpace(target))
            return true;

        try
        {
            if (!File.Exists(target))
                return true;

            return !string.IsNullOrWhiteSpace(runningExe) &&
                string.Equals(Path.GetFullPath(target), Path.GetFullPath(runningExe), StringComparison.OrdinalIgnoreCase);
        }
        catch (Exception)
        {
            return false;
        }
    }

    public static string GetInstallDirectory()
    {
        var exe = Environment.ProcessPath;
        return string.IsNullOrWhiteSpace(exe) ? "" : Path.GetDirectoryName(exe) ?? "";
    }

    public static void RemoveAppData()
    {
        var appData = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "OddSnap");
        var legacyHistory = Path.Combine(appData, "history");

        try
        {
            if (Directory.Exists(legacyHistory))
                CopyDirectoryContents(legacyHistory, HistoryService.HistoryDir);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning(
                "uninstall.history-migration",
                $"Failed to preserve legacy history before app data removal: {ex.Message}",
                ex);
        }

        RemoveRuntimeCaches();
        TryDeleteDirectory(appData);
    }

    public static void RemoveRuntimeCaches()
    {
        TryDeleteDirectory(RembgRuntimeService.ModelCacheDirectory);
        TryDeleteDirectory(RembgRuntimeService.RootDirectory);
        OpenSourceTranslationRuntimeService.StopWorker();
        TranslationService.StopArgosWorker();
        TryDeleteDirectory(OpenSourceTranslationRuntimeService.RootDirectory);
        TryDeleteDirectory(TranslationService.ArgosDirectory);
    }

    private static void TryDeleteDirectory(string path)
    {
        try
        {
            if (Directory.Exists(path))
                Directory.Delete(path, true);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning(
                "uninstall.cleanup",
                $"Failed to delete uninstall cleanup directory {Path.GetFileName(path)}: {ex.Message}",
                ex);
        }
    }

    private static void CopyDirectoryContents(string sourceDir, string destinationDir)
    {
        Directory.CreateDirectory(destinationDir);

        foreach (var file in Directory.EnumerateFiles(sourceDir, "*", SearchOption.AllDirectories))
        {
            var relative = Path.GetRelativePath(sourceDir, file);
            var destPath = HistoryMigrationPathResolver.ResolveAvailablePath(Path.Combine(destinationDir, relative));
            var destFolder = Path.GetDirectoryName(destPath);
            if (!string.IsNullOrEmpty(destFolder))
                Directory.CreateDirectory(destFolder);

            try
            {
                File.Copy(file, destPath);
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogWarning(
                    "uninstall.history-migration",
                    $"Failed to copy legacy history file {Path.GetFileName(file)}: {ex.Message}",
                    ex);
            }
        }
    }
}
