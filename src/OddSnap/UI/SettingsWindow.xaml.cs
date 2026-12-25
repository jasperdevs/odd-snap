using System.IO;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media.Imaging;
using System.Windows.Threading;
using CaptureMode = OddSnap.Models.CaptureMode;
using OddSnap.Models;
using OddSnap.Services;

namespace OddSnap.UI;

public partial class SettingsWindow : Window
{
    private const string OpenSourceLocalTranslationJobKey = "runtime:translation-open-source-local";
    private const string ArgosTranslationJobKey = "runtime:translation-argos";
    private const int UpdateActionCooldownMs = 900;
    private const int LocalEngineProjectOpenCooldownMs = 900;
    private const int SettingsUploadTestTimeoutSeconds = 20;
    private static readonly (string Token, string Label)[] FileNameTokens =
    [
        ("{year}", "Year"),
        ("{month}", "Month"),
        ("{day}", "Day"),
        ("{hour}", "Hour"),
        ("{min}", "Minute"),
        ("{sec}", "Second"),
        ("{ms}", "Milliseconds"),
        ("{process}", "Foreground app"),
        ("{date}", "Date"),
        ("{time}", "Time"),
        ("{datetime}", "Date time"),
        ("{w}", "Width"),
        ("{h}", "Height"),
        ("{aspect}", "Aspect"),
        ("{rand}", "Random"),
    ];
    private static readonly SemaphoreSlim ThumbDecodeGate = new(2);
    private readonly System.Windows.Threading.DispatcherTimer _historyResizeTimer = new()
    {
        Interval = TimeSpan.FromMilliseconds(90)
    };
    private const int ManyHistoryEntries = 1000;
    private readonly System.Windows.Threading.DispatcherTimer _historyMonitorTimer = new()
    {
        Interval = TimeSpan.FromSeconds(2.5)
    };
    private readonly System.Windows.Threading.DispatcherTimer _imageIndexRefreshTimer = new()
    {
        Interval = TimeSpan.FromSeconds(1.25)
    };
    private readonly System.Windows.Threading.DispatcherTimer _historyRefreshTimer = new()
    {
        Interval = TimeSpan.FromMilliseconds(300)
    };
    private readonly System.Windows.Threading.DispatcherTimer _imageSearchDebounceTimer = new()
    {
        Interval = TimeSpan.FromMilliseconds(90)
    };
    private readonly List<System.Windows.Threading.DispatcherTimer> _settingsCooldownTimers = new();
    private readonly SettingsService _settingsService;
    private readonly HistoryService _historyService;
    private readonly ImageSearchIndexService _imageSearchIndexService;
    private UpdateCheckResult? _latestUpdate;
    private bool _updateCheckInFlight;
    private string? _lastHistoryFingerprint;
    private bool _pendingImageSearchTextRefresh;
    private bool _pendingHistoryDiskRefresh;
    private bool _pendingHistoryUiRefresh;
    private bool _pendingHistoryDataRefresh;
    private bool _historyRefreshInProgress;
    private bool _historyFingerprintPollInProgress;
    private int _historyFingerprintPrimeVersion;
    private CancellationTokenSource? _historyLoadCts;
    private CancellationTokenSource? _testUploadCts;
    private CancellationTokenSource? _aiRedirectTestCts;
    private int _historyLoadVersion;
    private bool _historyLoadInProgress;
    private bool _historyImageCacheReady;
    private bool _deferHistoryMonitor;
    private bool _pendingTrayHistoryOpen;
    private bool _trayHistoryOpenScheduled;
    private bool _historyTabLoadScheduled;
    private bool _historyTabLoadPreserveTransientState;
    private bool _testUploadInProgress;
    private bool _aiRedirectTestInProgress;
    private bool _isClosed;
    private bool _suppressUploadDestChange;
    private bool _suppressUploadFieldChange;
    private bool _suppressAutoUploadChange;
    private bool _suppressAiRedirectProviderChange;
    private bool _suppressAiRedirectLensUploadDestChange;
    private bool _suppressAiRedirectLensUploadSyncChange;
    private bool _suppressCaptureSavePreferenceChange;
    private bool _suppressToastPreferenceChange;
    private bool _suppressGeneralPreferenceChange;
    private bool _suppressRecordingPreferenceChange;
    private bool _suppressHistoryPreferenceChange;
    private bool _suppressUpdatePreferenceChange;
    private bool _suppressOcrPreferenceChange;
    private bool _updateActionInProgress;
    private bool ImageIndexResetInProgress { get; set; }
    private bool _stickerProjectOpenInProgress;
    private bool _stickerModelRemovalInProgress;
    private bool _stickerRuntimeMutationInProgress;
    private bool _suppressStickerSettingChange;
    private bool _openSourceTranslationRuntimeActionInProgress;
    private bool _argosTranslationRuntimeActionInProgress;
    private bool _suppressStartWithWindowsChange;
    private bool _suppressStartMenuShortcutChange;

    public event Action? HotkeyChanged;
    public event Action? UninstallRequested;
    public event Action? LocalizationChanged;
    public event Action? TraySettingsChanged;
    public event Action? SettingsImported;

    public SettingsWindow(SettingsService settingsService, HistoryService historyService, ImageSearchIndexService imageSearchIndexService)
    {
        _settingsService = settingsService;
        _historyService = historyService;
        _imageSearchIndexService = imageSearchIndexService;
        InitializeComponent();
        WindowReveal.ShowWhenDrawn(this);
        HookSettingsPages();
        OddSnapUiCaptureVisibility.Track(this);
        OddSnapWindowChrome.ExtendIntoTitleBar(this);
        SourceInitialized += (_, _) => ApplyNativeSettingsFrame();
        ApplyThemeColors();
        Theme.Changed += ApplyThemeColors;
        LoadStaticFluentIcons();
        _ = new Controls.SlidingIndicator(NavIndicator, NavItems, System.Windows.Controls.Orientation.Vertical);
        WhenPageBuilt(HistoryPanelPage, "tabs", () => _ = new Controls.SlidingIndicator(HistoryTabIndicator, HistoryTabs, System.Windows.Controls.Orientation.Horizontal));
        WhenPageBuilt(UploadsPanelPage, "shortcut", () =>
        {
            LocalizationService.SetIsLeftToRight(AiRedirectPanelHotkeyBox, true);
            WindowsShortcutRecording.Attach(AiRedirectPanelHotkeyBox);
        });
        InitializeSidebarIdentity();
        ApplySidebarMode(narrow: false);
        HookNavigationKeys();
        Loaded += (_, _) =>
        {
            RememberPage();
            MenuChanged();
        };
        LoadSettings();
        Height = GetPreferredHeight(WindowPlacement.WorkAreaOf(this).Height);
        WindowPlacement.PlaceWhileOpening(this, EnsureSettingsWindowFitsWorkArea);
        SizeChanged += (_, _) => UpdateResponsiveLayout();
        PageHost.SizeChanged += (_, _) => UpdateResponsiveLayout();
        Loaded += async (_, _) => await RefreshUpdateStatusAsync(false);
        ContentRendered += (_, _) => TryProcessPendingTrayHistoryOpen();
        _historyService.Changed += HistoryService_Changed;
        _imageSearchIndexService.Changed += ImageSearchIndexService_Changed;
        _imageSearchIndexService.StatusChanged += ImageSearchIndexService_StatusChanged;
        BackgroundRuntimeJobService.Changed += BackgroundRuntimeJobService_Changed;
        FfmpegInstaller.Changed += FfmpegInstaller_Changed;
        FfmpegInstaller.ProgressChanged += FfmpegInstaller_ProgressChanged;
        _historyMonitorTimer.Tick += (_, _) => PollHistoryChanges();
        _historyRefreshTimer.Tick += async (_, _) => await FlushQueuedHistoryRefreshAsync();
        _imageIndexRefreshTimer.Tick += (_, _) => FlushQueuedImageIndexRefresh();
        _imageSearchDebounceTimer.Tick += (_, _) => FlushQueuedImageSearchRefresh();
        Activated += (_, _) =>
        {
            if (_historyMonitorTimer.IsEnabled)
                PollHistoryChanges(); // nothing was looked at while another app was in front
            var started = PerformanceTrace.Timestamp();
            // Re-theming restyles the whole window; only do it when light/dark actually changed.
            Theme.Refresh();
            if (_appliedThemeIsDark != Theme.IsDark)
            {
                ApplyThemeColors();
                LoadStaticFluentIcons();
            }
            UpdateLocalEngineUi();
            PerformanceTrace.LogIfSlow("perf.settings.activate", started, TimeSpan.FromMilliseconds(30));
        };
        _historyResizeTimer.Tick += (_, _) =>
        {
            _historyResizeTimer.Stop();
            if (_isClosed || !IsLoaded)
                return;

            if (HistoryTab.IsChecked == true && HistoryCategoryCombo.SelectedIndex == 0)
                UpdateVirtualizedHistoryViewport();
        };
        SizeChanged += (_, _) =>
        {
            if (!IsLoaded || HistoryTab.IsChecked != true || HistoryCategoryCombo.SelectedIndex != 0)
                return;

            _historyResizeTimer.Stop();
            _historyResizeTimer.Start();
        };
        Closed += (_, _) =>
        {
            _isClosed = true;
            Theme.Changed -= ApplyThemeColors;
            _historyService.Changed -= HistoryService_Changed;
            _imageSearchIndexService.Changed -= ImageSearchIndexService_Changed;
            _imageSearchIndexService.StatusChanged -= ImageSearchIndexService_StatusChanged;
            BackgroundRuntimeJobService.Changed -= BackgroundRuntimeJobService_Changed;
            FfmpegInstaller.Changed -= FfmpegInstaller_Changed;
            FfmpegInstaller.ProgressChanged -= FfmpegInstaller_ProgressChanged;
            _historyLoadCts?.Cancel();
            _historyLoadCts?.Dispose();
            _historyLoadCts = null;
            CancelActiveUploadTests();
            CancelImageSearchWork();
            _imageIndexRefreshTimer.Stop();
            _historyRefreshTimer.Stop();
            _historyResizeTimer.Stop();
            _imageSearchDebounceTimer.Stop();
            _ocrSearchDebounceTimer.Stop();
            _ocrSearchDebounceTimer.Tick -= FlushOcrSearchDebounce;
            _colorSearchDebounceTimer.Stop();
            _colorSearchDebounceTimer.Tick -= FlushColorSearchDebounce;
            _codeSearchDebounceTimer.Stop();
            _codeSearchDebounceTimer.Tick -= FlushCodeSearchDebounce;
            _historyMonitorTimer.Stop();
            StopSettingsCooldownTimers();
            CancelThumbWarmup();
            ReleaseHistoryUiState();
            TrimThumbCache(24);
        };
    }

    private void EnsureSettingsWindowFitsWorkArea()
    {
        var workArea = WindowPlacement.WorkAreaOf(this);
        const double screenMargin = 12d;
        var maxWidth = Math.Max(360d, workArea.Width - screenMargin * 2d);
        var maxHeight = Math.Max(360d, workArea.Height - screenMargin * 2d);

        MinWidth = Math.Min(MinWidth, maxWidth);
        MinHeight = Math.Min(MinHeight, maxHeight);

        if (Width > maxWidth)
            Width = maxWidth;
        if (Height > maxHeight)
            Height = maxHeight;

        var minLeft = workArea.Left + screenMargin;
        var minTop = workArea.Top + screenMargin;
        var maxLeft = workArea.Right - Width - screenMargin;
        var maxTop = workArea.Bottom - Height - screenMargin;

        WindowPlacement.Put(
            this,
            Math.Min(Math.Max(Left, minLeft), Math.Max(minLeft, maxLeft)),
            Math.Min(Math.Max(Top, minTop), Math.Max(minTop, maxTop)));
    }

    private bool TryPostToSettingsDispatcher(
        Action action,
        DispatcherPriority priority = DispatcherPriority.Normal,
        string diagnosticKey = "settings.dispatcher-post")
    {
        if (_isClosed || Dispatcher.HasShutdownStarted || Dispatcher.HasShutdownFinished)
            return false;

        try
        {
            _ = Dispatcher.BeginInvoke(action, priority);
            return true;
        }
        catch (InvalidOperationException ex)
        {
            AppDiagnostics.LogWarning(diagnosticKey, ex.Message, ex);
            return false;
        }
    }

    private async void BackgroundRuntimeJobService_Changed(string key)
    {
        if (_isClosed)
            return;

        if (!Dispatcher.CheckAccess())
        {
            _ = TryPostToSettingsDispatcher(
                () => BackgroundRuntimeJobService_Changed(key),
                DispatcherPriority.Background,
                "settings.runtime-job-post");
            return;
        }

        if (!IsLoaded || _isClosed)
            return;

        try
        {
            if (_ocrTabLoaded)
            {
                await CheckModelStatusAsync();
                if (_isClosed)
                    return;
            }
        }
        catch (Exception ex)
        {
            if (_isClosed)
                return;

            AppDiagnostics.LogError("settings.background-runtime-ocr-changed", ex);
            SetTranslationRuntimeStatusRefreshFailed(ex.Message);
        }

        try
        {
            if (_isClosed)
                return;

            UpdateLocalEngineUi();
        }
        catch (Exception ex)
        {
            if (_isClosed)
                return;

            AppDiagnostics.LogError("settings.background-runtime-sticker-changed", ex);
            SetStickerRuntimeStatusRefreshFailed(ex.Message);
        }

        DependencyJobChanged(key);
    }

    private void SetStickerRuntimeStatusRefreshFailed(string message)
    {
        StickerLocalEngineStatusText.Text = LocalizationService.Translate("Runtime status refresh failed");
        StickerLocalEngineProgress.Visibility = Visibility.Collapsed;
        StickerLocalEngineProgress.IsIndeterminate = false;
        StickerLocalEngineProgress.Value = 0;
        StickerLocalEngineProgressText.Visibility = Visibility.Visible;
        StickerLocalEngineProgressText.Text = BuildRuntimeRefreshFailureDetail("Settings -> Stickers", message);
        WindowParts.ShowWorking(StickerLocalEngineStatusText, false);
        WindowParts.ShowWorking(StickerLocalEngineProgressText, false);
    }

    private static string BuildRuntimeRefreshFailureDetail(string settingsPanel, string message)
    {
        var recovery = "Check " + settingsPanel + " and try again.";
        return string.IsNullOrWhiteSpace(message) ? recovery : recovery + " Details were logged.";
    }

    private static string GetStickerRuntimeJobKey(StickerExecutionProvider provider)
        => $"runtime:sticker-rembg:{provider}";

    private static string GetStickerModelJobKey(LocalStickerEngine engine)
        => $"runtime:sticker-model:{engine}";

    public void OpenHistoryFromTray()
    {
        if (!Dispatcher.CheckAccess())
        {
            _ = TryPostToSettingsDispatcher(
                OpenHistoryFromTray,
                DispatcherPriority.Background,
                "settings.open-history-post");
            return;
        }

        _pendingTrayHistoryOpen = true;
        SelectMainTab(HistoryTab);
        TryProcessPendingTrayHistoryOpen();
    }

    private void LoadStaticFluentIcons()
    {
        var color = Theme.IsDark
            ? System.Drawing.Color.FromArgb(210, 255, 255, 255)
            : System.Drawing.Color.FromArgb(170, 0, 0, 0);
    }

    private void TryProcessPendingTrayHistoryOpen()
    {
        if (_isClosed || !_pendingTrayHistoryOpen || !IsLoaded || !IsVisible || _trayHistoryOpenScheduled)
            return;

        _trayHistoryOpenScheduled = true;
        if (!TryPostToSettingsDispatcher(() =>
        {
            _trayHistoryOpenScheduled = false;
            if (_isClosed || !_pendingTrayHistoryOpen || !IsLoaded || !IsVisible)
                return;

            _pendingTrayHistoryOpen = false;
            SelectMainTab(HistoryTab);
            if (WindowState == WindowState.Minimized)
                WindowState = WindowState.Normal;
            Activate();
        }, DispatcherPriority.ContextIdle, "settings.open-history-idle-post"))
        {
            _trayHistoryOpenScheduled = false;
        }
    }

    private void HistoryService_Changed()
    {
        if (_isClosed)
            return;

        _ = TryPostToSettingsDispatcher(() =>
        {
            if (_isClosed)
                return;

            try
            {
                InvalidateHistoryCategoryCaches();
                if (HistoryTab.IsChecked != true)
                    _historyImageCacheReady = false;
                _pendingHistoryDataRefresh = true;
                QueueHistoryRefresh(reloadFromDisk: false);
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogError("settings.history-service-changed", ex);
                _pendingHistoryDataRefresh = false;
                _pendingHistoryUiRefresh = false;
                _pendingHistoryDiskRefresh = false;
                _historyRefreshTimer.Stop();
                if (IsLoaded && HistoryTab.IsChecked == true)
                    ShowHistoryEmptyState("Couldn't refresh history", "Retry loading history. If it still fails, check the app log.", showRetry: true);
            }
        }, DispatcherPriority.Background, "settings.history-service-post");
    }

    private void ImageSearchIndexService_Changed()
    {
        if (_isClosed)
            return;

        _ = TryPostToSettingsDispatcher(() =>
        {
            if (_isClosed)
                return;

            try
            {
                UpdateImageSearchStatus();
                UpdateImageSearchActionButtons();
                UpdateImageSearchPlaceholderText();
                QueueImageIndexRefresh();
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogError("settings.image-search-index-changed", ex);
                SetImageSearchLoading(false, forceIndexed: true);
                HistorySearchStatusText.Text = LocalizationService.Translate("Search failed");
            }
        }, DispatcherPriority.Background, "settings.image-search-index-post");
    }

    private void ImageSearchIndexService_StatusChanged(string status)
    {
        if (_isClosed)
            return;

        _ = TryPostToSettingsDispatcher(() =>
        {
            if (_isClosed)
                return;

            try
            {
                if (!IsLoaded || _isClosed || HistoryTab.IsChecked != true || HistoryCategoryCombo.SelectedIndex != 0)
                    return;

                UpdateImageSearchStatus();
                UpdateImageSearchActionButtons();
                UpdateImageSearchPlaceholderText();
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogError("settings.image-search-status", ex);
                SetImageSearchLoading(false, forceIndexed: true);
                HistorySearchStatusText.Text = LocalizationService.Translate("Search failed");
            }
        }, DispatcherPriority.Background, "settings.image-search-status-post");
    }

    private void QueueImageIndexRefresh()
    {
        if (_isClosed)
            return;

        _pendingImageSearchTextRefresh = true;

        if (!IsLoaded || _isClosed || HistoryTab.IsChecked != true || HistoryCategoryCombo.SelectedIndex != 0)
            return;

        _imageIndexRefreshTimer.Stop();
        _imageIndexRefreshTimer.Start();
    }

    private void QueueImageSearchRefresh()
    {
        if (!IsLoaded || _isClosed || HistoryTab.IsChecked != true || HistoryCategoryCombo.SelectedIndex != 0)
            return;

        if (!_settingsService.Settings.ShowImageSearchBar)
            return;

        _imageSearchDebounceTimer.Stop();
        _imageSearchDebounceTimer.Start();
    }

    private void FlushQueuedImageIndexRefresh()
    {
        _imageIndexRefreshTimer.Stop();

        if (!IsLoaded || _isClosed || HistoryTab.IsChecked != true || HistoryCategoryCombo.SelectedIndex != 0)
            return;

        if (_pendingImageSearchTextRefresh)
        {
            var relevantItems = _historyItems.Count > 0
                ? _historyItems
                : _filteredHistoryItems.Count > 0
                    ? _filteredHistoryItems
                    : _allHistoryItems;
            RefreshImageSearchTexts(relevantItems);
            _pendingImageSearchTextRefresh = false;
        }

        ApplyImageSearchFilter();
    }

    private void FlushQueuedImageSearchRefresh()
    {
        _imageSearchDebounceTimer.Stop();

        if (!IsLoaded || _isClosed || HistoryTab.IsChecked != true || HistoryCategoryCombo.SelectedIndex != 0)
            return;

        if (!_settingsService.Settings.ShowImageSearchBar)
            return;

        ApplyImageSearchFilter();
    }

    private async void PollHistoryChanges()
    {
        if (!IsLoaded || _isClosed || HistoryTab.IsChecked != true || _deferHistoryMonitor || _historyLoadInProgress)
        {
            _historyMonitorTimer.Stop();
            return;
        }

        // Every file in history is looked at, which with thousands of them keeps the disk and a processor core busy.
        if (_historyFingerprintPollInProgress || !IsActive || WindowState == WindowState.Minimized)
            return;

        _historyFingerprintPollInProgress = true;
        try
        {
            var fingerprint = await Task.Run(_historyService.GetDiskFingerprint);
            if (!IsLoaded || _isClosed || HistoryTab.IsChecked != true || _deferHistoryMonitor || _historyLoadInProgress)
                return;

            // Not known yet: it is still being looked at for the first time.
            _lastHistoryFingerprint ??= fingerprint;
            if (fingerprint == _lastHistoryFingerprint)
                return;

            QueueHistoryRefresh(reloadFromDisk: true);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("settings.history-fingerprint", $"Failed to check history folders for changes: {ex.Message}", ex);
        }
        finally
        {
            _historyFingerprintPollInProgress = false;
        }
    }

    private void RefreshHistoryFromDisk()
    {
        _historyService.PruneMissingFiles();
        _historyService.PruneByRetention(_settingsService.Settings.HistoryRetention);
    }

    private void PrimeHistoryFingerprint()
    {
        if (_isClosed)
            return;

        var version = Interlocked.Increment(ref _historyFingerprintPrimeVersion);

        _ = Task.Run(_historyService.GetDiskFingerprint)
            .ContinueWith(task =>
            {
                if (task.IsFaulted)
                {
                    var ex = task.Exception?.GetBaseException();
                    if (ex is not null)
                        AppDiagnostics.LogWarning("settings.history-fingerprint-prime", $"Failed to prime history fingerprint: {ex.Message}", ex);
                    return;
                }

                _ = TryPostToSettingsDispatcher(() =>
                {
                    if (_isClosed || version != Volatile.Read(ref _historyFingerprintPrimeVersion))
                        return;

                    _lastHistoryFingerprint = task.Result;
                }, DispatcherPriority.Background, "settings.history-fingerprint-post");
            }, TaskScheduler.Default);
    }

    private bool CanReuseLoadedImageHistory()
    {
        if (!_historyImageCacheReady || _historyLoadInProgress || _pendingHistoryDiskRefresh)
            return false;

        if (_allHistoryItems.Count == 0)
            return false;

        if (string.IsNullOrWhiteSpace(_lastHistoryFingerprint))
        {
            PrimeHistoryFingerprint();
            return false;
        }

        PrimeHistoryFingerprint();
        return true;
    }

    private void UpdateHistoryMonitorState()
    {
        if (HistoryTab.IsChecked == true)
        {
            if (_deferHistoryMonitor || _historyLoadInProgress)
            {
                _historyMonitorTimer.Stop();
                return;
            }

            PrimeHistoryFingerprint();
            _historyMonitorTimer.Interval = TimeSpan.FromSeconds(
                _historyService.ImageEntries.Count + _historyService.MediaEntries.Count > ManyHistoryEntries ? 20 : 2.5);
            if (!_historyMonitorTimer.IsEnabled)
                _historyMonitorTimer.Start();
        }
        else
        {
            _historyMonitorTimer.Stop();
            _lastHistoryFingerprint = null;
        }
    }

    private void QueueHistoryRefresh(bool reloadFromDisk)
    {
        if (!IsLoaded || _isClosed || HistoryTab.IsChecked != true)
            return;

        if (reloadFromDisk)
            _historyImageCacheReady = false;

        _pendingHistoryDiskRefresh |= reloadFromDisk;
        _pendingHistoryUiRefresh = true;
        _historyRefreshTimer.Stop();
        _historyRefreshTimer.Start();
    }

    private void ScheduleHistoryTabLoad(bool preserveTransientState = false)
    {
        if (_isClosed)
            return;

        if (!Dispatcher.CheckAccess())
        {
            _ = TryPostToSettingsDispatcher(
                () => ScheduleHistoryTabLoad(preserveTransientState),
                DispatcherPriority.Background,
                "settings.history-tab-load-post");
            return;
        }

        _historyTabLoadPreserveTransientState |= preserveTransientState;
        if (_historyTabLoadScheduled)
            return;

        _historyTabLoadScheduled = true;
        if (!TryPostToSettingsDispatcher(() =>
        {
            _historyTabLoadScheduled = false;
            if (!IsLoaded || _isClosed || HistoryTab.IsChecked != true)
                return;

            var preserveState = _historyTabLoadPreserveTransientState;
            _historyTabLoadPreserveTransientState = false;
            LoadCurrentHistoryTab(preserveTransientState: preserveState);
        }, DispatcherPriority.ContextIdle, "settings.history-tab-load-idle-post"))
        {
            _historyTabLoadScheduled = false;
        }
    }

    private async Task FlushQueuedHistoryRefreshAsync()
    {
        _historyRefreshTimer.Stop();

        if (!IsLoaded || _isClosed)
            return;

        if (HistoryTab.IsChecked != true)
        {
            _historyImageCacheReady = false; // read again the next time it is opened
            return;
        }

        if (_historyRefreshInProgress || _historyLoadInProgress)
        {
            _historyRefreshTimer.Start();
            return;
        }

        _historyRefreshInProgress = true;
        try
        {
            var reloadFromDisk = _pendingHistoryDiskRefresh;
            var refreshLoadedData = _pendingHistoryDataRefresh;
            _pendingHistoryDiskRefresh = false;
            _pendingHistoryDataRefresh = false;
            _pendingHistoryUiRefresh = false;

            if (reloadFromDisk)
                await Task.Run(RefreshHistoryFromDisk);

            if (_isClosed)
                return;

            if (!reloadFromDisk &&
                refreshLoadedData &&
                HistoryCategoryCombo.SelectedIndex == 0 &&
                TryRefreshLoadedImageHistoryIncrementally())
            {
                PrimeHistoryFingerprint();
            }
            else
            {
                // Another list is open. The pictures did not hear of this change.
                if (refreshLoadedData && HistoryCategoryCombo.SelectedIndex != 0)
                    _historyImageCacheReady = false;
                ScheduleHistoryTabLoad(preserveTransientState: true);
                PrimeHistoryFingerprint();
            }
        }
        finally
        {
            _historyRefreshInProgress = false;
            if (!_isClosed && (_pendingHistoryDiskRefresh || _pendingHistoryDataRefresh || _pendingHistoryUiRefresh))
                _historyRefreshTimer.Start();
        }
    }

    private void RunAfterSettingsCooldown(int milliseconds, Action action, string diagnosticKey = "settings.cooldown")
    {
        if (_isClosed)
            return;

        var timer = new System.Windows.Threading.DispatcherTimer { Interval = TimeSpan.FromMilliseconds(milliseconds) };
        EventHandler? tick = null;
        tick = (_, _) =>
        {
            timer.Stop();
            if (tick is not null)
                timer.Tick -= tick;
            _settingsCooldownTimers.Remove(timer);

            if (_isClosed)
                return;

            try
            {
                action();
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogError(diagnosticKey, ex);
            }
        };
        timer.Tick += tick;
        _settingsCooldownTimers.Add(timer);
        timer.Start();
    }

    private void StopSettingsCooldownTimers()
    {
        foreach (var timer in _settingsCooldownTimers.ToArray())
        {
            try { timer.Stop(); } catch { }
        }

        _settingsCooldownTimers.Clear();
    }

    private void ApplyNativeSettingsFrame()
    {
        var hwnd = new System.Windows.Interop.WindowInteropHelper(this).Handle;
        if (hwnd == IntPtr.Zero)
            return;

        Native.Dwm.TrySetWindowCornerPreference(hwnd, Native.Dwm.DWMWCP_ROUND);
        Native.Dwm.TrySetImmersiveDarkMode(hwnd, Theme.IsDark);
        OddSnapWindowChrome.SetTitleBarHeight(this, OddSnapWindowChrome.TitleBarHeight * UiScale.Current);
    }

    private void SetAfterCaptureChecks(AfterCaptureAction action)
    {
        CopyAfterCaptureCheck.IsChecked = App.ShouldCopyAfterCapture(action);
        PreviewAfterCaptureCheck.IsChecked = App.WantsPreview(action);
    }

    private void AfterCaptureCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressCaptureSavePreferenceChange) return;

        var selected = (CopyAfterCaptureCheck.IsChecked == true, PreviewAfterCaptureCheck.IsChecked == true) switch
        {
            (true, true) => AfterCaptureAction.PreviewAndCopy,
            (true, false) => AfterCaptureAction.CopyToClipboard,
            (false, true) => AfterCaptureAction.PreviewOnly,
            _ => AfterCaptureAction.Neither
        };

        UpdateCaptureSavePreference(
            "settings.after-capture",
            "After capture",
            _settingsService.Settings.AfterCapture,
            selected,
            value => _settingsService.Settings.AfterCapture = value,
            SetAfterCaptureChecks);
    }

    private void DefaultCaptureModeCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded || _suppressCaptureSavePreferenceChange) return;

        var previous = _settingsService.Settings.DefaultCaptureMode;
        var selected = DefaultCaptureModeCombo.SelectedIndex switch
        {
            1 => CaptureMode.Center,
            2 => CaptureMode.Freeform,
            _ => CaptureMode.Rectangle
        };

        UpdateCaptureSavePreference(
            "settings.default-capture-mode",
            "Default capture tool",
            previous,
            selected,
            value => _settingsService.Settings.DefaultCaptureMode = value,
            value => DefaultCaptureModeCombo.SelectedIndex = value switch
            {
                CaptureMode.Center => 1,
                CaptureMode.Freeform => 2,
                _ => 0
            },
            notifyHotkeyChanged: true);
    }

    private void CenterAspectRatioCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded || _suppressCaptureSavePreferenceChange) return;

        var previous = _settingsService.Settings.CenterSelectionAspectRatio;
        var selectedIndex = Math.Clamp(CenterAspectRatioCombo.SelectedIndex, 0, 5);
        var selected = (CenterSelectionAspectRatio)selectedIndex;

        UpdateCaptureSavePreference(
            "settings.center-aspect-ratio",
            "Center aspect ratio",
            previous,
            selected,
            value => _settingsService.Settings.CenterSelectionAspectRatio = value,
            value => CenterAspectRatioCombo.SelectedIndex = (int)value,
            () => CenterAspectRatioCombo.SelectedIndex = selectedIndex);
    }

    private void SaveToFileCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressCaptureSavePreferenceChange) return;

        var previous = _settingsService.Settings.SaveToFile;
        var selected = SaveToFileCheck.IsChecked == true;
        UpdateCaptureSavePreference(
            "settings.save-to-file",
            "Save screenshots",
            previous,
            selected,
            value => _settingsService.Settings.SaveToFile = value,
            value =>
            {
                SaveToFileCheck.IsChecked = value;
                SaveDirPanel.Visibility = value ? Visibility.Visible : Visibility.Collapsed;
            },
            () => SaveDirPanel.Visibility = selected ? Visibility.Visible : Visibility.Collapsed);
    }

    private void AskFileNameCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressCaptureSavePreferenceChange) return;

        var previous = _settingsService.Settings.AskForFileNameOnSave;
        var selected = AskFileNameCheck.IsChecked == true;
        UpdateCaptureSavePreference(
            "settings.ask-file-name",
            "Ask for file name",
            previous,
            selected,
            value => _settingsService.Settings.AskForFileNameOnSave = value,
            value => AskFileNameCheck.IsChecked = value);
    }

    private void LoadFileNameTemplate(string currentTemplate)
    {
        FileNameTemplateBox.Text = currentTemplate;
        UpdateFileNameTemplatePreview(currentTemplate);
    }

    private void SetSaveDirectoryPath(string path)
    {
        var value = string.IsNullOrWhiteSpace(path) ? "" : path;
        SaveDirBox.Text = value;
        AutomationProperties.SetHelpText(
            SaveDirBox,
            string.IsNullOrWhiteSpace(value)
                ? "No save folder selected."
                : $"Current save folder: {value}");
    }

    private void FileNameTemplateBox_TextChanged(object sender, TextChangedEventArgs e)
    {
        if (!IsLoaded || _suppressCaptureSavePreferenceChange) return;

        var previous = _settingsService.Settings.FileNameTemplate;
        var template = FileNameTemplateBox.Text;
        UpdateCaptureSavePreference(
            "settings.file-name-template",
            "File name pattern",
            previous,
            template,
            value => _settingsService.Settings.FileNameTemplate = value,
            value =>
            {
                FileNameTemplateBox.Text = value;
                UpdateFileNameTemplatePreview(value);
            },
            () => UpdateFileNameTemplatePreview(template));
    }

    private void UpdateCaptureSavePreference<T>(
        string diagnosticKey,
        string label,
        T previous,
        T current,
        Action<T> setValue,
        Action<T> restoreUi,
        Action? applyCurrentUi = null,
        bool notifyHotkeyChanged = false,
        Action<T>? applyRuntime = null)
    {
        try
        {
            setValue(current);
            if (applyCurrentUi != null)
            {
                _suppressCaptureSavePreferenceChange = true;
                try
                {
                    applyCurrentUi();
                }
                finally
                {
                    _suppressCaptureSavePreferenceChange = false;
                }
            }

            _settingsService.Save();
            SetCaptureSavePreferenceStatus(string.Empty);
            applyRuntime?.Invoke(current);
            if (notifyHotkeyChanged)
                HotkeyChanged?.Invoke();
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError(diagnosticKey, ex);
            setValue(previous);
            try
            {
                _settingsService.Save();
            }
            catch (Exception rollbackEx)
            {
                AppDiagnostics.LogError($"{diagnosticKey}-rollback", rollbackEx);
            }

            _suppressCaptureSavePreferenceChange = true;
            try
            {
                restoreUi(previous);
            }
            finally
            {
                _suppressCaptureSavePreferenceChange = false;
            }

            applyRuntime?.Invoke(previous);
            ShowCaptureSavePreferenceFailed(label, ex);
        }
    }

    private void ShowCaptureSavePreferenceFailed(string label, Exception ex)
    {
        SetCaptureSavePreferenceStatus(LocalizationService.Format("{0} change was not saved. Previous setting restored.", label));
        ToastWindow.ShowError(
            $"{label} failed",
            $"The previous capture setting was restored. Check Settings -> Capture and try again.\n{ex.Message}");
    }

    private void SetCaptureSavePreferenceStatus(string message)
    {
        CaptureSavePreferenceStatusText.Text = message;
        CaptureSavePreferenceStatusText.Visibility = string.IsNullOrWhiteSpace(message)
            ? Visibility.Collapsed
            : Visibility.Visible;
    }

    private void UpdateFileNameTemplatePreview(string template)
    {
        if (FileNameTemplatePreviewText is null)
            return;

        FileNameTemplatePreviewText.Text = LocalizationService.Format("Preview: {0}.png", LocalizationService.AsCode(Helpers.FileNameTemplate.FormatExample(template)));
    }

    private void LoadFileNameTokenButtons()
    {
        FileNameTokenPanel.Children.Clear();
        foreach (var (token, label) in FileNameTokens)
        {
            var button = new System.Windows.Controls.Button
            {
                Content = token,
                ToolTip = $"Insert {label} token",
                Height = 32,
                MinWidth = 0,
                Padding = new Thickness(8, 0, 8, 0),
                Margin = new Thickness(0, 0, 8, 8),
                Tag = token,
            };
            LocalizationService.SetIsLeftToRight(button, true);
            AutomationProperties.SetName(button, $"Insert {label} token");
            AutomationProperties.SetHelpText(button, token);
            button.Click += FileNameTokenButton_Click;
            FileNameTokenPanel.Children.Add(button);
        }
    }

    private void FileNameTokenButton_Click(object sender, RoutedEventArgs e)
    {
        if (sender is not System.Windows.Controls.Button { Tag: string token })
            return;

        var box = FileNameTemplateBox;
        var text = box.Text ?? "";
        var start = Math.Clamp(box.SelectionStart, 0, text.Length);
        var length = Math.Clamp(box.SelectionLength, 0, text.Length - start);
        var insert = NeedsLeadingSeparator(text, start) ? "-" + token : token;

        box.Text = text.Remove(start, length).Insert(start, insert);
        box.Focus();
        box.SelectionStart = start + insert.Length;
        box.SelectionLength = 0;
    }

    private void FileNameTemplateBox_PreviewKeyDown(object sender, System.Windows.Input.KeyEventArgs e)
    {
        if (sender is not System.Windows.Controls.TextBox box || box.SelectionLength > 0)
            return;

        var text = box.Text ?? "";
        var caret = box.SelectionStart;
        var range = e.Key switch
        {
            Key.Back => FindTokenRangeBeforeCaret(text, caret),
            Key.Delete => FindTokenRangeAfterCaret(text, caret),
            _ => null
        };

        if (range is not { } tokenRange)
            return;

        box.Text = text.Remove(tokenRange.Start, tokenRange.Length);
        box.SelectionStart = tokenRange.Start;
        box.SelectionLength = 0;
        e.Handled = true;
    }

    private static bool NeedsLeadingSeparator(string text, int insertionIndex)
        => insertionIndex > 0
            && !char.IsWhiteSpace(text[insertionIndex - 1])
            && text[insertionIndex - 1] is not '_' and not '-' and not '.' and not '(';

    private static RangeSpec? FindTokenRangeBeforeCaret(string text, int caret)
    {
        foreach (var (token, _) in FileNameTokens)
        {
            var start = caret - token.Length;
            if (start >= 0 && string.Equals(text.Substring(start, token.Length), token, StringComparison.OrdinalIgnoreCase))
                return new RangeSpec(start, token.Length);
        }

        return null;
    }

    private static RangeSpec? FindTokenRangeAfterCaret(string text, int caret)
    {
        foreach (var (token, _) in FileNameTokens)
        {
            if (caret + token.Length <= text.Length && string.Equals(text.Substring(caret, token.Length), token, StringComparison.OrdinalIgnoreCase))
                return new RangeSpec(caret, token.Length);
        }

        return null;
    }

    private sealed record RangeSpec(int Start, int Length);

    private void MonthlyFoldersCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressCaptureSavePreferenceChange) return;

        var previous = _settingsService.Settings.SaveInMonthlyFolders;
        var selected = MonthlyFoldersCheck.IsChecked == true;
        UpdateCaptureSavePreference(
            "settings.monthly-folders",
            "Monthly folders",
            previous,
            selected,
            value => _settingsService.Settings.SaveInMonthlyFolders = value,
            value => MonthlyFoldersCheck.IsChecked = value);
    }

    private void BrowseButton_Click(object sender, RoutedEventArgs e)
    {
        var dlg = new System.Windows.Forms.FolderBrowserDialog
        {
            Description = "Choose save folder",
            SelectedPath = _settingsService.Settings.SaveDirectory,
            ShowNewFolderButton = true
        };
        if (dlg.ShowDialog() == System.Windows.Forms.DialogResult.OK)
        {
            var previous = _settingsService.Settings.SaveDirectory;
            var selectedPath = dlg.SelectedPath;
            UpdateCaptureSavePreference(
                "settings.save-directory",
                "Save folder",
                previous,
                selectedPath,
                value => _settingsService.Settings.SaveDirectory = value,
                SetSaveDirectoryPath,
                () => SetSaveDirectoryPath(selectedPath));
        }
    }

    private void StartWithWindowsCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressStartWithWindowsChange) return;
        bool on = StartWithWindowsCheck.IsChecked == true;
        bool previous = _settingsService.Settings.StartWithWindows;

        try
        {
            UninstallService.SetStartupEntry(on);
            _settingsService.Settings.StartWithWindows = on;
            _settingsService.Save();
            SetStartupPreferenceStatus(string.Empty);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError("settings.start-with-windows", ex);
            try
            {
                UninstallService.SetStartupEntry(previous);
            }
            catch (Exception rollbackEx)
            {
                AppDiagnostics.LogError("settings.start-with-windows-rollback", rollbackEx);
            }

            _settingsService.Settings.StartWithWindows = previous;
            try
            {
                _settingsService.Save();
            }
            catch (Exception rollbackEx)
            {
                AppDiagnostics.LogError("settings.start-with-windows-save-rollback", rollbackEx);
            }

            _suppressStartWithWindowsChange = true;
            try
            {
                StartWithWindowsCheck.IsChecked = previous;
            }
            finally
            {
                _suppressStartWithWindowsChange = false;
            }

            ShowStartupPreferenceFailed(ex);
        }
    }

    private void ShowStartupPreferenceFailed(Exception ex)
    {
        SetStartupPreferenceStatus("Startup setting change was not saved. Previous setting restored.");
        ToastWindow.ShowError(
            "Startup setting failed",
            $"The previous startup setting was restored. Check Settings -> General and try again.\n{ex.Message}");
    }

    private void CreateStartMenuShortcutCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressStartMenuShortcutChange) return;
        bool enabled = CreateStartMenuShortcutCheck.IsChecked == true;
        bool previous = _settingsService.Settings.CreateStartMenuShortcut;

        try
        {
            UninstallService.SetStartMenuShortcut(enabled);
            _settingsService.Settings.CreateStartMenuShortcut = enabled;
            _settingsService.Save();
            SetStartupPreferenceStatus(string.Empty);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError("settings.start-menu-shortcut", ex);
            try { UninstallService.SetStartMenuShortcut(previous); }
            catch (Exception rollbackEx) { AppDiagnostics.LogError("settings.start-menu-shortcut-rollback", rollbackEx); }

            _settingsService.Settings.CreateStartMenuShortcut = previous;
            try { _settingsService.Save(); }
            catch (Exception rollbackEx) { AppDiagnostics.LogError("settings.start-menu-shortcut-save-rollback", rollbackEx); }

            _suppressStartMenuShortcutChange = true;
            try { CreateStartMenuShortcutCheck.IsChecked = previous; }
            finally { _suppressStartMenuShortcutChange = false; }

            SetStartupPreferenceStatus("Start Menu shortcut change was not saved. Previous setting restored.");
            ToastWindow.ShowError("Shortcut setting failed", $"The previous shortcut setting was restored.\n{ex.Message}");
        }
    }

    private void AutoUpdateCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressUpdatePreferenceChange) return;

        var previous = _settingsService.Settings.AutoCheckForUpdates;
        var selected = AutoUpdateCheck.IsChecked == true;
        UpdateUpdatePreference(
            "settings.auto-update",
            "Auto update checks",
            previous,
            selected,
            value => _settingsService.Settings.AutoCheckForUpdates = value,
            value => AutoUpdateCheck.IsChecked = value);
    }

    private void UpdateUpdatePreference<T>(
        string diagnosticKey,
        string label,
        T previous,
        T current,
        Action<T> setValue,
        Action<T> restoreUi)
    {
        try
        {
            setValue(current);
            _settingsService.Save();
            SetUpdatePreferenceStatus(string.Empty);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError(diagnosticKey, ex);
            setValue(previous);
            try
            {
                _settingsService.Save();
            }
            catch (Exception rollbackEx)
            {
                AppDiagnostics.LogError($"{diagnosticKey}-rollback", rollbackEx);
            }

            _suppressUpdatePreferenceChange = true;
            try
            {
                restoreUi(previous);
            }
            finally
            {
                _suppressUpdatePreferenceChange = false;
            }

            ShowUpdatePreferenceFailed(label, ex);
        }
    }

    private void ShowUpdatePreferenceFailed(string label, Exception ex)
    {
        SetUpdatePreferenceStatus(LocalizationService.Format("{0} change was not saved. Previous setting restored.", label));
        ToastWindow.ShowError(
            $"{label} failed",
            $"The previous update setting was restored. Check Settings -> About and try again.\n{ex.Message}");
    }

    private void SetUpdatePreferenceStatus(string message)
    {
        AboutPreferenceStatusText.Text = message;
        AboutPreferenceStatusText.Visibility = string.IsNullOrWhiteSpace(message)
            ? Visibility.Collapsed
            : Visibility.Visible;
    }

    private void SetStartupPreferenceStatus(string message)
    {
        StartupPreferenceStatusText.Text = message;
        StartupPreferenceStatusText.Visibility = string.IsNullOrWhiteSpace(message)
            ? Visibility.Collapsed
            : Visibility.Visible;
    }

    private void CaptureFormatCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded || _suppressCaptureSavePreferenceChange) return;

        var previous = _settingsService.Settings.CaptureImageFormat;
        var selected = (CaptureImageFormat)CaptureFormatCombo.SelectedIndex;
        UpdateCaptureSavePreference(
            "settings.capture-format",
            "Capture format",
            previous,
            selected,
            value => _settingsService.Settings.CaptureImageFormat = value,
            value =>
            {
                CaptureFormatCombo.SelectedIndex = (int)value;
                _historyService.CaptureImageFormat = value;
                UpdateCaptureFormatControls();
            },
            () =>
            {
                _historyService.CaptureImageFormat = selected;
                CaptureOutputService.ForNewCapture(selected); // gets the part for WebP ready
                UpdateCaptureFormatControls();
            });
    }

    private void JpegQualityCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded || _suppressCaptureSavePreferenceChange) return;
        var selected = JpegQualityCombo.SelectedItem as ComboBoxItem;
        var tag = selected?.Tag?.ToString();
        var quality = int.TryParse(tag, out var value) ? value : 85;
        var previous = _settingsService.Settings.JpegQuality;
        var selectedIndex = JpegQualityCombo.SelectedIndex;
        UpdateCaptureSavePreference(
            "settings.jpeg-quality",
            "JPG quality",
            previous,
            quality,
            value => _settingsService.Settings.JpegQuality = value,
            value =>
            {
                JpegQualityCombo.SelectedIndex = value switch
                {
                    >= 95 => 0,
                    >= 90 => 1,
                    >= 85 => 2,
                    >= 75 => 3,
                    _ => 4
                };
                _historyService.JpegQuality = value;
            },
            () =>
            {
                JpegQualityCombo.SelectedIndex = selectedIndex;
                _historyService.JpegQuality = quality;
            });
    }

    private void CaptureSizeCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded || _suppressCaptureSavePreferenceChange) return;
        var selected = CaptureSizeCombo.SelectedItem as ComboBoxItem;
        var tag = selected?.Tag?.ToString();
        var maxLongEdge = int.TryParse(tag, out var value) ? value : 0;
        var previous = _settingsService.Settings.CaptureMaxLongEdge;
        var selectedIndex = CaptureSizeCombo.SelectedIndex;
        UpdateCaptureSavePreference(
            "settings.capture-size",
            "Max image size",
            previous,
            maxLongEdge,
            value => _settingsService.Settings.CaptureMaxLongEdge = value,
            value => CaptureSizeCombo.SelectedIndex = value switch
            {
                2160 => 1,
                1440 => 2,
                1080 => 3,
                720 => 4,
                480 => 5,
                _ => 0
            },
            () => CaptureSizeCombo.SelectedIndex = selectedIndex);
    }
}
