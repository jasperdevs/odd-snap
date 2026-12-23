using System.IO;
using System.Windows;
using System.Windows.Controls;
using OddSnap.Models;
using OddSnap.Services;

namespace OddSnap.UI;

public partial class SettingsWindow
{
    private const long MaxSettingsImportBytes = 2L * 1024 * 1024;
    private bool _suppressAutoIndexImagesChange;
    private bool _settingsImportExportInProgress;

    private async void ExportSettingsButton_Click(object sender, RoutedEventArgs e)
    {
        if (_settingsImportExportInProgress)
            return;

        try
        {
            var dlg = new Microsoft.Win32.SaveFileDialog
            {
                Filter = "JSON files (*.json)|*.json",
                FileName = "oddsnap-settings.json"
            };
            if (dlg.ShowDialog(this) != true) return;

            var outputPath = dlg.FileName;
            SetSettingsImportExportBusy(true);
            await SettingsService.ExportToFileAsync(_settingsService.Settings, outputPath);
            if (_isClosed)
                return;

            SetSettingsImportExportStatus(string.Empty);
            ToastWindow.Show("Settings exported", dlg.FileName);
        }
        catch (Exception ex)
        {
            if (!_isClosed)
                ShowSettingsExportFailed(ex);
        }
        finally
        {
            SetSettingsImportExportBusy(false);
        }
    }

    private async void ImportSettingsButton_Click(object sender, RoutedEventArgs e)
    {
        if (_settingsImportExportInProgress)
            return;

        AppSettings? previous = null;
        var applyImportedSettings = SettingsImported ?? HotkeyChanged;
        try
        {
            var dlg = new Microsoft.Win32.OpenFileDialog
            {
                Filter = "JSON files (*.json)|*.json"
            };
            if (dlg.ShowDialog(this) != true) return;

            var importPath = dlg.FileName;
            var importInfo = new FileInfo(importPath);
            if (importInfo.Length > MaxSettingsImportBytes)
            {
                SetSettingsImportExportStatus("Import failed: settings file is too large.");
                ToastWindow.ShowError("Import failed", "That settings file is too large. Choose a normal OddSnap settings JSON file.");
                return;
            }

            SetSettingsImportExportBusy(true);
            var json = await File.ReadAllTextAsync(importPath);
            if (_isClosed)
                return;

            if (!SettingsService.TryDeserializeImport(json, _settingsService.Settings, out var imported))
            {
                SetSettingsImportExportStatus("Import failed: invalid settings file.");
                ToastWindow.ShowError("Import failed", "Invalid settings file.");
                return;
            }

            previous = _settingsService.Settings;
            _settingsService.Settings = imported;
            _settingsService.Save();
            await Task.Run(_settingsService.FlushPendingWritesOrThrow);
            applyImportedSettings?.Invoke();
            if (_isClosed) return;
            LoadSettings();
            SetSettingsImportExportStatus(string.Empty);
            ToastWindow.Show("Settings imported", "Settings have been applied.");
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError("settings.import", ex);
            if (previous is not null)
            {
                _settingsService.Settings = previous;
                try
                {
                    _settingsService.Save();
                    await Task.Run(_settingsService.FlushPendingWritesOrThrow);
                    applyImportedSettings?.Invoke();
                }
                catch (Exception rollbackEx)
                {
                    AppDiagnostics.LogError("settings.import-rollback", rollbackEx);
                }

                if (!_isClosed) RestoreSettingsUiAfterFailedReset();
            }

            if (!_isClosed) ShowSettingsImportFailed(previous is not null, ex);
        }
        finally
        {
            SetSettingsImportExportBusy(false);
        }
    }

    private void SetSettingsImportExportBusy(bool busy)
    {
        _settingsImportExportInProgress = busy;
        if (_isClosed)
            return;

        ExportSettingsBtn.IsEnabled = !busy;
        ImportSettingsBtn.IsEnabled = !busy;
    }

    private void ShowSettingsImportFailed(bool restoredPrevious, Exception ex)
    {
        SetSettingsImportExportStatus(restoredPrevious
            ? "Import failed. Previous settings restored."
            : "Import failed. Check the file and try again.");
        var message = restoredPrevious
            ? $"The imported settings were not saved. Previous settings were restored. Check the file and try again.\n{ex.Message}"
            : $"OddSnap could not import settings. Check the file and try again.\n{ex.Message}";
        ToastWindow.ShowError("Import failed", message);
    }

    private void SetSettingsImportExportStatus(string message)
    {
        SettingsImportExportStatusText.Text = message;
        SettingsImportExportStatusText.Visibility = string.IsNullOrWhiteSpace(message)
            ? Visibility.Collapsed
            : Visibility.Visible;
    }

    private void ResetSettingsButton_Click(object sender, RoutedEventArgs e)
    {
        if (!ThemedConfirmDialog.Confirm(
                this,
                "Reset Settings",
                "Reset all settings to defaults?\n\nThis cannot be undone.",
                "Reset",
                "Cancel"))
        {
            return;
        }
        if (!ThemedConfirmDialog.Confirm(
                this,
                "Confirm Reset",
                "Are you sure? All hotkeys, upload configs, and preferences will be lost.",
                "Reset",
                "Cancel"))
        {
            return;
        }
        if (!ThemedConfirmDialog.Confirm(
                this,
                "Final Confirmation",
                "Last chance - reset everything?",
                "Reset",
                "Cancel"))
        {
            return;
        }

        var previous = _settingsService.Settings;
        try
        {
            _settingsService.Settings = new AppSettings();
            _settingsService.Save();
            HotkeyChanged?.Invoke();
            LoadSettings();
            RefreshToolbarLayoutDesigner();
            SetSettingsImportExportStatus(string.Empty);
            ToastWindow.Show("Settings reset", "Defaults have been applied.");
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError("settings.reset", ex);
            _settingsService.Settings = previous;
            RestoreSettingsUiAfterFailedReset();
            ShowSettingsResetFailed(ex);
        }
    }

    private void ShowSettingsResetFailed(Exception ex)
    {
        SetSettingsImportExportStatus("Reset failed. Previous settings restored.");
        ToastWindow.ShowError(
            "Reset failed",
            $"Defaults were not saved. Previous settings were restored. Try again after checking file permissions.\n{ex.Message}");
    }

    private void UninstallButton_Click(object sender, RoutedEventArgs e)
    {
        var uninstall = UninstallRequested;
        if (uninstall is null)
        {
            SetSettingsImportExportStatus("Uninstall is not available from this window.");
            ToastWindow.ShowError("Uninstall unavailable", "Restart OddSnap and try again.");
            return;
        }

        try
        {
            SetSettingsImportExportStatus(string.Empty);
            uninstall.Invoke();
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError("settings.uninstall", ex);
            ShowSettingsUninstallFailed(ex);
        }
    }

    private void ShowSettingsExportFailed(Exception ex)
    {
        SetSettingsImportExportStatus("Export failed. Choose another folder and try again.");
        ToastWindow.ShowError(
            "Export failed",
            $"OddSnap could not write the settings export. Choose another folder and try again.\n{ex.Message}");
    }

    private void ShowSettingsUninstallFailed(Exception ex)
    {
        SetSettingsImportExportStatus("Uninstall failed. Restart OddSnap and try again.");
        ToastWindow.ShowError(
            "Uninstall failed",
            $"OddSnap could not start uninstall. Restart OddSnap and try again from Settings.\n{ex.Message}");
    }

    private void RestoreSettingsUiAfterFailedReset()
    {
        try
        {
            LoadSettings();
            RefreshToolbarLayoutDesigner();
            OddSnapUiCaptureVisibility.SetShowInScreenshots(_settingsService.Settings.ShowOddSnapUiInScreenshots);
        }
        catch (Exception restoreEx)
        {
            AppDiagnostics.LogError("settings.reset.restore", restoreEx);
        }
    }

    private void CrosshairGuidesCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressCaptureSavePreferenceChange) return;

        var previous = _settingsService.Settings.ShowCrosshairGuides;
        var selected = CrosshairGuidesCheck.IsChecked == true;
        UpdateCaptureSavePreference(
            "settings.crosshair-guides",
            "Crosshair guides",
            previous,
            selected,
            value => _settingsService.Settings.ShowCrosshairGuides = value,
            value => CrosshairGuidesCheck.IsChecked = value);
    }

    private void ShowCaptureMagnifierCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressCaptureSavePreferenceChange) return;

        var previous = _settingsService.Settings.ShowCaptureMagnifier;
        var selected = ShowCaptureMagnifierCheck.IsChecked == true;
        UpdateCaptureSavePreference(
            "settings.capture-magnifier",
            "Capture magnifier",
            previous,
            selected,
            value => _settingsService.Settings.ShowCaptureMagnifier = value,
            value => ShowCaptureMagnifierCheck.IsChecked = value);
    }

    private void OverlayAllMonitorsCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressCaptureSavePreferenceChange) return;

        var previous = _settingsService.Settings.OverlayCaptureAllMonitors;
        var selected = OverlayAllMonitorsCheck.IsChecked == true;
        UpdateCaptureSavePreference(
            "settings.overlay-all-monitors",
            "All-monitor capture",
            previous,
            selected,
            value => _settingsService.Settings.OverlayCaptureAllMonitors = value,
            value => OverlayAllMonitorsCheck.IsChecked = value);
    }

    private void HdrCaptureCompatibleModeCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressCaptureSavePreferenceChange) return;

        var previous = _settingsService.Settings.HdrCaptureCompatibleMode;
        var selected = HdrCaptureCompatibleModeCheck.IsChecked == true;
        UpdateCaptureSavePreference(
            "settings.hdr-capture-compatible-mode",
            "Older HDR capture method",
            previous,
            selected,
            value =>
            {
                _settingsService.Settings.HdrCaptureCompatibleMode = value;
                OddSnap.Capture.ScreenCapture.HdrCaptureCompatibleMode = value;
            },
            value => HdrCaptureCompatibleModeCheck.IsChecked = value);
    }

    private void ShowCursorCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressCaptureSavePreferenceChange) return;

        UpdateCaptureSavePreference(
            "settings.show-cursor",
            "Show cursor",
            _settingsService.Settings.ShowCursor,
            ShowCursorCheck.IsChecked == true,
            value => _settingsService.Settings.ShowCursor = value,
            value => ShowCursorCheck.IsChecked = value);
    }

    private void ShowOddSnapUiInScreenshotsCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressCaptureSavePreferenceChange) return;

        var previous = _settingsService.Settings.ShowOddSnapUiInScreenshots;
        var selected = ShowOddSnapUiInScreenshotsCheck.IsChecked == true;
        UpdateCaptureSavePreference(
            "settings.show-oddsnap-ui-in-screenshots",
            "Show OddSnap in screenshots",
            previous,
            selected,
            value => _settingsService.Settings.ShowOddSnapUiInScreenshots = value,
            value => ShowOddSnapUiInScreenshotsCheck.IsChecked = value,
            applyRuntime: OddSnapUiCaptureVisibility.SetShowInScreenshots);
    }

    private void AnnotationStrokeShadowCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressCaptureSavePreferenceChange) return;

        var previous = _settingsService.Settings.AnnotationStrokeShadow;
        var selected = AnnotationStrokeShadowCheck.IsChecked == true;
        UpdateCaptureSavePreference(
            "settings.annotation-stroke-shadow",
            "Annotation contrast",
            previous,
            selected,
            value => _settingsService.Settings.AnnotationStrokeShadow = value,
            value => AnnotationStrokeShadowCheck.IsChecked = value);
    }

    private void SmoothFreehandCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressCaptureSavePreferenceChange) return;

        var previous = _settingsService.Settings.SmoothFreehand;
        var selected = SmoothFreehandCheck.IsChecked == true;
        UpdateCaptureSavePreference(
            "settings.smooth-freehand",
            "Smooth freehand strokes",
            previous,
            selected,
            value => _settingsService.Settings.SmoothFreehand = value,
            value => SmoothFreehandCheck.IsChecked = value);
    }

    private void RevealAfterCaptureCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressCaptureSavePreferenceChange) return;

        var previous = _settingsService.Settings.RevealAfterCapture;
        var selected = RevealAfterCaptureCheck.IsChecked == true;
        UpdateCaptureSavePreference(
            "settings.reveal-after-capture",
            "Show saved file in Explorer",
            previous,
            selected,
            value => _settingsService.Settings.RevealAfterCapture = value,
            value => RevealAfterCaptureCheck.IsChecked = value);
    }

    private void ToastPositionCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded || _suppressToastPreferenceChange) return;

        var previous = _settingsService.Settings.ToastPosition;
        var selected = (ToastPosition)Math.Clamp(ToastPositionCombo.SelectedIndex, 0, 3);
        UpdateToastPreference(
            "settings.toast-position",
            "Preview position",
            previous,
            selected,
            value => _settingsService.Settings.ToastPosition = value,
            value => ToastPositionCombo.SelectedIndex = (int)value,
            value =>
            {
                ToastWindow.SetPosition(value);
                PreviewWindow.SetPosition(value);
            });
    }

    private void UiScaleCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded || _suppressGeneralPreferenceChange) return;
        if (UiScaleCombo.SelectedItem is not ComboBoxItem item || item.Tag is not string tag)
            return;

        if (!double.TryParse(tag, System.Globalization.NumberStyles.Float, System.Globalization.CultureInfo.InvariantCulture, out var scale))
            return;

        scale = UiScale.Normalize(scale);
        var previous = _settingsService.Settings.UiScale;
        UpdateGeneralPreference(
            "settings.ui-scale",
            "UI scale",
            previous,
            scale,
            value => _settingsService.Settings.UiScale = value,
            SelectUiScale,
            value =>
            {
                UiScale.Set(value);
                ApplyThemeColors();
            });
    }

    private void ToastDurationCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded || _suppressToastPreferenceChange) return;
        if (ToastDurationCombo.SelectedItem is not ComboBoxItem item || item.Tag is not string tag)
            return;

        if (!double.TryParse(tag, System.Globalization.NumberStyles.Float, System.Globalization.CultureInfo.InvariantCulture, out double seconds))
            return;

        var previous = _settingsService.Settings.ToastDurationSeconds;
        UpdateToastPreference(
            "settings.toast-duration",
            "Preview duration",
            previous,
            seconds,
            value => _settingsService.Settings.ToastDurationSeconds = value,
            SelectToastDuration,
            ToastWindow.SetDuration);
    }

    private void CaptureDockSideCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded || _suppressCaptureSavePreferenceChange) return;

        var previous = _settingsService.Settings.CaptureDockSide;
        var selected = (CaptureDockSide)Math.Clamp(CaptureDockSideCombo.SelectedIndex, 0, 3);
        UpdateCaptureSavePreference(
            "settings.capture-dock-side",
            "Toolbar position",
            previous,
            selected,
            value => _settingsService.Settings.CaptureDockSide = value,
            value => CaptureDockSideCombo.SelectedIndex = (int)value);
    }

    private void ScrollingCaptureModeCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded || _suppressCaptureSavePreferenceChange) return;

        var previous = _settingsService.Settings.ScrollingCaptureMode;
        var selected = ScrollingCaptureModeCombo.SelectedIndex == 1
            ? ScrollingCaptureMode.Manual
            : ScrollingCaptureMode.Automatic;
        UpdateCaptureSavePreference(
            "settings.scrolling-capture-mode",
            "Scrolling capture mode",
            previous,
            selected,
            value => _settingsService.Settings.ScrollingCaptureMode = value,
            value => ScrollingCaptureModeCombo.SelectedIndex = value == ScrollingCaptureMode.Manual ? 1 : 0);
    }

    private void ToastFadeOutCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressToastPreferenceChange) return;

        var previous = _settingsService.Settings.ToastFadeOutEnabled;
        var enabled = ToastFadeOutCheck.IsChecked == true;
        UpdateToastPreference(
            "settings.toast-fade-out",
            "Toast fade out",
            previous,
            enabled,
            value => _settingsService.Settings.ToastFadeOutEnabled = value,
            value =>
            {
                ToastFadeOutCheck.IsChecked = value;
                SetToastFadeDurationVisibility(value);
            },
            value => ToastWindow.SetFadeOutBehavior(value, _settingsService.Settings.ToastFadeOutSeconds),
            SetToastFadeDurationVisibility);
    }

    private void ToastFadeDurationCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded || _suppressToastPreferenceChange) return;
        if (ToastFadeDurationCombo.SelectedItem is not ComboBoxItem item || item.Tag is not string tag)
            return;

        if (!double.TryParse(tag, System.Globalization.NumberStyles.Float, System.Globalization.CultureInfo.InvariantCulture, out double seconds))
            return;

        var previous = _settingsService.Settings.ToastFadeOutSeconds;
        UpdateToastPreference(
            "settings.toast-fade-duration",
            "Toast fade duration",
            previous,
            seconds,
            value => _settingsService.Settings.ToastFadeOutSeconds = value,
            SelectToastFadeDuration,
            value => ToastWindow.SetFadeOutBehavior(_settingsService.Settings.ToastFadeOutEnabled, value));
    }

    private void AutoPinPreviewsCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressToastPreferenceChange) return;

        var previous = _settingsService.Settings.AutoPinPreviews;
        var enabled = AutoPinPreviewsCheck.IsChecked == true;
        UpdateToastPreference(
            "settings.auto-pin-previews",
            "Auto-pin previews",
            previous,
            enabled,
            value => _settingsService.Settings.AutoPinPreviews = value,
            value => AutoPinPreviewsCheck.IsChecked = value);
    }

    private void ShowStartupNotificationCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressToastPreferenceChange) return;

        UpdateToastPreference(
            "settings.startup-notification",
            "Show startup notification",
            _settingsService.Settings.ShowStartupNotification,
            ShowStartupNotificationCheck.IsChecked == true,
            value => _settingsService.Settings.ShowStartupNotification = value,
            value => ShowStartupNotificationCheck.IsChecked = value);
    }

    private void ShowNewsAfterUpdateCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressToastPreferenceChange) return;

        UpdateToastPreference(
            "settings.news-after-update",
            "Show what's new after an update",
            _settingsService.Settings.ShowNewsAfterUpdate,
            ShowNewsAfterUpdateCheck.IsChecked == true,
            value => _settingsService.Settings.ShowNewsAfterUpdate = value,
            value => ShowNewsAfterUpdateCheck.IsChecked = value);
    }

    private void ClosePreviewAfterCopyCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressToastPreferenceChange) return;

        var previous = _settingsService.Settings.ClosePreviewAfterCopy;
        var enabled = ClosePreviewAfterCopyCheck.IsChecked == true;
        UpdateToastPreference(
            "settings.close-preview-after-copy",
            "Close preview after copying",
            previous,
            enabled,
            value => _settingsService.Settings.ClosePreviewAfterCopy = value,
            value => ClosePreviewAfterCopyCheck.IsChecked = value,
            ToastWindow.SetClosePreviewAfterCopy);
    }

    private void UpdateToastPreference<T>(
        string diagnosticKey,
        string label,
        T previous,
        T current,
        Action<T> setValue,
        Action<T> restoreUi,
        Action<T>? applyRuntime = null,
        Action<T>? applySuccessUi = null)
    {
        try
        {
            setValue(current);
            _settingsService.Save();
            SetToastPreferenceStatus(string.Empty);
            applySuccessUi?.Invoke(current);
            applyRuntime?.Invoke(current);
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

            _suppressToastPreferenceChange = true;
            try
            {
                restoreUi(previous);
            }
            finally
            {
                _suppressToastPreferenceChange = false;
            }

            applyRuntime?.Invoke(previous);
            SetToastPreferenceStatus(FormatSettingReverted(label));
            ToastWindow.ShowError(
                string.Format(LocalizationService.Translate("{0} failed"), LocalizationService.Translate(label)),
                LocalizationService.Translate("The previous toast setting was restored. Check Settings -> Previews and try again.") + "\n" + ex.Message);
        }
    }

    private void SetToastPreferenceStatus(string message)
    {
        ToastPreferenceStatusText.Text = message;
        ToastPreferenceStatusText.Visibility = string.IsNullOrWhiteSpace(message)
            ? Visibility.Collapsed
            : Visibility.Visible;
    }

    private void SetToastFadeDurationVisibility(bool enabled)
    {
        var visibility = enabled ? Visibility.Visible : Visibility.Collapsed;
        ToastFadeDurationSeparator.Visibility = visibility;
        ToastFadeDurationRow.Visibility = visibility;
    }

    private void SelectToastDuration(double seconds)
    {
        ToastDurationCombo.SelectedIndex = seconds switch { 1.5 => 0, 2.0 => 1, 2.5 => 2, 3.0 => 3, 4.0 => 4, 5.0 => 5, _ => 2 };
    }

    private void SelectToastFadeDuration(double seconds)
    {
        ToastFadeDurationCombo.SelectedIndex = seconds switch { 1.0 => 0, 2.0 => 1, 3.0 => 2, 5.0 => 3, _ => 2 };
    }

    private void UpdateGeneralPreference<T>(
        string diagnosticKey,
        string label,
        T previous,
        T current,
        Action<T> setValue,
        Action<T> restoreUi,
        Action<T>? applyRuntime = null)
    {
        try
        {
            setValue(current);
            _settingsService.Save();
            SetGeneralPreferenceStatus(string.Empty);
            applyRuntime?.Invoke(current);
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

            _suppressGeneralPreferenceChange = true;
            try
            {
                restoreUi(previous);
            }
            finally
            {
                _suppressGeneralPreferenceChange = false;
            }

            applyRuntime?.Invoke(previous);
            SetGeneralPreferenceStatus(FormatSettingReverted(label));
            ToastWindow.ShowError(
                string.Format(LocalizationService.Translate("{0} failed"), LocalizationService.Translate(label)),
                LocalizationService.Translate("The previous general setting was restored. Check Settings -> General and try again.") + "\n" + ex.Message);
        }
    }

    private void SetGeneralPreferenceStatus(string message)
    {
        GeneralPreferenceStatusText.Text = message;
        GeneralPreferenceStatusText.Visibility = string.IsNullOrWhiteSpace(message)
            ? Visibility.Collapsed
            : Visibility.Visible;
    }

    /// <summary>
    /// Composes the "change was not saved" message for a named setting. The
    /// label and the sentence are both translated, so the result is never a mix
    /// of languages (an interpolated string would not match any key).
    /// </summary>
    private static string FormatSettingReverted(string label) =>
        string.Format(
            LocalizationService.Translate("{0} change was not saved. Previous setting restored."),
            LocalizationService.Translate(label));

    private void TrayLeftClickActionCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded || _suppressGeneralPreferenceChange)
            return;

        var previous = _settingsService.Settings.TrayLeftClickAction;
        var selected = (TrayIconAction)Math.Clamp(
            TrayLeftClickActionCombo.SelectedIndex,
            0,
            Enum.GetValues<TrayIconAction>().Length - 1);
        UpdateGeneralPreference(
            "settings.tray-left-click-action",
            "Tray icon action",
            previous,
            selected,
            value => _settingsService.Settings.TrayLeftClickAction = value,
            value => TrayLeftClickActionCombo.SelectedIndex = (int)value);
        TraySettingsChanged?.Invoke();
    }

    private void ShowImageSearchBarCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressGeneralPreferenceChange) return;

        var previous = _settingsService.Settings.ShowImageSearchBar;
        var selected = ShowImageSearchBarCheck.IsChecked == true;
        UpdateGeneralPreference(
            "settings.show-image-search-bar",
            "Image search bar",
            previous,
            selected,
            value => _settingsService.Settings.ShowImageSearchBar = value,
            value => ShowImageSearchBarCheck.IsChecked = value,
            value =>
            {
                if (!value)
                {
                    if (!string.IsNullOrEmpty(ImageSearchBox.Text))
                        ImageSearchBox.Clear();
                    _imageSearchQuery = "";
                }

                if (HistoryTab.IsChecked == true)
                    LoadCurrentHistoryTab();
            });
    }

    private void ShowImageSearchDiagnosticsCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressGeneralPreferenceChange) return;

        var previous = _settingsService.Settings.ShowImageSearchDiagnostics;
        var selected = ShowImageSearchDiagnosticsCheck.IsChecked == true;
        UpdateGeneralPreference(
            "settings.show-image-search-diagnostics",
            "Search diagnostics",
            previous,
            selected,
            value => _settingsService.Settings.ShowImageSearchDiagnostics = value,
            value => ShowImageSearchDiagnosticsCheck.IsChecked = value,
            _ =>
            {
                if (HistoryTab.IsChecked == true)
                    LoadCurrentHistoryTab();
            });
    }

    private void AutoIndexImagesCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressAutoIndexImagesChange) return;

        var previous = _settingsService.Settings.AutoIndexImages;
        var enabled = AutoIndexImagesCheck.IsChecked == true;

        try
        {
            _settingsService.Settings.AutoIndexImages = enabled;
            _settingsService.Save();

            if (enabled)
                _imageSearchIndexService.RequestSync(_historyService.ImageEntries, _settingsService.Settings.OcrLanguageTag);

            SetImageIndexMaintenanceStatus(string.Empty);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError("settings.auto-index-images", ex);
            _settingsService.Settings.AutoIndexImages = previous;
            try
            {
                _settingsService.Save();
            }
            catch (Exception rollbackEx)
            {
                AppDiagnostics.LogError("settings.auto-index-images-rollback", rollbackEx);
            }

            _suppressAutoIndexImagesChange = true;
            try
            {
                AutoIndexImagesCheck.IsChecked = previous;
            }
            finally
            {
                _suppressAutoIndexImagesChange = false;
            }

            SetImageIndexMaintenanceStatus("Automatic image indexing failed. Previous setting restored.");
            ToastWindow.ShowError(
                "Image indexing setting failed",
                $"The previous image indexing setting was restored. Try again from Settings.\n{ex.Message}");
            return;
        }

        try
        {
            if (HistoryTab.IsChecked == true)
                LoadCurrentHistoryTab();
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError("settings.auto-index-images-history-refresh", ex);
            SetImageIndexMaintenanceStatus("Image indexing saved, but History did not refresh.");
            ToastWindow.ShowError(
                "History refresh failed",
                $"The image indexing setting was saved, but History did not refresh. Switch tabs or use Retry in History.\n{ex.Message}");
        }
    }

    private async void ResetImageIndexesBtn_Click(object sender, RoutedEventArgs e)
    {
        if (ImageIndexResetInProgress)
        {
            SetImageIndexMaintenanceStatus("Image index reset is already running.");
            return;
        }

        if (!ThemedConfirmDialog.Confirm(
                this,
                "Reset Image Indexes",
                "Reset the image OCR/search index?\n\nThis rebuilds screenshot search data in the background.",
                "Reset",
                "Cancel",
                danger: false))
        {
            return;
        }

        ImageIndexResetInProgress = true;
        ResetImageIndexesBtn.IsEnabled = false;
        ResetImageIndexesBtn.Content = LocalizationService.Translate("Resetting...");

        try
        {
            try
            {
                var languageTag = _settingsService.Settings.OcrLanguageTag;
                await Task.Run(() => _imageSearchIndexService.ReindexAll(_historyService.ImageEntries, languageTag));
                if (_isClosed)
                    return;

                SetImageIndexMaintenanceStatus(string.Empty);
                ToastWindow.Show("Image indexes reset", "Screenshot search will rebuild in the background.");
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogError("settings.image-index-reset", ex);
                SetImageIndexMaintenanceStatus("Image index reset failed. Existing search data was left in place.");
                ToastWindow.ShowError(
                    "Reset index failed",
                    $"OddSnap could not reset the image search index. Existing search data was left in place. Try again from Settings.\n{ex.Message}");
                return;
            }

            try
            {
                if (HistoryTab.IsChecked == true)
                    LoadCurrentHistoryTab();
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogError("settings.image-index-reset-history-refresh", ex);
                SetImageIndexMaintenanceStatus("Image index reset requested, but History did not refresh.");
                ToastWindow.ShowError(
                    "History refresh failed",
                    $"The image index reset was requested, but History did not refresh. Switch tabs or use Retry in History.\n{ex.Message}");
            }
        }
        finally
        {
            ImageIndexResetInProgress = false;
            ResetImageIndexesBtn.Content = LocalizationService.Translate("Reset cache");
            ResetImageIndexesBtn.IsEnabled = true;
        }
    }

    private void SetImageIndexMaintenanceStatus(string message)
    {
        ImageIndexMaintenanceStatusText.Text = message;
        ImageIndexMaintenanceStatusText.Visibility = string.IsNullOrWhiteSpace(message)
            ? Visibility.Collapsed
            : Visibility.Visible;
    }

    private void WindowDetectionCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded || _suppressCaptureSavePreferenceChange) return;

        var previous = (Mode: _settingsService.Settings.WindowDetection, DetectWindows: _settingsService.Settings.DetectWindows);
        var selectedIndex = WindowDetectionCombo.SelectedIndex < 0 ? 1 : WindowDetectionCombo.SelectedIndex;
        var mode = (WindowDetectionMode)Math.Clamp(selectedIndex, 0, 1);
        var selected = (Mode: mode, DetectWindows: mode != WindowDetectionMode.Off);
        UpdateCaptureSavePreference(
            "settings.window-detection",
            "Window detection",
            previous,
            selected,
            value =>
            {
                _settingsService.Settings.WindowDetection = value.Mode;
                _settingsService.Settings.DetectWindows = value.DetectWindows;
            },
            value => WindowDetectionCombo.SelectedIndex = (int)value.Mode,
            () => WindowDetectionCombo.SelectedIndex = (int)mode);
    }

    private void AdjustScreenshotAreaCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressCaptureSavePreferenceChange) return;

        UpdateCaptureSavePreference(
            "settings.adjust-screenshot-area",
            "Resize the area before capturing",
            _settingsService.Settings.AdjustScreenshotArea,
            AdjustScreenshotAreaCheck.IsChecked == true,
            value => _settingsService.Settings.AdjustScreenshotArea = value,
            value => AdjustScreenshotAreaCheck.IsChecked = value);
    }

    private void CaptureDelayCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded || _suppressCaptureSavePreferenceChange) return;

        var previous = _settingsService.Settings.CaptureDelaySeconds;
        var selected = CaptureDelayCombo.SelectedIndex switch { 1 => 3, 2 => 5, 3 => 10, _ => 0 };
        UpdateCaptureSavePreference(
            "settings.capture-delay",
            "Capture delay",
            previous,
            selected,
            value => _settingsService.Settings.CaptureDelaySeconds = value,
            value => CaptureDelayCombo.SelectedIndex = value switch { 3 => 1, 5 => 2, 10 => 3, _ => 0 });
    }

}
