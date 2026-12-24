using System.IO;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Media;
using OddSnap.Helpers;
using OddSnap.Models;
using OddSnap.Services;
using Button = System.Windows.Controls.Button;
using CheckBox = System.Windows.Controls.CheckBox;
using ComboBox = System.Windows.Controls.ComboBox;
using ComboBoxItem = System.Windows.Controls.ComboBoxItem;
using MediaBrush = System.Windows.Media.Brush;
using MediaColor = System.Windows.Media.Color;

namespace OddSnap.UI;

public partial class SettingsWindow
{
    private bool? _appliedThemeIsDark;

    private void ApplyThemeColors()
    {
        Theme.Refresh();
        _appliedThemeIsDark = Theme.IsDark;
        Theme.ApplyTo(Application.Current.Resources);
        // Surfaces use the app-wide brushes, which follow the Windows 11 theme
        // (see Theme.ApplyTo), so this window matches the controls inside it.
        OuterBorder.SetResourceReference(Border.BackgroundProperty, "ThemeWindowBackgroundBrush");
        ApplyNativeSettingsFrame();
        Icon = AppLogo.Icon;
        SidebarLogo.Source = AppLogo.Picture;
        MenuChanged();
        WhenPageBuilt(AboutPanelPage, "logo", () => AboutLogo.Source = AppLogo.Picture);
        RefreshComboOptions();
        SetResourceReference(ForegroundProperty, "ThemeTextPrimaryBrush");
        UiScale.ApplyToWindow(this, OuterBorder, scaleWindowBounds: true);

        ApplyThemeToVisualTree(OuterBorder);
        UpdateSectionIcons();
        WhenPageBuilt(ToastPanelPage, "theme", RefreshToastButtonLayoutDesigner);
    }

    private void UpdateSectionIcons()
    {
        var iconColor = Theme.IsDark
            ? System.Drawing.Color.FromArgb(160, 255, 255, 255)
            : System.Drawing.Color.FromArgb(170, 0, 0, 0);

        _ = iconColor;
    }

    private void ApplyThemeToVisualTree(DependencyObject root)
    {
        for (int i = 0; i < VisualTreeHelper.GetChildrenCount(root); i++)
        {
            var child = VisualTreeHelper.GetChild(root, i);

            // Text boxes, dropdowns and buttons are themed by the Windows 11 (WPF-UI) styles;
            // overriding their brushes here broke those templates.
            switch (child)
            {
                case CheckBox checkBox:
                    checkBox.SetResourceReference(System.Windows.Controls.Control.ForegroundProperty, "ThemeTextPrimaryBrush");
                    break;
            }

            ApplyThemeToVisualTree(child);
        }
    }

    /// <summary>The settings as they are now, for a page that is filled in later.</summary>
    private AppSettings Settings => _settingsService.Settings;

    /// <summary>It can also be turned on and off in Windows Settings and Task Manager.</summary>
    private void LoadPackagedStartup(AppSettings settings)
    {
        StartMenuShortcutCard.Visibility = Visibility.Collapsed;
        try
        {
            settings.StartWithWindows = PackagedApp.StartsWithWindows();
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("settings.packaged-startup", ex.Message, ex);
        }
    }

    /// <summary>Settings about something that only Windows has are not shown on macOS and Linux.</summary>
    partial void HideWhatIsNotHere();
    partial void HideWhatIsNotHereWhenCapturing();

    private void LoadSettings()
    {
        var s = _settingsService.Settings;
        if (string.Equals(s.InterfaceLanguage, LocalizationService.DefaultLanguageCode, StringComparison.OrdinalIgnoreCase) &&
            string.Equals(LocalizationService.ResolveLanguageCode(LocalizationService.AutoLanguageCode), LocalizationService.DefaultLanguageCode, StringComparison.OrdinalIgnoreCase))
        {
            s.InterfaceLanguage = LocalizationService.AutoLanguageCode;
            _settingsService.Save();
        }

        // General is always built; every other page is filled in once it is (see SettingsWindow.PageFill.cs).
        PopulateInterfaceLanguageOptions();
        SelectInterfaceLanguage(s.InterfaceLanguage);
        if (PackagedApp.IsPackaged)
            LoadPackagedStartup(s);
        StartWithWindowsCheck.IsChecked = s.StartWithWindows;
        CreateStartMenuShortcutCheck.IsChecked = s.CreateStartMenuShortcut;
        MuteSoundsCheck.IsChecked = s.MuteSounds;
        DisableAnimationsCheck.IsChecked = s.DisableAnimations;
        SelectUiScale(s.UiScale);
        SelectSoundPackInCombo(s.SoundPack);
        UpdateSoundPackUi();
        HideWhatIsNotHere();

        WhenPageBuilt(CapturePanelPage, "settings", () =>
        {
            DefaultCaptureModeCombo.SelectedIndex = Settings.DefaultCaptureMode switch
            {
                CaptureMode.Center => 1,
                CaptureMode.Freeform => 2,
                _ => 0
            };
            CenterAspectRatioCombo.SelectedIndex = Enum.IsDefined(typeof(CenterSelectionAspectRatio), Settings.CenterSelectionAspectRatio)
                ? (int)Settings.CenterSelectionAspectRatio
                : 0;
            SetAfterCaptureChecks(Settings.AfterCapture);
            RevealAfterCaptureCheck.IsChecked = Settings.RevealAfterCapture;
            SmoothFreehandCheck.IsChecked = Settings.SmoothFreehand;
            SaveToFileCheck.IsChecked = Settings.SaveToFile;
            CaptureFormatCombo.SelectedIndex = (int)Settings.CaptureImageFormat;
            JpegQualityCombo.SelectedIndex = Settings.JpegQuality switch
            {
                >= 95 => 0,
                >= 90 => 1,
                >= 85 => 2,
                >= 75 => 3,
                _ => 4
            };
            CaptureSizeCombo.SelectedIndex = Settings.CaptureMaxLongEdge switch
            {
                2160 => 1,
                1440 => 2,
                1080 => 3,
                720 => 4,
                480 => 5,
                _ => 0
            };
            SetSaveDirectoryPath(Settings.SaveDirectory);
            SaveDirPanel.Visibility = Settings.SaveToFile ? Visibility.Visible : Visibility.Collapsed;
            ShowRecentCapturesCheck.IsChecked = Settings.ShowRecentCapturesAfterCapture;
            ShowRecentCapturesCheck.IsEnabled = Settings.SaveHistory;
            OpenEditorAfterCaptureCheck.IsChecked = Settings.OpenEditorAfterCapture;
            KeepDrawingsCheck.IsChecked = Settings.KeepDrawingsChangeable;
            FastCaptureCheck.IsChecked = Settings.FastCapture;
            LoadPrivateInfoSettings();
            CrosshairGuidesCheck.IsChecked = Settings.ShowCrosshairGuides;
            ShowCaptureMagnifierCheck.IsChecked = Settings.ShowCaptureMagnifier;
            OverlayAllMonitorsCheck.IsChecked = Settings.OverlayCaptureAllMonitors;
            HdrCaptureCompatibleModeCheck.IsChecked = Settings.HdrCaptureCompatibleMode;
            HideWhatIsNotHereWhenCapturing();
            AskFileNameCheck.IsChecked = Settings.AskForFileNameOnSave;
            MonthlyFoldersCheck.IsChecked = Settings.SaveInMonthlyFolders;
            LoadFileNameTokenButtons();
            LoadFileNameTemplate(Settings.FileNameTemplate);
            CaptureDockSideCombo.SelectedIndex = (int)Settings.CaptureDockSide;
            ScrollingCaptureModeCombo.SelectedIndex = Enum.IsDefined(typeof(ScrollingCaptureMode), Settings.ScrollingCaptureMode)
                ? (int)Settings.ScrollingCaptureMode
                : 0;
            WindowDetectionCombo.SelectedIndex = (int)Settings.WindowDetection;
            ShowCursorCheck.IsChecked = Settings.ShowCursor;
            ShowOddSnapUiInScreenshotsCheck.IsChecked = Settings.ShowOddSnapUiInScreenshots;
            AnnotationStrokeShadowCheck.IsChecked = Settings.AnnotationStrokeShadow;
            AdjustScreenshotAreaCheck.IsChecked = Settings.AdjustScreenshotArea;
            CaptureDelayCombo.SelectedIndex = Settings.CaptureDelaySeconds switch { 3 => 1, 5 => 2, 10 => 3, _ => 0 };
            SelectComboByTag(MaxScreenshotCombo, Settings.MaxScreenshotMegabytes.ToString(System.Globalization.CultureInfo.InvariantCulture));
            TryLoadSettingsSection("settings.load-backdrop", LoadBackdropSettings);
            TryLoadSettingsSection("settings.update-capture-format-controls", UpdateCaptureFormatControls);
        });

        WhenPageBuilt(AboutPanelPage, "settings", () =>
        {
            TrayLeftClickActionCombo.SelectedIndex = Enum.IsDefined(typeof(TrayIconAction), Settings.TrayLeftClickAction)
                ? (int)Settings.TrayLeftClickAction
                : 0;
            AutoUpdateCheck.IsChecked = Settings.AutoCheckForUpdates;
            WriteDiagnosticLogsCheck.IsChecked = Settings.WriteDiagnosticLogs;
            if (PackagedApp.IsPackaged)
                AutoUpdateCard.Visibility = ReleasesAction.Visibility = Visibility.Collapsed;
            VersionText.Text = $"OddSnap {UpdateService.GetCurrentVersionLabel()}";
        });

        WhenPageBuilt(HistoryPanelPage, "settings", () =>
        {
            SaveHistoryCheck.IsChecked = Settings.SaveHistory;
            HistoryRetentionCombo.SelectedIndex = (int)Settings.HistoryRetention;
            RecycleClearedFilesCheck.IsChecked = Settings.HistoryRetentionRecyclesFiles;
            ImageSearchFileNameCheck.IsChecked = (Settings.ImageSearchSources & ImageSearchSourceOptions.FileName) != 0;
            ImageSearchOcrCheck.IsChecked = (Settings.ImageSearchSources & ImageSearchSourceOptions.OcrText) != 0;
            ImageSearchExactMatchCheck.IsChecked = Settings.ImageSearchExactMatch;
            ShowImageSearchBarCheck.IsChecked = Settings.ShowImageSearchBar;
            ShowImageSearchDiagnosticsCheck.IsChecked = Settings.ShowImageSearchDiagnostics;
            AutoIndexImagesCheck.IsChecked = Settings.AutoIndexImages;
        });

        WhenPageBuilt(OcrPanelPage, "settings", () =>
        {
            TryLoadSettingsSection("settings.load-ocr-languages", LoadOcrLanguageOptions);
            OcrAutoCopyCheck.IsChecked = Settings.OcrAutoCopyToClipboard;
        });

        WhenPageBuilt(HotkeysPanelPage, "settings", () =>
        {
            ShowToolNumberBadgesCheck.IsChecked = Settings.ShowToolNumberBadges;
            LoadToolbarLayoutDesigner();
        });

        WhenPageBuilt(ToastPanelPage, "settings", () =>
        {
            ToastPositionCombo.SelectedIndex = (int)Settings.ToastPosition;
            AutoPinPreviewsCheck.IsChecked = Settings.AutoPinPreviews;
            ShowStartupNotificationCheck.IsChecked = Settings.ShowStartupNotification;
            ShowNewsAfterUpdateCheck.IsChecked = Settings.ShowNewsAfterUpdate;
            ClosePreviewAfterCopyCheck.IsChecked = Settings.ClosePreviewAfterCopy;
            double dur = Settings.ToastDurationSeconds;
            ToastDurationCombo.SelectedIndex = dur switch { 1.5 => 0, 2.0 => 1, 2.5 => 2, 3.0 => 3, 4.0 => 4, 5.0 => 5, _ => 2 };
            ToastFadeOutCheck.IsChecked = Settings.ToastFadeOutEnabled;
            double fadeDur = Settings.ToastFadeOutSeconds;
            ToastFadeDurationCombo.SelectedIndex = fadeDur switch { 1.0 => 0, 2.0 => 1, 3.0 => 2, 5.0 => 3, _ => 2 };
            var fadeDurationVisibility = Settings.ToastFadeOutEnabled ? Visibility.Visible : Visibility.Collapsed;
            ToastFadeDurationSeparator.Visibility = fadeDurationVisibility;
            ToastFadeDurationRow.Visibility = fadeDurationVisibility;
            LoadToastButtonLayoutDesigner();
        });

        _recordingDevicesListed = false; // listed when the Recording page is shown
        WhenPageBuilt(RecordingPanelPage, "settings", () =>
        {
            RecordingFormatCombo.SelectedIndex = (int)Settings.RecordingFormat;
            RecordingQualityCombo.SelectedIndex = (int)Settings.RecordingQuality;
            SelectRecordingFps(Settings.RecordingFormat == RecordingFormat.GIF ? Settings.GifFps : Settings.RecordingFps);
            RecordMicCheck.IsChecked = Settings.RecordMicrophone;
            RecordDesktopAudioCheck.IsChecked = Settings.RecordDesktopAudio;
            TryLoadSettingsSection("settings.load-webcam", LoadWebcamSettings);
            TryLoadSettingsSection("settings.load-recording-extras", LoadRecordingExtras);
            TryLoadSettingsSection("settings.update-recording-format-visibility", UpdateRecordingFormatVisibility);
        });

        WhenPageBuilt(UploadsPanelPage, "settings", () =>
        {
            SelectUploadDestByTag((int)Settings.ImageUploadDestination);
            AutoUploadScreenshotsCheck.IsChecked = Settings.AutoUploadScreenshots;
            AutoUploadGifsCheck.IsChecked = Settings.AutoUploadGifs;
            AutoUploadVideosCheck.IsChecked = Settings.AutoUploadVideos;
            TryLoadSettingsSection("settings.load-upload-settings", () => LoadUploadSettingsIntoUi(Settings.ImageUploadSettings));
            UpdateUploadSettingsVisibility();
        });

        WhenPageBuilt(StickerSettingsPanelPage, "settings", () =>
            TryLoadSettingsSection("settings.load-sticker-settings", () => LoadStickerSettingsIntoUi(Settings.StickerUploadSettings)));

        if (HistoryTab.IsChecked == true)
        {
            TryLoadSettingsSection("settings.schedule-history-tab-load", () => ScheduleHistoryTabLoad());
        }

        ApplyLocalization();
    }

    private static void TryLoadSettingsSection(string logKey, Action action)
    {
        try
        {
            action();
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError(logKey, ex);
        }
    }

    internal static readonly (string id, string label, char icon)[] ExtraTools =
        ToolListBuilder.ExtraTools;

    private void PopulateInterfaceLanguageOptions()
    {
        InterfaceLanguageCombo.Items.Clear();
        var autoLanguageItem = new ComboBoxItem
        {
            // English source text; ApplyTo localizes it and the tooltip.
            Content = "Auto (system language)",
            Tag = LocalizationService.AutoLanguageCode,
            ToolTip = "Uses Windows language when OddSnap has translations for it.",
        };
        AutomationProperties.SetName(autoLanguageItem, "Auto interface language");
        AutomationProperties.SetHelpText(autoLanguageItem, "Use the Windows language when OddSnap has app translations for it.");
        InterfaceLanguageCombo.Items.Add(autoLanguageItem);

        foreach (var language in LocalizationService.Languages)
        {
            bool available = LocalizationService.HasInterfaceTranslations(language.Code);
            // Language names are data, not prose: "English" and "繁體中文" must
            // stay in their own script whatever the UI language is. Wrapping
            // them in a TextBlock keeps LocalizationService.ApplyTo from
            // treating the name as a translatable string, which would turn
            // "English" into its Chinese translation.
            var label = string.Equals(language.EnglishName, language.NativeName, StringComparison.OrdinalIgnoreCase)
                ? language.EnglishName
                : $"{language.EnglishName} - {language.NativeName}";

            var item = new ComboBoxItem
            {
                // Language names are data and must never be translated. The
                // tooltip is prose built from a template; the whole list is
                // rebuilt by ApplyLocalization on a language change, so the
                // finished sentence only ever needs the current language.
                Content = available ? label : $"{label} (not translated yet)",
                Tag = language.Code,
                IsEnabled = available,
                ToolTip = available
                    ? string.Format(LocalizationService.Translate("Use {0} for the OddSnap interface."), label)
                    : LocalizationService.Translate("This language is recognized, but OddSnap does not have app translations for it yet."),
            };
            // Keep ApplyTo away from the language name itself.
            LocalizationService.SetSkipContentLocalization(item, true);
            AutomationProperties.SetName(item, string.Format(LocalizationService.Translate("{0} interface language"), label));
            AutomationProperties.SetHelpText(item, available
                ? string.Format(LocalizationService.Translate("Use {0} for OddSnap menus, settings, and prompts."), label)
                : string.Format(LocalizationService.Translate("{0} is recognized, but OddSnap does not have app translations for it yet."), label));
            InterfaceLanguageCombo.Items.Add(item);
        }
    }

    private void ShowToolNumberBadgesCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressGeneralPreferenceChange) return;

        var previous = _settingsService.Settings.ShowToolNumberBadges;
        var selected = ShowToolNumberBadgesCheck.IsChecked == true;
        UpdateGeneralPreference(
            "settings.tool-number-badges",
            "Tool number badges",
            previous,
            selected,
            value => _settingsService.Settings.ShowToolNumberBadges = value,
            value => ShowToolNumberBadgesCheck.IsChecked = value);
    }

    private void SelectInterfaceLanguage(string languageCode)
    {
        var normalized = LocalizationService.NormalizeLanguageSetting(languageCode);
        foreach (var item in InterfaceLanguageCombo.Items.OfType<ComboBoxItem>())
        {
            if (string.Equals(item.Tag?.ToString(), normalized, StringComparison.OrdinalIgnoreCase))
            {
                InterfaceLanguageCombo.SelectedItem = item;
                return;
            }
        }

        InterfaceLanguageCombo.SelectedIndex = 0;
    }

    private void InterfaceLanguageCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded || _suppressGeneralPreferenceChange) return;
        var selected = InterfaceLanguageCombo.SelectedItem as ComboBoxItem;
        var languageCode = selected?.Tag?.ToString() ?? LocalizationService.AutoLanguageCode;
        if (!string.Equals(languageCode, LocalizationService.AutoLanguageCode, StringComparison.OrdinalIgnoreCase) &&
            !LocalizationService.HasInterfaceTranslations(languageCode))
        {
            ToastWindow.Show("Language not available", "OddSnap does not have translations for that language yet.");
            SelectInterfaceLanguage(_settingsService.Settings.InterfaceLanguage);
            return;
        }

        var previous = _settingsService.Settings.InterfaceLanguage;
        var normalized = LocalizationService.NormalizeLanguageSetting(languageCode);
        UpdateGeneralPreference(
            "settings.interface-language",
            "Interface language",
            previous,
            normalized,
            value => _settingsService.Settings.InterfaceLanguage = value,
            SelectInterfaceLanguage,
            _ =>
            {
                ApplyLocalization();
                LocalizationChanged?.Invoke();
            });
    }

    private void ApplyLocalization()
    {
        LocalizationService.ApplyCurrentCulture(_settingsService.Settings.InterfaceLanguage);

        // The language list is composed from a template, and ApplyTo cannot
        // re-run string.Format, so it has to be built again for the tooltips to
        // follow a language change. Rebuilding raises SelectionChanged, which
        // itself calls back into this method, so suppress that while we work.
        var wasSuppressed = _suppressGeneralPreferenceChange;
        _suppressGeneralPreferenceChange = true;
        try
        {
            PopulateInterfaceLanguageOptions();
            SelectInterfaceLanguage(_settingsService.Settings.InterfaceLanguage);
        }
        finally
        {
            _suppressGeneralPreferenceChange = wasSuppressed;
        }

        LocalizationService.ApplyTo(this, _settingsService.Settings.InterfaceLanguage);
        InvalidateSearchIndex();

        // Combo item tooltips are formatted from templates ("Open {0} after a
        // capture"), so ApplyTo cannot re-translate the formatted result. Rebuild
        // them from the remembered English source instead.
        RefreshComboItemLocalization();
        RefreshComboOptions();

        // History cards store pre-formatted strings (relative times such as
        // "29m ago", file sizes, counts). Those cannot be re-translated by
        // ApplyTo because the formatted value is not a lookup key, so the
        // caches have to be dropped and the cards rebuilt in the new language.
        ResetHistoryCachesForLanguageChange();

        // Several panels build their content in code and the page title is a
        // runtime assignment, so re-run the tab selection to refresh anything
        // ApplyTo could not reach on its own.
        ApplyMainTabSelection();
    }

    /// <summary>
    /// Drops every cached history view model so relative timestamps and other
    /// pre-formatted labels are recomputed with the newly selected language.
    /// </summary>
    private void ResetHistoryCachesForLanguageChange()
    {
        InvalidateHistoryCategoryCaches();
        ResetMaterializedImageHistory();
        _historyImageCacheReady = false; // or History would show the emptied list
    }

    /// <summary>
    /// Rebuilds every combo item tooltip and accessibility string from its
    /// remembered English source. Called on a language change, because those
    /// strings are produced by <c>string.Format</c> and therefore cannot be
    /// matched against the translation table.
    /// </summary>
    private void RefreshComboItemLocalization() => RefreshComboItemLocalization(this);

    private void RefreshComboItemLocalization(DependencyObject root)
    {
        foreach (var item in EnumerateComboItemsWithSource(root))
        {
            if (SettingsComboSource.Get(item) is not { } source)
                continue;

            if (source.Payload is Services.UploadDestination destination)
            {
                ApplyUploadDestinationItemMetadata(item, destination, source.Text, source.ForLensUpload);
                continue;
            }

            ApplySettingsComboItemMetadata(item);
        }
    }

    /// <summary>
    /// Walks the visual tree looking for <see cref="T:System.Windows.Controls.ComboBox"/> controls and
    /// yields the items that carry a <see cref="SettingsComboItemSource"/>.
    /// Combo items live inside the combo box's own popup, so they are not
    /// reachable by a plain tree walk of the items themselves.
    /// </summary>
    private static IEnumerable<ComboBoxItem> EnumerateComboItemsWithSource(DependencyObject root)
    {
        var stack = new Stack<DependencyObject>();
        stack.Push(root);

        while (stack.Count > 0)
        {
            var current = stack.Pop();

            if (current is ComboBox combo)
            {
                foreach (var raw in combo.Items)
                {
                    if (raw is ComboBoxItem item && SettingsComboSource.Get(item) is not null)
                        yield return item;
                }
            }

            int count;
            try { count = System.Windows.Media.VisualTreeHelper.GetChildrenCount(current); }
            catch { count = 0; }

            for (var i = 0; i < count; i++)
            {
                try { stack.Push(System.Windows.Media.VisualTreeHelper.GetChild(current, i)); }
                catch { }
            }
        }
    }

    private void SelectUiScale(double scale)
    {
        var normalized = UiScale.Normalize(scale);
        foreach (var item in UiScaleCombo.Items.OfType<ComboBoxItem>())
        {
            if (item.Tag is string tag &&
                double.TryParse(tag, System.Globalization.NumberStyles.Float, System.Globalization.CultureInfo.InvariantCulture, out var itemScale) &&
                Math.Abs(itemScale - normalized) < 0.001)
            {
                UiScaleCombo.SelectedItem = item;
                return;
            }
        }

        SelectComboByTag(UiScaleCombo, "1.0");
    }

    // Bound to Checked (not Click) so keyboard, UI Automation, and code-driven
    // selection all switch pages. Checked also fires during InitializeComponent.
    private void TabChanged(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded) return;
        ApplyMainTabSelection();
    }

    private void SelectMainTab(System.Windows.Controls.RadioButton tab)
    {
        if (tab.IsChecked == true)
        {
            if (IsLoaded) ApplyMainTabSelection();
            return;
        }

        tab.IsChecked = true; // TabChanged applies the selection.
    }

    private void ApplyMainTabSelection()
    {
        var switchStarted = PerformanceTrace.Timestamp();
        RememberPage();
        try { ApplyMainTabSelectionCore(); }
        finally { PerformanceTrace.LogIfSlow("perf.settings.page-switch", switchStarted, TimeSpan.FromMilliseconds(30)); }
        // Time until the new page has laid out and rendered (what the user feels as delay).
        var page = GetSelectedSettingsPageTitle();
        Dispatcher.BeginInvoke(System.Windows.Threading.DispatcherPriority.ContextIdle, () =>
            PerformanceTrace.LogIfSlow("perf.settings.page-ready", switchStarted, TimeSpan.FromMilliseconds(50), page));
    }

    private void ApplyMainTabSelectionCore()
    {
        SettingsPanel.Visibility = SettingsTab.IsChecked == true ? Visibility.Visible : Visibility.Collapsed;
        ToastPanelPage.Visibility = ToastTab.IsChecked == true ? Visibility.Visible : Visibility.Collapsed;
        HotkeysPanelPage.Visibility = HotkeysTab.IsChecked == true ? Visibility.Visible : Visibility.Collapsed;
        CapturePanelPage.Visibility = CaptureTab.IsChecked == true ? Visibility.Visible : Visibility.Collapsed;
        RecordingPanelPage.Visibility = RecordingTab.IsChecked == true ? Visibility.Visible : Visibility.Collapsed;
        OcrPanelPage.Visibility = OcrTab.IsChecked == true ? Visibility.Visible : Visibility.Collapsed;
        StickerSettingsPanelPage.Visibility = StickersTab.IsChecked == true ? Visibility.Visible : Visibility.Collapsed;
        HistoryPanelPage.Visibility = HistoryTab.IsChecked == true ? Visibility.Visible : Visibility.Collapsed;
        UploadsPanelPage.Visibility = UploadsTab.IsChecked == true ? Visibility.Visible : Visibility.Collapsed;
        AboutPanelPage.Visibility = AboutTab.IsChecked == true ? Visibility.Visible : Visibility.Collapsed;
        // The page title is a plain TextBlock.Text assignment, so the value
        // watcher cannot follow it. Translate here and again on language change
        // (see RefreshPageTitle).
        PageTitleText.Text = LocalizationService.Translate(GetSelectedSettingsPageTitle());
        MenuChanged();

        if (HistoryTab.IsChecked != true || HistoryCategoryCombo.SelectedIndex != 0)
            CancelImageSearchWork();

        if (HistoryTab.IsChecked == true)
            ScheduleHistoryTabLoad(preserveTransientState: true);
        if (OcrTab.IsChecked == true)
            LoadOcrTab();
        if (RecordingTab.IsChecked == true)
            ListRecordingDevices();
        if (AboutTab.IsChecked == true)
            LoadDependencies();
        UpdateHistoryMonitorState();

        // The panel that just became visible may have been built while hidden.
        // Localize just that page (the title is translated above); walking the
        // whole window on every page switch made navigation feel slow.
        if (_settingsService is not null && IsLoaded && GetSelectedSettingsPanel() is { } panel)
        {
            LocalizationService.ApplyTo(panel, _settingsService.Settings.InterfaceLanguage);
            // A page shown for the first time only creates its switches' On/Off labels during layout.
            if (_localizedSettingsPanels.Add(panel) && LocalizationService.CurrentLanguageCode != LocalizationService.DefaultLanguageCode)
            {
                panel.UpdateLayout();
                LocalizationService.ApplyTo(panel, _settingsService.Settings.InterfaceLanguage);
            }
            int tabIndex = NavItems.Children.OfType<System.Windows.Controls.RadioButton>().ToList().FindIndex(item => item.IsChecked == true);
            if (!ReferenceEquals(panel, _shownSettingsPanel))
                PageTransition.EnterPage(panel, forward: tabIndex > _shownSettingsTabIndex);
            _shownSettingsPanel = panel;
            _shownSettingsTabIndex = tabIndex;
        }
    }

    private FrameworkElement? _shownSettingsPanel;
    private int _shownSettingsTabIndex;
    private readonly HashSet<FrameworkElement> _localizedSettingsPanels = [];

    private FrameworkElement? GetSelectedSettingsPanel()
    {
        if (SettingsPanel.Visibility == Visibility.Visible)
            return SettingsPanel;
        return SettingsPages.FirstOrDefault(page => page.Visibility == Visibility.Visible)?.Realize();
    }

    private string GetSelectedSettingsPageTitle()
    {
        if (ToastTab.IsChecked == true) return "Previews";
        if (HotkeysTab.IsChecked == true) return "Tools";
        if (CaptureTab.IsChecked == true) return "Capture";
        if (RecordingTab.IsChecked == true) return "Recording";
        if (OcrTab.IsChecked == true) return "OCR";
        if (StickersTab.IsChecked == true) return "Stickers";
        if (HistoryTab.IsChecked == true) return "History";
        if (UploadsTab.IsChecked == true) return "Uploads";
        if (AboutTab.IsChecked == true) return "About";
        return "General";
    }

    private void HistorySubTabChanged(object sender, RoutedEventArgs e)
    {
        if (!IsInitialized)
            return;

        bool showSettings = HistorySettingsSubTab.IsChecked == true;
        FrameworkElement view = showSettings ? HistorySettingsView : HistoryCapturesView;
        HistorySettingsView.Visibility = showSettings ? Visibility.Visible : Visibility.Collapsed;
        HistoryCapturesView.Visibility = showSettings ? Visibility.Collapsed : Visibility.Visible;
        if (IsLoaded)
            PageTransition.EnterTab(view, forward: showSettings);
    }

    private void HistoryCategoryCombo_Changed(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded) return;
        UpdateImageSearchUi();
        UpdateHistoryUploadFilterUi();
        ScheduleHistoryTabLoad(preserveTransientState: true);
    }

    private void HistoryCategoryCombo_PreviewMouseLeftButtonDown(object sender, System.Windows.Input.MouseButtonEventArgs e)
    {
        if (sender is not System.Windows.Controls.ComboBox comboBox)
            return;

        if (comboBox.IsDropDownOpen)
            return;

        comboBox.IsDropDownOpen = true;
        e.Handled = true;
    }

    private void LoadCurrentHistoryTab(bool preserveTransientState = false)
    {
        var loadSw = System.Diagnostics.Stopwatch.StartNew();
        var selectedCategory = HistoryCategoryCombo.SelectedIndex;
        if (!preserveTransientState)
        {
            _selectMode = false;
            UpdateSelectModeControls();
            _ocrSearchQuery = "";
            _colorSearchQuery = "";
            _codeSearchQuery = "";
            _imageSearchQuery = "";
            if (ImageSearchBox != null) ImageSearchBox.Text = "";
        }

        ImagesPanel.Visibility = Visibility.Collapsed;
        GifsPanel.Visibility = Visibility.Collapsed;
        TextPanel.Visibility = Visibility.Collapsed;
        ColorsPanel.Visibility = Visibility.Collapsed;
        StickersPanel.Visibility = Visibility.Collapsed;
        CodesPanel.Visibility = Visibility.Collapsed;
        UpdateImageSearchUi();
        UpdateHistoryUploadFilterUi();

        if (HistoryCategoryCombo.SelectedIndex != 0)
            CancelImageSearchWork();

        switch (HistoryCategoryCombo.SelectedIndex)
        {
            case 0:
                ImagesPanel.Visibility = Visibility.Visible;
                if (CanReuseLoadedImageHistory())
                    ApplyImageSearchFilter();
                else
                    _ = LoadHistoryAsync();
                break;
            case 1: TextPanel.Visibility = Visibility.Visible; LoadOcrHistory(); break;
            case 2: GifsPanel.Visibility = Visibility.Visible; LoadMediaHistory(); break;
            case 3: ColorsPanel.Visibility = Visibility.Visible; LoadColorHistory(); break;
            case 4: StickersPanel.Visibility = Visibility.Visible; LoadStickerHistory(); break;
            case 5: CodesPanel.Visibility = Visibility.Visible; LoadCodeHistory(); break;
        }

        UpdateHistoryMonitorState();
        UpdateHistoryActionButtons();
        loadSw.Stop();
        AppDiagnostics.LogInfo(
            "history.tab-load",
            $"category={selectedCategory} preserve={preserveTransientState} elapsedMs={loadSw.ElapsedMilliseconds}");
    }
}
