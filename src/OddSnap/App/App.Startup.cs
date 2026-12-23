using System.IO;
using System.Windows;
using System.Windows.Threading;
using OddSnap.Capture;
using OddSnap.Services;
using OddSnap.UI;

namespace OddSnap;

public partial class App
{
    protected override void OnStartup(StartupEventArgs e)
    {
        if (OnlyHasResources)
            return;

        Helpers.UiChrome.UseQuickToolTips();
        WheelScrolling.Register();
        if (!PackagedApp.IsPackaged && e.Args.Any(a => a.Equals("--uninstall", StringComparison.OrdinalIgnoreCase) || a.Equals("/uninstall", StringComparison.OrdinalIgnoreCase)))
        {
            base.OnStartup(e);
            try { UninstallService.RemoveInstalledAppEntry(); } catch (Exception ex) { AppDiagnostics.LogError("startup.uninstall.remove-installed-entry", ex); }
            try { UninstallService.RemoveStartMenuShortcut(); } catch (Exception ex) { AppDiagnostics.LogError("startup.uninstall.remove-start-menu", ex); }
            try { UninstallService.RemoveStartupEntry(); } catch (Exception ex) { AppDiagnostics.LogError("startup.uninstall.remove-startup-entry", ex); }
            try { UninstallService.RemoveAppData(); } catch (Exception ex) { AppDiagnostics.LogError("startup.uninstall.remove-appdata", ex); }
            try { UninstallService.ScheduleInstallFolderRemoval(); } catch (Exception ex) { AppDiagnostics.LogError("startup.uninstall.schedule-folder-removal", ex); }
            Shutdown();
            return;
        }

        bool isPostInstall = e.Args.Any(a => a.Equals("--post-install", StringComparison.OrdinalIgnoreCase));
        // "OddSnap.exe fullscreen" and the like, for scripts and shortcut tools.
        var picture = SingleInstanceActivationService.PictureFromArguments(e.Args);
        // A picture alone, as from "Open with" in Windows, is opened.
        var command = SingleInstanceActivationService.FromArguments(e.Args)
            ?? (picture is null ? null : SingleInstanceActivationRequest.OpenPicture);
        bool openSettingsOnStartup = command == SingleInstanceActivationRequest.OpenSettings;

        _mutex = new Mutex(false, "OddSnapScreenshotTool_SingleInstance");
        bool acquired;
        try
        {
            acquired = _mutex.WaitOne(TimeSpan.FromMilliseconds(250), false);
        }
        catch (AbandonedMutexException)
        {
            acquired = true;
        }

        _ownsMutex = acquired;
        if (!acquired)
        {
            // OddSnap is running already: it does what was asked. Started again without a command, it opens.
            // Not when Windows started it: at sign-in, another copy of OddSnap can be there first.
            if (!PackagedApp.StartedWithWindows)
            {
                SingleInstanceActivationService.TryActivateExisting(
                    command ?? SingleInstanceActivationRequest.OpenSettings,
                    picture,
                    TimeSpan.FromMilliseconds(800));
            }

            base.OnStartup(e);
            Shutdown();
            return;
        }

        base.OnStartup(e);
        WireUnhandledExceptionLogging();

        try { UninstallService.RegisterInstalledAppEntry(); } catch (Exception ex) { AppDiagnostics.LogError("startup.register-installed-entry", ex); }

        bool isFirstStart = !File.Exists(AppStoragePaths.SettingsPath);
        _settingsService = new SettingsService();
        _settingsService.Load();
        AppDiagnostics.Enabled = _settingsService.Settings.WriteDiagnosticLogs;
        SyncStartMenuShortcut(_settingsService.Settings.CreateStartMenuShortcut);
        SingleInstanceActivationService.Start(HandleSingleInstanceActivation);
        _settingsService.SaveFailed += message =>
        {
            _ = TryPostToAppDispatcher(
                () => ToastWindow.ShowError("Settings save failed", string.IsNullOrWhiteSpace(message) ? "OddSnap could not write settings." : message),
                DispatcherPriority.Background,
                "startup.settings-save-failed-post");
        };
        LocalizationService.ApplyCurrentCulture(_settingsService.Settings.InterfaceLanguage);
        BackgroundRuntimeJobService.NotificationRequested += BackgroundRuntimeJobService_NotificationRequested;
        BackgroundRuntimeJobService.Initialize();
        StartBackgroundPreloads();

        if (isPostInstall)
            _settingsService.Settings.HasCompletedSetup = false;

        // The packaged app is also turned on and off in Windows Settings, so after the first start that decides.
        if (!PackagedApp.IsPackaged || isFirstStart)
        {
            try { SyncStartupRegistry(_settingsService.Settings.StartWithWindows); } catch (Exception ex) { AppDiagnostics.LogError("startup.sync-startup-registry", ex); }
        }

        System.Windows.Forms.Application.EnableVisualStyles();
        SoundService.Muted = _settingsService.Settings.MuteSounds;
        SoundService.SetPack(_settingsService.Settings.SoundPack);
        SoundService.SetCustomCaptureSound(_settingsService.Settings.CustomCaptureSoundPath);
        UI.Motion.Disabled = _settingsService.Settings.DisableAnimations;
        UiScale.Set(_settingsService.Settings.UiScale);
        Theme.Refresh();
        ApplyFluentControlTheme();
        Theme.Changed += ApplyFluentControlTheme;
        Presentation.FlatPopup.Apply();
        OddSnapUiCaptureVisibility.SetShowInScreenshots(_settingsService.Settings.ShowOddSnapUiInScreenshots);
        Helpers.UiChrome.DetectRefreshRate();
        ToastWindow.SetPosition(_settingsService.Settings.ToastPosition);
        ToastWindow.SetDuration(_settingsService.Settings.ToastDurationSeconds);
        ToastWindow.SetButtonLayout(_settingsService.Settings.ToastButtons);
        ToastWindow.SetFadeOutBehavior(_settingsService.Settings.ToastFadeOutEnabled, _settingsService.Settings.ToastFadeOutSeconds);
        ToastWindow.SetClosePreviewAfterCopy(_settingsService.Settings.ClosePreviewAfterCopy);
        ScreenCapture.HdrCaptureCompatibleMode = _settingsService.Settings.HdrCaptureCompatibleMode;
        PdfWriter.TextLanguage = () => _settingsService.Settings.OcrLanguageTag;

        _idleTrimTimer = new DispatcherTimer { Interval = TimeSpan.FromSeconds(10) };
        _idleTrimTimer.Tick += (_, _) => TrimIdleMemory();
        ScheduleIdleMemoryTrim();

        bool openSettingsAfterWizard = false;
        bool isNewHere = !_settingsService.Settings.HasCompletedSetup;
        if (!_settingsService.Settings.HasCompletedSetup)
        {
            var wizard = new SetupWizard(_settingsService);
            wizard.ShowDialog();
            openSettingsAfterWizard = wizard.Tag as string == "OpenSettings";
        }

        ConfigureTrayIcon();
        ShowNewsAfterUpdate(isNewHere);
        RegisterHotkeys();
        CaptureOverlayThread.Start();
        // Fast capture prepares everything up front; otherwise it is set up on first use.
        if (_settingsService.Settings.FastCapture)
        {
            CaptureOverlayThread.Post(() => CaptureOverlayHotPathWarmup.Warm(_settingsService.Settings));
            WarmLowLatencyCapture();
            WarmDxgiCapture();
            Helpers.FluentIcons.Preload();
        }

        _ = Task.Run(GifRecorder.DeleteAbandonedFrames);

        if (_settingsService.Settings.AutoCheckForUpdates && !PackagedApp.IsPackaged)
            _ = CheckForUpdatesSoonAsync();

        if (openSettingsAfterWizard || openSettingsOnStartup)
            ShowSettings();
        else if (command is { } asked)
            HandleSingleInstanceActivation(asked, picture); // OddSnap was not running yet: now it is
    }

    /// <summary>Windows' shortcut service takes up to a quarter of a second, and nothing waits for it.</summary>
    private static void SyncStartMenuShortcut(bool wanted)
    {
        var thread = new Thread(() =>
        {
            try { UninstallService.SetStartMenuShortcut(wanted); }
            catch (Exception ex) { AppDiagnostics.LogError("startup.sync-start-menu-shortcut", ex); }
        })
        { IsBackground = true, Priority = ThreadPriority.BelowNormal, Name = "Start menu shortcut" };
        thread.SetApartmentState(ApartmentState.STA);
        thread.Start();
    }

    /// <summary>Not while everything else starts, but before the memory that is no longer needed is given back.</summary>
    private Task CheckForUpdatesSoonAsync() => Task.Run(async () =>
    {
        await Task.Delay(TimeSpan.FromSeconds(3)).ConfigureAwait(false);
        await CheckForUpdatesOnStartupAsync().ConfigureAwait(false);
    });

    private void BackgroundRuntimeJobService_NotificationRequested(BackgroundRuntimeJobNotification notification)
    {
        _ = TryPostToAppDispatcher(
            () =>
            {
                if (notification.IsError && notification.JobKey?.StartsWith("runtime:sticker-", StringComparison.Ordinal) == true)
                    ShowStickerSettingsToast(notification.Title, "Open Sticker Settings to retry or copy the setup details.", warning: false);
                else if (notification.IsError)
                    ToastWindow.ShowError(notification.Title, notification.Body);
                else
                    ToastWindow.Show(notification.Title, notification.Body);
            },
            DispatcherPriority.Background,
            "runtime-jobs.notification-post");
    }

    private void WireUnhandledExceptionLogging()
    {
        AppDomain.CurrentDomain.UnhandledException += (_, args) =>
        {
            if (args.ExceptionObject is Exception ex)
                AppDiagnostics.LogError("appdomain.unhandled", ex);
            else
                AppDiagnostics.LogWarning("appdomain.unhandled", args.ExceptionObject?.ToString() ?? "Unknown unhandled exception.");
        };
        DispatcherUnhandledException += (_, args) => AppDiagnostics.LogError("dispatcher.unhandled", args.Exception);
        TaskScheduler.UnobservedTaskException += (_, args) =>
        {
            AppDiagnostics.LogError("tasks.unobserved", args.Exception);
            args.SetObserved();
        };
    }

    private void StartBackgroundPreloads()
    {
        _ = RereadHistoryAfterUpdateAsync();

        // With history off, nothing is created on disk (no history folder, no thumbnails).
        // Without fast capture, history thumbnails load when History is opened instead.
        if (_settingsService?.Settings is not { SaveHistory: true, FastCapture: true })
            return;

        _ = Task.Run(() =>
        {
            try
            {
                var historyService = EnsureHistoryService();
                SettingsWindow.WarmHistoryThumbsInBackground(historyService.ImageEntries, maxCount: 24, immediateCount: 4, batchSize: 4);
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogError("startup.preload-history-search", ex);
            }
        });
    }

    /// <summary>
    /// A version that reads text better reads the pictures in History again. That starts by itself, so the search is
    /// already better when History is opened. Any other time the index is only loaded when it is needed.
    /// </summary>
    private async Task RereadHistoryAfterUpdateAsync()
    {
        try
        {
            await Task.Delay(TimeSpan.FromSeconds(20)).ConfigureAwait(false);
            if (Volatile.Read(ref _isShuttingDown) != 0 ||
                _settingsService?.Settings is not { SaveHistory: true, AutoIndexImages: true } ||
                !ImageSearchIndexService.HasOlderReadings(HistoryService.DatabasePath))
                return;

            EnsureHistoryService();
            EnsureImageSearchIndexService();
            QueueHistoryMaintenance(now: true);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError("startup.reread-history", ex);
        }
    }

    private void ConfigureTrayIcon()
    {
        _trayIcon = new TrayIcon(_settingsService?.Settings);
        _trayIcon.OnCapture += OnHotkeyPressed;
        _trayIcon.OnFullScreenCapture += OnFullscreenHotkeyPressed;
        _trayIcon.OnOcr += OnOcrHotkeyPressed;
        _trayIcon.OnColorPicker += OnPickerHotkeyPressed;
        _trayIcon.OnGifRecord += OnRecordHotkeyPressed;
        _trayIcon.OnScrollCapture += OnScrollCaptureHotkeyPressed;
        _trayIcon.OnSettings += () => ShowSettings();
        _trayIcon.OnHistory += ShowHistory;
        _trayIcon.OnQuit += () => _ = QuitAsync();
        _trayIcon.OnToolRequested += OnTrayToolRequested;
        _trayIcon.OnRecentCaptures += () => ShowRecentCaptures();
        _trayIcon.OnOpenPicture += () => OpenPicture(null);
        _trayIcon.OnEditCopied += EditCopiedPicture;
        _trayIcon.OnPinCopied += PinCopiedPicture;
    }

    private static void WarmDxgiCapture()
    {
        _ = Task.Run(() =>
        {
            try { OddSnap.Capture.DxgiScreenCapture.WarmUp(); } catch (Exception ex) { AppDiagnostics.LogError("startup.dxgi-warmup", ex); }
        });
    }

    private static void WarmLowLatencyCapture()
    {
        _ = Task.Run(() =>
        {
            try { ScreenCapture.WarmLowLatencyCapture(); } catch (Exception ex) { AppDiagnostics.LogError("startup.low-latency-capture-warmup", ex); }
        });
    }


    /// <summary>
    /// Uses the exact accent shades Windows generates for the user's accent color. WPF-UI only
    /// approximates them, so controls were a slightly different blue than the rest of Windows.
    /// </summary>
    private static void ApplyWindowsAccent()
    {
        bool dark = Theme.IsDark;
        System.Windows.Media.Color Shade(global::Windows.UI.ViewManagement.UIColorType type)
            => Theme.EnsureReadableAccent(Theme.GetWindowsColor(type), dark);

        Wpf.Ui.Appearance.ApplicationAccentColorManager.Apply(
            Theme.GetWindowsColor(global::Windows.UI.ViewManagement.UIColorType.Accent),
            Shade(dark ? global::Windows.UI.ViewManagement.UIColorType.AccentLight1 : global::Windows.UI.ViewManagement.UIColorType.AccentDark1),
            Shade(dark ? global::Windows.UI.ViewManagement.UIColorType.AccentLight2 : global::Windows.UI.ViewManagement.UIColorType.AccentDark1),
            Shade(dark ? global::Windows.UI.ViewManagement.UIColorType.AccentLight3 : global::Windows.UI.ViewManagement.UIColorType.AccentDark2));
    }

    private static System.Windows.ResourceDictionary? _contrastBrushes;

    private static ResourceDictionary? _flatBrushes;

    private static void ApplyFluentControlTheme()
    {
        if (Current is not null && _contrastBrushes is not null)
        {
            foreach (var key in _contrastBrushes.Keys)
                Current.Resources.Remove(key);
            _contrastBrushes = null;
        }
        if (Current is not null && _flatBrushes is not null)
        {
            foreach (var key in _flatBrushes.Keys)
                Current.Resources.Remove(key);
            _flatBrushes = null;
        }

        Wpf.Ui.Appearance.ApplicationThemeManager.Apply(
            Theme.IsDark ? Wpf.Ui.Appearance.ApplicationTheme.Dark : Wpf.Ui.Appearance.ApplicationTheme.Light,
            Wpf.Ui.Controls.WindowBackdropType.None,
            updateAccent: false);
        ApplyWindowsAccent();
        // Links are drawn on the window itself, so they need contrast with it, not with button text.
        if (Current is not null)
        {
            var link = new System.Windows.Media.SolidColorBrush(Theme.EnsureContrast(
                Theme.GetWindowsColor(Theme.IsDark
                    ? global::Windows.UI.ViewManagement.UIColorType.AccentLight3
                    : global::Windows.UI.ViewManagement.UIColorType.AccentDark2),
                against: Theme.SurfaceBackground,
                lighten: Theme.IsDark,
                minimum: 4.5));
            link.Freeze();
            Current.Resources["AccentTextFillColorPrimaryBrush"] = link;
        }

        if (Current is not null)
            Current.Resources[Look.OutlineKey] = Look.Outline;

        // A contrast theme replaces the accent and every control color.
        if (Current is not null && Theme.Contrast is { } contrast)
        {
            _contrastBrushes = contrast.CreateControlBrushes();
            foreach (var key in _contrastBrushes.Keys)
                Current.Resources[key] = _contrastBrushes[key];
        }
        else if (Current is not null)
        {
            _flatBrushes = Look.CreateControlBrushes(Theme.IsDark, (System.Windows.Media.Brush)Current.Resources["AccentFillColorDefaultBrush"]);
            foreach (var key in _flatBrushes.Keys)
                Current.Resources[key] = _flatBrushes[key];
        }

        // Re-publish OddSnap's brush keys now that the Windows 11 brushes are current.
        if (Current is not null)
            Theme.ApplyTo(Current.Resources);
        // WPF-UI's TextBox template reads this key but its theme doesn't define it,
        // so placeholders rendered as full-strength text. Use Windows' secondary text.
        if (Current?.TryFindResource("TextFillColorSecondaryBrush") is System.Windows.Media.Brush placeholder)
        {
            Current.Resources["TextControlPlaceholderForeground"] = placeholder;
            Current.Resources["TextPlaceholderColorBrush"] = placeholder;
        }
    }
}
