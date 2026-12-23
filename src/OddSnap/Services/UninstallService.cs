using Microsoft.Win32;
using System.Diagnostics;
using System.IO;
using System.Reflection;

namespace OddSnap.Services;

public static class UninstallService
{
    public static void EnsureStartMenuShortcut()
    {
        var exe = Environment.ProcessPath;
        if (string.IsNullOrWhiteSpace(exe) || !File.Exists(exe))
            return;
        if (LooksLikeBuildOutputPath(exe))
            return;

        var shortcutPath = GetStartMenuShortcutPath();
        var programsDir = Path.GetDirectoryName(shortcutPath)!;
        Directory.CreateDirectory(programsDir);

        var shellType = Type.GetTypeFromProgID("WScript.Shell");
        if (shellType is null)
            throw new InvalidOperationException("Windows shortcut service is unavailable.");

        dynamic shell = Activator.CreateInstance(shellType)!;
        try
        {
            dynamic shortcut = shell.CreateShortcut(shortcutPath);
            shortcut.TargetPath = exe;
            shortcut.WorkingDirectory = Path.GetDirectoryName(exe) ?? string.Empty;
            shortcut.IconLocation = exe + ",0";
            shortcut.Description = "OddSnap screenshot tool";
            shortcut.Save();
        }
        finally
        {
            try { System.Runtime.InteropServices.Marshal.FinalReleaseComObject(shell); } catch { }
        }
    }

    public static void RemoveStartMenuShortcut()
    {
        var shortcutPath = GetStartMenuShortcutPath();
        try
        {
            if (File.Exists(shortcutPath))
                File.Delete(shortcutPath);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning(
                "uninstall.shortcut-cleanup",
                $"Failed to delete Start Menu shortcut {Path.GetFileName(shortcutPath)}: {ex.Message}",
                ex);
        }
    }

    public static void SetStartMenuShortcut(bool enabled)
    {
        // Windows lists a packaged app in the Start menu itself.
        if (PackagedApp.IsPackaged)
            return;

        if (enabled)
        {
            EnsureStartMenuShortcut();
            return;
        }

        // The shortcut may belong to another copy (an installed app next to a portable one).
        var shortcutPath = GetStartMenuShortcutPath();
        if (File.Exists(shortcutPath) && BelongsToThisCopyOrIsStale(ReadShortcutTarget(shortcutPath)))
            File.Delete(shortcutPath);
    }

    private static string? ReadShortcutTarget(string shortcutPath)
    {
        var shellType = Type.GetTypeFromProgID("WScript.Shell");
        if (shellType is null)
            return null;

        dynamic shell = Activator.CreateInstance(shellType)!;
        try
        {
            return (string?)shell.CreateShortcut(shortcutPath).TargetPath;
        }
        finally
        {
            try { System.Runtime.InteropServices.Marshal.FinalReleaseComObject(shell); } catch { }
        }
    }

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

    private static string GetStartMenuShortcutPath() => Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData),
        "Microsoft", "Windows", "Start Menu", "Programs", "OddSnap.lnk");

    public static void RegisterInstalledAppEntry()
    {
        // Windows lists a packaged app under Installed apps itself.
        if (PackagedApp.IsPackaged)
            return;

        var exe = Environment.ProcessPath;
        if (string.IsNullOrWhiteSpace(exe) || !File.Exists(exe))
            return;
        if (LooksLikeBuildOutputPath(exe))
            return;

        // A portable copy must not register itself in Installed apps.
        if (AppStoragePaths.IsPortable)
        {
            RemoveInstalledAppEntryIfOwnedBy(exe);
            return;
        }

        // Velopack installs already have an Apps & features entry (JasperDevs.OddSnap).
        // A second "OddSnap" entry showed the app twice and its uninstall bypassed Velopack.
        if (IsVelopackInstall())
        {
            RemoveInstalledAppEntry();
            return;
        }

        var installDir = GetInstallDirectory();
        var v = Assembly.GetEntryAssembly()?.GetName().Version;
        var version = v is null ? "1.0.0" : $"{v.Major}.{v.Minor}.{Math.Max(v.Build, 0)}";

        using var key = Registry.CurrentUser.CreateSubKey(@"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\OddSnap");
        if (key is null)
            throw new InvalidOperationException("Windows uninstall registry key could not be opened.");

        key.SetValue("DisplayName", "OddSnap", RegistryValueKind.String);
        key.SetValue("DisplayVersion", version, RegistryValueKind.String);
        key.SetValue("Publisher", "jasperdevs", RegistryValueKind.String);
        key.SetValue("InstallLocation", installDir, RegistryValueKind.String);
        key.SetValue("DisplayIcon", exe, RegistryValueKind.String);
        key.SetValue("UninstallString", $"\"{exe}\" --uninstall", RegistryValueKind.String);
        key.SetValue("QuietUninstallString", $"\"{exe}\" --uninstall", RegistryValueKind.String);
        key.SetValue("URLInfoAbout", "https://github.com/jasperdevs/odd-snap", RegistryValueKind.String);
        key.SetValue("URLUpdateInfo", "https://github.com/jasperdevs/odd-snap/releases/latest", RegistryValueKind.String);
        key.SetValue("HelpLink", "https://github.com/jasperdevs/odd-snap/issues", RegistryValueKind.String);
        key.SetValue("NoModify", 1, RegistryValueKind.DWord);
        key.SetValue("NoRepair", 1, RegistryValueKind.DWord);
        key.SetValue("InstallDate", DateTime.Now.ToString("yyyyMMdd"), RegistryValueKind.String);
        TrySetEstimatedSize(key, installDir);
    }

    private static bool IsVelopackInstall()
    {
#if STORE
        return false;
#else
        try
        {
            return Velopack.Locators.VelopackLocator.IsCurrentSet
                && Velopack.Locators.VelopackLocator.Current is { IsPortable: false, CurrentlyInstalledVersion: not null };
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("uninstall.velopack-detect", ex.Message, ex);
            return false;
        }
#endif
    }

    public static void RemoveInstalledAppEntry()
    {
        using var key = Registry.CurrentUser.OpenSubKey(@"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall", writable: true);
        if (key is null)
        {
            AppDiagnostics.LogWarning(
                "uninstall.registry-cleanup",
                "Windows uninstall registry parent key could not be opened.");
            return;
        }

        key.DeleteSubKeyTree("OddSnap", throwOnMissingSubKey: false);
    }

    /// <summary>Removes the "OddSnap" Installed apps entry only if it points at this copy's folder.</summary>
    private static void RemoveInstalledAppEntryIfOwnedBy(string exe)
    {
        try
        {
            var ownDirectory = Path.GetDirectoryName(exe);
            var registered = InstallService.GetInstalledLocation();
            if (ownDirectory is null || registered is null)
                return;

            if (string.Equals(
                    Path.GetFullPath(registered).TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar),
                    Path.GetFullPath(ownDirectory).TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar),
                    StringComparison.OrdinalIgnoreCase))
            {
                RemoveInstalledAppEntry();
            }
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("uninstall.portable-entry-cleanup", "Could not check the Installed apps entry.", ex);
        }
    }

    public static string GetInstallDirectory()
    {
        var exe = Environment.ProcessPath;
        return string.IsNullOrWhiteSpace(exe) ? "" : Path.GetDirectoryName(exe) ?? "";
    }

    public static void RemoveStartupEntry()
    {
        const string rk = @"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";
        using var key = Registry.CurrentUser.OpenSubKey(rk, writable: true);
        if (key is null)
        {
            AppDiagnostics.LogWarning(
                "uninstall.startup-cleanup",
                "Windows startup registry key could not be opened.");
            return;
        }

        key.DeleteValue("OddSnap", throwOnMissingValue: false);
    }

    public static void SetStartupEntry(bool enabled)
    {
        if (PackagedApp.IsPackaged)
        {
            PackagedApp.SetStartWithWindows(enabled);
            return;
        }

        // A copy run from a build folder (development or testing) must not take over, or remove,
        // the startup entry that belongs to the installed app.
        var running = Environment.ProcessPath;
        if (!string.IsNullOrWhiteSpace(running) && LooksLikeBuildOutputPath(running))
            return;

        const string rk = @"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";
        if (!enabled)
        {
            using var existingKey = Registry.CurrentUser.OpenSubKey(rk, writable: true);
            if (existingKey is null)
                throw new InvalidOperationException("Windows startup registry key could not be opened.");

            // The entry may belong to another copy (an installed app next to a portable one).
            if (BelongsToThisCopyOrIsStale(existingKey.GetValue("OddSnap") as string))
                existingKey.DeleteValue("OddSnap", throwOnMissingValue: false);
            return;
        }

        using var key = Registry.CurrentUser.CreateSubKey(rk);
        if (key is null)
            throw new InvalidOperationException("Windows startup registry key could not be opened.");

        var exe = Environment.ProcessPath;
        if (string.IsNullOrWhiteSpace(exe))
            throw new InvalidOperationException("OddSnap could not resolve its executable path for startup.");

        key.SetValue("OddSnap", $"\"{exe}\"", RegistryValueKind.String);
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
        TryDeleteDirectory(OpenSourceTranslationRuntimeService.RootDirectory);
        TryDeleteDirectory(TranslationService.ArgosDirectory);
    }

    public static void ScheduleInstallFolderRemoval()
    {
#if !STORE
        var dir = GetInstallDirectory();
        if (!IsSafeInstallDirectoryForRemoval(dir))
            return;

        var cmd = $"timeout /t 2 /nobreak >nul & rmdir /s /q \"{dir}\"";
        try
        {
            using var process = Process.Start(new ProcessStartInfo
            {
                FileName = "cmd.exe",
                Arguments = $"/c {cmd}",
                CreateNoWindow = true,
                UseShellExecute = false,
                WindowStyle = ProcessWindowStyle.Hidden
            });
            if (process is null)
                AppDiagnostics.LogWarning(
                    "uninstall.folder-removal",
                    $"Windows did not start install folder removal for {Path.GetFileName(dir)}.");
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning(
                "uninstall.folder-removal",
                $"Failed to schedule install folder removal for {Path.GetFileName(dir)}: {ex.Message}",
                ex);
        }
#endif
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

    private static bool LooksLikeBuildOutputPath(string path) => InstallService.LooksLikeBuildOutputPath(path);

    private static void TrySetEstimatedSize(RegistryKey key, string installDir)
    {
        try
        {
            long totalBytes = 0;
            foreach (var file in Directory.EnumerateFiles(installDir, "*", SearchOption.AllDirectories))
            {
                try
                {
                    totalBytes += new FileInfo(file).Length;
                }
                catch (Exception ex)
                {
                    AppDiagnostics.LogWarning(
                        "startup.register-installed-entry.estimated-size",
                        $"Failed to read installed file size for {Path.GetFileName(file)}: {ex.Message}",
                        ex);
                }
            }

            key.SetValue("EstimatedSize", (int)Math.Max(1, totalBytes / 1024), RegistryValueKind.DWord);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning(
                "startup.register-installed-entry.estimated-size",
                $"Failed to estimate installed app size for {Path.GetFileName(installDir)}: {ex.Message}",
                ex);
        }
    }

    private static bool IsSafeInstallDirectoryForRemoval(string? dir)
    {
        if (string.IsNullOrWhiteSpace(dir) || !Directory.Exists(dir))
            return false;

        var fullPath = Path.GetFullPath(dir);
        if (LooksLikeBuildOutputPath(fullPath))
            return false;

        var expectedRoot = Path.GetFullPath(Path.Combine(
            Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
            "Programs",
            "OddSnap"));

        return string.Equals(fullPath, expectedRoot, StringComparison.OrdinalIgnoreCase) &&
               File.Exists(Path.Combine(fullPath, "OddSnap.exe"));
    }
}
