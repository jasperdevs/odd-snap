using System.Runtime;
using System.Diagnostics;
using System.IO;
using System.Windows;
using System.Windows.Threading;
using OddSnap.Capture;
using OddSnap.Models;
using OddSnap.Native;
using OddSnap.Services;
using OddSnap.UI;

namespace OddSnap;

public partial class App
{
    private const long IdleTrimPrivateBytesThreshold = 384L * 1024 * 1024;
    private static readonly TimeSpan MinimumIdleTrimInterval = TimeSpan.FromSeconds(20);
    private static readonly TimeSpan HistoryMaintenanceInterval = TimeSpan.FromMinutes(10);

    private static void SyncStartupRegistry(bool enabled)
    {
        UninstallService.SetStartupEntry(enabled);
    }

    private Action<SettingsWindow>? _navigateWhenSettingsReady;

    private void ShowSettings(bool openHistory = false, Action<SettingsWindow>? navigate = null)
    {
        if (Volatile.Read(ref _isShuttingDown) != 0)
            return;

        if (_settingsWindow is { } existing)
        {
            RestoreAndActivateSettingsWindow(existing);
            if (openHistory)
                existing.OpenHistoryFromTray();
            navigate?.Invoke(existing);
            return;
        }

        if (navigate is not null)
            _navigateWhenSettingsReady = navigate;

        if (openHistory)
            Interlocked.Exchange(ref _openHistoryWhenSettingsReady, 1);

        if (Interlocked.CompareExchange(ref _settingsWindowOpening, 1, 0) != 0)
            return;

        _ = Task.Run(() =>
        {
            try
            {
                if (Volatile.Read(ref _isShuttingDown) != 0)
                {
                    Interlocked.Exchange(ref _settingsWindowOpening, 0);
                    return;
                }

                var historyService = EnsureHistoryService();
                var imageSearchIndexService = EnsureImageSearchIndexService();
                QueueHistoryMaintenance(now: true);
                if (!TryPostToAppDispatcher(() =>
                {
                    try
                    {
                        if (Volatile.Read(ref _isShuttingDown) != 0)
                            return;

                        if (_settingsWindow is { IsVisible: true })
                        {
                            RestoreAndActivateSettingsWindow(_settingsWindow);
                            var pending = _navigateWhenSettingsReady;
                            _navigateWhenSettingsReady = null;
                            pending?.Invoke(_settingsWindow);
                            return;
                        }

                        var shouldOpenHistory = Interlocked.Exchange(ref _openHistoryWhenSettingsReady, 0) != 0;
                        var navigateWhenReady = _navigateWhenSettingsReady;
                        _navigateWhenSettingsReady = null;
                        ShowSettingsWindow(historyService, imageSearchIndexService, shouldOpenHistory);
                        if (_settingsWindow is { } window)
                            navigateWhenReady?.Invoke(window);
                    }
                    catch (Exception ex)
                    {
                        _settingsWindow = null;
                        ShowSettingsOpenFailed(ex, "lifecycle.show-settings", "lifecycle.show-settings.toast");
                    }
                    finally
                    {
                        Interlocked.Exchange(ref _settingsWindowOpening, 0);
                    }
                }, DispatcherPriority.Background, "lifecycle.show-settings-post"))
                {
                    Interlocked.Exchange(ref _settingsWindowOpening, 0);
                }
            }
            catch (Exception ex)
            {
                if (!TryPostToAppDispatcher(() =>
                {
                    _settingsWindow = null;
                    ShowSettingsOpenFailed(ex, "lifecycle.show-settings.init", "lifecycle.show-settings.init.toast");
                    Interlocked.Exchange(ref _settingsWindowOpening, 0);
                }, DispatcherPriority.Background, "lifecycle.show-settings-init-failed-post"))
                {
                    AppDiagnostics.LogError("lifecycle.show-settings.init", ex);
                    Interlocked.Exchange(ref _settingsWindowOpening, 0);
                }
            }
        });
    }

    private static void ShowSettingsOpenFailed(Exception ex, string diagnosticKey, string toastDiagnosticKey)
    {
        AppDiagnostics.LogError(diagnosticKey, ex);
        try
        {
            ToastWindow.ShowError(
                "Settings failed to open",
                $"OddSnap could not open Settings. Try again from the tray menu, or restart OddSnap if it keeps failing.\n{ex.Message}");
        }
        catch (Exception toastEx)
        {
            AppDiagnostics.LogError(toastDiagnosticKey, toastEx);
        }
    }

    private void ShowSettingsWindow(HistoryService historyService, ImageSearchIndexService imageSearchIndexService, bool openHistory = false)
    {
        var constructStarted = PerformanceTrace.Timestamp();
        var win = new SettingsWindow(_settingsService!, historyService, imageSearchIndexService);
        PerformanceTrace.LogElapsed("perf.settings.construct", constructStarted);
        Action hotkeyHandler = ApplyRuntimeSettings;
        Action uninstallHandler = BeginUninstall;
        Action localizationHandler = () => _trayIcon?.RefreshLocalization();
        Action traySettingsHandler = () => _trayIcon?.UpdateSettings(_settingsService?.Settings);
        win.HotkeyChanged += hotkeyHandler;
        win.UninstallRequested += uninstallHandler;
        win.LocalizationChanged += localizationHandler;
        win.TraySettingsChanged += traySettingsHandler;
        win.SettingsImported += ApplyImportedSettings;
        win.Closed += (_, _) =>
        {
            win.HotkeyChanged -= hotkeyHandler;
            win.UninstallRequested -= uninstallHandler;
            win.LocalizationChanged -= localizationHandler;
            win.TraySettingsChanged -= traySettingsHandler;
            win.SettingsImported -= ApplyImportedSettings;
            _settingsWindow = null;
            ScheduleIdleMemoryTrim();
        };
        _settingsWindow = win;
        if (openHistory)
            win.OpenHistoryFromTray();
        win.Show();
    }

    private void ShowStickerSettingsToast(string title, string message, bool warning) =>
        ToastWindow.ShowActionable(title, message, "Open Sticker Settings",
            () => ShowSettings(navigate: window => window.OpenUploads(stickers: true)), warning);

    private void ShowHistory()
    {
        ShowSettings(openHistory: true);
    }

    private static void RestoreAndActivateSettingsWindow(SettingsWindow window)
    {
        if (window.WindowState == WindowState.Minimized)
            SystemCommands.RestoreWindow(window);

        if (!window.IsVisible)
            window.Show();

        window.Activate();
    }

    private void ApplyImportedSettings()
    {
        if (Volatile.Read(ref _isShuttingDown) != 0) return;
        var settings = _settingsService!.Settings;
        SoundService.Muted = settings.MuteSounds;
        SoundService.Volume = settings.SoundVolume;
        SoundService.SetPack(settings.SoundPack);
        SoundService.SetCustomCaptureSound(settings.CustomCaptureSoundPath);
        AppDiagnostics.Enabled = settings.WriteDiagnosticLogs;
        UI.Motion.Disabled = settings.DisableAnimations;
        UiScale.Set(settings.UiScale);
        LocalizationService.ApplyCurrentCulture(settings.InterfaceLanguage);
        foreach (Window window in Windows)
            LocalizationService.ApplyTo(window, settings.InterfaceLanguage);
        ToastWindow.SetPosition(settings.ToastPosition);
        ToastWindow.SetDuration(settings.ToastDurationSeconds);
        ToastWindow.SetButtonLayout(settings.ToastButtons);
        ToastWindow.SetFadeOutBehavior(settings.ToastFadeOutEnabled, settings.ToastFadeOutSeconds);
        ToastWindow.SetClosePreviewAfterCopy(settings.ClosePreviewAfterCopy);
        if (_historyService is not null)
        {
            _historyService.RetentionPeriod = settings.HistoryRetention;
            _historyService.RecycleClearedFiles = settings.HistoryRetentionRecyclesFiles;
        }
        try { SyncStartupRegistry(settings.StartWithWindows); } catch (Exception ex) { AppDiagnostics.LogError("lifecycle.sync-startup-registry", ex); }
        _trayIcon?.RefreshLocalization();
        ApplyRuntimeSettings();
    }

    private void HandleSingleInstanceActivation(SingleInstanceActivationRequest request, string? picture)
    {
        if (Volatile.Read(ref _isShuttingDown) != 0)
            return;

        _ = TryPostToAppDispatcher(() =>
        {
            if (_settingsService is null || Volatile.Read(ref _isShuttingDown) != 0)
                return;

            // The same as pressing its shortcut.
            switch (request)
            {
                case SingleInstanceActivationRequest.OpenSettings: ShowSettings(); break;
                case SingleInstanceActivationRequest.History: ShowHistory(); break;
                case SingleInstanceActivationRequest.RecentCaptures: ToggleRecentCaptures(); break;
                case SingleInstanceActivationRequest.Capture: OnHotkeyPressed(); break;
                case SingleInstanceActivationRequest.Fullscreen: OnFullscreenHotkeyPressed(); break;
                case SingleInstanceActivationRequest.ActiveWindow: OnActiveWindowHotkeyPressed(); break;
                case SingleInstanceActivationRequest.LastRegion: OnLastRegionHotkeyPressed(); break;
                case SingleInstanceActivationRequest.CopyOnly: OnCopyOnlyHotkeyPressed(); break;
                case SingleInstanceActivationRequest.Text: OnOcrHotkeyPressed(); break;
                case SingleInstanceActivationRequest.Color: OnPickerHotkeyPressed(); break;
                case SingleInstanceActivationRequest.Scan: OnToolHotkeyPressed(Models.CaptureMode.Scan); break;
                case SingleInstanceActivationRequest.Sticker: OnToolHotkeyPressed(Models.CaptureMode.Sticker); break;
                case SingleInstanceActivationRequest.Scroll: OnScrollCaptureHotkeyPressed(); break;
                case SingleInstanceActivationRequest.Record: OnRecordHotkeyPressed(); break;
                case SingleInstanceActivationRequest.RecordGif: ToggleRecording(Models.RecordingFormat.GIF); break;
                case SingleInstanceActivationRequest.PinLast when picture is not null: PinPicture(picture); break;
                case SingleInstanceActivationRequest.PinLast: PinLastCapture(); break;
                case SingleInstanceActivationRequest.OpenPicture: OpenPicture(picture); break;
                case SingleInstanceActivationRequest.EditCopied: EditCopiedPicture(); break;
                case SingleInstanceActivationRequest.PinCopied: PinCopiedPicture(); break;
                case SingleInstanceActivationRequest.Toolbar: ToggleCaptureToolbar(); break;
            }
        }, DispatcherPriority.Normal, "lifecycle.single-instance-post");
    }

    private void ApplyRuntimeSettings()
    {
        ScreenCapture.HdrCaptureCompatibleMode = _settingsService!.Settings.HdrCaptureCompatibleMode;
        OddSnapUiCaptureVisibility.SetShowInScreenshots(_settingsService.Settings.ShowOddSnapUiInScreenshots);
        _trayIcon?.UpdateSettings(_settingsService.Settings);
        RegisterHotkeys();
    }

    private void BeginUninstall()
    {
        // Windows removes the packaged app, with its data.
        if (PackagedApp.IsPackaged)
        {
            using var _ = Process.Start(new ProcessStartInfo("ms-settings:appsfeatures") { UseShellExecute = true });
            return;
        }

        _ = TryPostToAppDispatcher(() =>
        {
            if (!ThemedConfirmDialog.Confirm(
                    _settingsWindow,
                    "Confirm uninstall",
                    "Uninstall OddSnap? This will remove the app data and try to remove the app folder.",
                    "Uninstall",
                    "Cancel"))
            {
                return;
            }

            try { UninstallService.RemoveStartupEntry(); } catch (Exception ex) { AppDiagnostics.LogError("lifecycle.uninstall.remove-startup-entry", ex); }
            try { UninstallService.RemoveInstalledAppEntry(); } catch (Exception ex) { AppDiagnostics.LogError("lifecycle.uninstall.remove-installed-entry", ex); }
            try { UninstallService.RemoveStartMenuShortcut(); } catch (Exception ex) { AppDiagnostics.LogError("lifecycle.uninstall.remove-start-menu", ex); }
            try { UninstallService.RemoveAppData(); } catch (Exception ex) { AppDiagnostics.LogError("lifecycle.uninstall.remove-appdata", ex); }
            try { UninstallService.ScheduleInstallFolderRemoval(); } catch (Exception ex) { AppDiagnostics.LogError("lifecycle.uninstall.schedule-folder-removal", ex); }

            ToastWindow.Show("Uninstalling", "OddSnap will close and remove its files.");
            Shutdown();
        }, DispatcherPriority.Normal, "lifecycle.begin-uninstall-post");
    }

    private async Task CheckForUpdatesOnStartupAsync()
    {
        try
        {
            var result = await UpdateService.CheckForUpdatesAsync();
            if (!result.IsUpdateAvailable)
                return;

            _ = TryPostToAppDispatcher(
                () => ToastWindow.Show("Update available", LocalizationService.Format("{0} is ready. Update in Settings -> About.", result.LatestVersionLabel)),
                DispatcherPriority.Background,
                "lifecycle.update-available-post");
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("lifecycle.check-for-updates", "Update check failed.", ex);
        }
    }

    private HistoryService EnsureHistoryService()
    {
        lock (_historyGate)
        {
            if (_historyService is null)
            {
                // Only kept once it is loaded. One that failed would look empty, and be saved like that.
                var historyService = new HistoryService();
                try
                {
                    historyService.Load();
                }
                catch
                {
                    historyService.Abandon();
                    throw;
                }

                _historyService = historyService;
                if (!_historyChangedHooked)
                {
                    _historyService.Changed += HistoryService_Changed;
                    _historyChangedHooked = true;
                }
            }

            _historyService.CompressHistory = _settingsService!.Settings.CompressHistory;
            _historyService.JpegQuality = _settingsService.Settings.JpegQuality;
            _historyService.RecycleClearedFiles = _settingsService.Settings.HistoryRetentionRecyclesFiles;
            _historyService.CaptureImageFormat = _settingsService.Settings.CaptureImageFormat;
            CaptureOutputService.ForNewCapture(_historyService.CaptureImageFormat); // gets the part for WebP ready
            QueueHistoryMaintenance();
            return _historyService;
        }
    }

    private ImageSearchIndexService EnsureImageSearchIndexService()
    {
        // A lock of its own. After an update the index can be made again, and a capture must not wait for that.
        lock (_imageSearchIndexGate)
        {
            if (_imageSearchIndexService is not { } index)
            {
                index = new ImageSearchIndexService();
                try
                {
                    index.Load(); // what is not read yet is looked for by the maintenance
                }
                catch (Exception ex) when (HistoryRepair.IsDamage(ex))
                {
                    AppDiagnostics.LogError("lifecycle.load-image-search", ex);
                    EnsureHistoryService().RepairDatabase();
                    index.Load();
                }

                lock (_historyGate)
                    _imageSearchIndexService = index;
            }

            QueueHistoryMaintenance();
            return index;
        }
    }

    private readonly object _imageSearchIndexGate = new();

    /// <summary>
    /// Looks at every file in history, which takes a while with thousands of them. Each capture asks for the history,
    /// so that alone only does it once in a while. Opening Settings, which shows History, always does.
    /// </summary>
    private void QueueHistoryMaintenance(bool now = false)
    {
        if (Volatile.Read(ref _isShuttingDown) != 0)
            return;

        HistoryService historyService;
        HistoryRetentionPeriod retention;
        bool shouldIndex;
        string? ocrLanguageTag;

        lock (_historyGate)
        {
            if (_historyMaintenanceScheduled || _historyService is null || _settingsService is null)
                return;

            if (!now && _lastHistoryMaintenance is { } last && Stopwatch.GetElapsedTime(last) < HistoryMaintenanceInterval)
                return;

            _historyMaintenanceScheduled = true;
            _lastHistoryMaintenance = Stopwatch.GetTimestamp();
            historyService = _historyService;
            retention = _settingsService.Settings.HistoryRetention;
            shouldIndex = _settingsService.Settings.AutoIndexImages;
            ocrLanguageTag = _settingsService.Settings.OcrLanguageTag;
        }

        _ = Task.Run(() =>
        {
            try
            {
                historyService.PruneMissingFiles();
                historyService.PruneByRetention(retention);
                DrawingStore.CleanUp(DateTime.UtcNow);

                // Done in one step: an index that is loaded after this can ask for maintenance of its own.
                ImageSearchIndexService? imageSearchIndexService;
                lock (_historyGate)
                {
                    imageSearchIndexService = _imageSearchIndexService;
                    _historyMaintenanceScheduled = false;
                }

                if (shouldIndex && imageSearchIndexService is not null)
                {
                    imageSearchIndexService.RequestSync(
                        historyService.ImageEntries,
                        ocrLanguageTag);
                }
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogError("lifecycle.history-maintenance", ex);
                lock (_historyGate)
                    _historyMaintenanceScheduled = false;
            }
        });
    }

    private void HistoryService_Changed()
    {
        QueueImageSearchIndexRefresh();
    }

    private void QueueImageSearchIndexRefresh()
    {
        if (Volatile.Read(ref _isShuttingDown) != 0)
            return;

        if (Interlocked.Exchange(ref _historyIndexRefreshScheduled, 1) != 0)
            return;

        _ = Task.Run(async () =>
        {
            try
            {
                await Task.Delay(1500).ConfigureAwait(false);

                HistoryService? historyService;
                ImageSearchIndexService? imageSearchIndexService;
                SettingsService? settingsService;
                lock (_historyGate)
                {
                    historyService = _historyService;
                    imageSearchIndexService = _imageSearchIndexService;
                    settingsService = _settingsService;
                }

                if (historyService is null ||
                    imageSearchIndexService is null ||
                    settingsService is null ||
                    !settingsService.Settings.AutoIndexImages)
                {
                    return;
                }

                imageSearchIndexService.RequestSync(historyService.ImageEntries, settingsService.Settings.OcrLanguageTag, onlyChanged: true);
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogError("lifecycle.history-index-refresh", ex);
            }
            finally
            {
                Interlocked.Exchange(ref _historyIndexRefreshScheduled, 0);
            }
        });
    }

    private void ScheduleIdleMemoryTrim()
    {
        if (_idleTrimTimer is null || Volatile.Read(ref _isShuttingDown) != 0)
            return;

        _idleTrimTimer.Stop();
        _idleTrimTimer.Start();
    }

    private void TrimIdleMemory()
    {
        _idleTrimTimer?.Stop();

        if (Volatile.Read(ref _isShuttingDown) != 0)
            return;

        // Compacting pauses the app for a moment, so wait until nothing is being used or recorded.
        if (_isCapturing != 0 || Volatile.Read(ref _activeUploadCount) > 0 ||
            RecordingForm.Current is not null || Windows.Cast<Window>().Any(window => window.IsActive))
        {
            ScheduleIdleMemoryTrim();
            return;
        }

        ToastWindow.DropSpare();
        if (Interlocked.CompareExchange(ref _idleTrimInProgress, 1, 0) != 0)
        {
            ScheduleIdleMemoryTrim();
            return;
        }

        _ = Task.Run(() =>
        {
            try
            {
                var now = DateTime.UtcNow;
                if (now - _lastIdleTrimUtc < MinimumIdleTrimInterval)
                {
                    // Too soon after the last trim: try again later rather than staying large.
                    _ = TryPostToAppDispatcher(ScheduleIdleMemoryTrim, DispatcherPriority.Background, "lifecycle.trim-idle-memory.retry");
                    return;
                }

                var privateBytes = ProcessMemory.InUse;
                // Heavier caches (search index, OCR engines, capture device) are released when
                // idle unless Fast capture keeps them ready; then only when memory is high.
                bool keepCaptureReady = _settingsService?.Settings.FastCapture == true;
                // Without a Settings window nothing shows thumbnails, and it reads them from disk again.
                SettingsWindow.TrimThumbCache(!keepCaptureReady && _settingsWindow is null ? 0
                    : privateBytes >= IdleTrimPrivateBytesThreshold ? 48 : 72);
                bool releaseCaptureDevice = !keepCaptureReady || privateBytes >= IdleTrimPrivateBytesThreshold;
                if (releaseCaptureDevice)
                {
                    try { _imageSearchIndexService?.TrimMemory(); } catch (Exception ex) { AppDiagnostics.LogError("lifecycle.trim-idle-memory.image-search", ex); }
                    try { OcrService.TrimMemory(); } catch (Exception ex) { AppDiagnostics.LogError("lifecycle.trim-idle-memory.ocr", ex); }
                }

                // Always: compact the managed heap and hand unused pages back to Windows, so an
                // idle tray app does not sit on memory left over from startup or the last capture.

                GCSettings.LargeObjectHeapCompactionMode = GCLargeObjectHeapCompactionMode.CompactOnce;
                // The finalizers of closed windows free bitmaps and handles, and what they held goes in the second pass.
                GC.Collect();
                GC.WaitForPendingFinalizers();
                // After the leftovers of Windows' capture service are gone: until then they keep the device alive,
                // and the driver keeps its memory.
                if (releaseCaptureDevice)
                {
                    try { DxgiScreenCapture.ResetCache(); } catch (Exception ex) { AppDiagnostics.LogError("lifecycle.trim-idle-memory.dxgi", ex); }
                }

                GC.Collect(GC.MaxGeneration, GCCollectionMode.Aggressive, blocking: true, compacting: true);
                // Fast capture keeps everything resident so the overlay opens instantly.
                if (!keepCaptureReady)
                    ProcessMemory.TrimCurrentProcessWorkingSet();
                _lastIdleTrimUtc = now;
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogError("lifecycle.trim-idle-memory", ex);
            }
            finally
            {
                Interlocked.Exchange(ref _idleTrimInProgress, 0);
            }
        });
    }
}
