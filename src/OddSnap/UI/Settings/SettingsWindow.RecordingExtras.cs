using System.Globalization;
using System.Windows;
using System.Windows.Controls;
using OddSnap.Models;
using OddSnap.Services;
using ComboBoxItem = System.Windows.Controls.ComboBoxItem;

namespace OddSnap.UI;

/// <summary>Recording page: clicks, keys, trimming, captions and file size.</summary>
public partial class SettingsWindow
{
    private void LoadRecordingExtras()
    {
        var s = _settingsService.Settings;
        AdjustRecordingAreaCheck.IsChecked = s.AdjustRecordingArea;
        SelectComboByTag(RecordingCountdownCombo, s.RecordingCountdownSeconds.ToString(CultureInfo.InvariantCulture));
        ShowClicksCheck.IsChecked = s.ShowClicksInRecordings;
        ShowKeysCheck.IsChecked = s.ShowKeysInRecordings;
        RecordingKeysCombo.Visibility = s.ShowKeysInRecordings ? Visibility.Visible : Visibility.Collapsed;
        SelectComboByTag(RecordingKeysCombo, s.RecordingKeys.ToString());
        TrimRecordingsCheck.IsChecked = s.TrimRecordings;
        TrimAmountCard.Visibility = s.TrimRecordings ? Visibility.Visible : Visibility.Collapsed;
        SelectComboByTag(TrimStartCombo, s.TrimRecordingStartSeconds.ToString(CultureInfo.InvariantCulture));
        SelectComboByTag(TrimEndCombo, s.TrimRecordingEndSeconds.ToString(CultureInfo.InvariantCulture));
        OpenTrimCheck.IsChecked = s.OpenEditorAfterRecording;
        CaptionRecordingsCheck.IsChecked = s.CaptionRecordings;
        SelectComboByTag(CaptionModelCombo, s.CaptionModel.ToString());
        SelectComboByTag(MaxRecordingCombo, s.MaxRecordingMegabytes.ToString(CultureInfo.InvariantCulture));
    }

    private void AdjustRecordingAreaCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressRecordingPreferenceChange) return;

        UpdateRecordingPreference(
            "settings.recording-area",
            "Resize the area first",
            _settingsService.Settings.AdjustRecordingArea,
            AdjustRecordingAreaCheck.IsChecked == true,
            value => _settingsService.Settings.AdjustRecordingArea = value,
            value => AdjustRecordingAreaCheck.IsChecked = value);
    }

    private void RecordingCountdownCombo_Changed(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded || _suppressRecordingPreferenceChange) return;
        if (RecordingCountdownCombo.SelectedItem is not ComboBoxItem { Tag: string tag }) return;

        UpdateRecordingPreference(
            "settings.recording-countdown",
            "Countdown",
            _settingsService.Settings.RecordingCountdownSeconds,
            int.Parse(tag, CultureInfo.InvariantCulture),
            value => _settingsService.Settings.RecordingCountdownSeconds = value,
            value => SelectComboByTag(RecordingCountdownCombo, value.ToString(CultureInfo.InvariantCulture)));
    }

    private void ShowClicksCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressRecordingPreferenceChange) return;

        UpdateRecordingPreference(
            "settings.recording-clicks",
            "Show clicks",
            _settingsService.Settings.ShowClicksInRecordings,
            ShowClicksCheck.IsChecked == true,
            value => _settingsService.Settings.ShowClicksInRecordings = value,
            value => ShowClicksCheck.IsChecked = value);
    }

    private void ShowKeysCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressRecordingPreferenceChange) return;

        UpdateRecordingPreference(
            "settings.recording-keys",
            "Show keys",
            _settingsService.Settings.ShowKeysInRecordings,
            ShowKeysCheck.IsChecked == true,
            value =>
            {
                _settingsService.Settings.ShowKeysInRecordings = value;
                RecordingKeysCombo.Visibility = value ? Visibility.Visible : Visibility.Collapsed;
            },
            value => ShowKeysCheck.IsChecked = value);
    }

    private void RecordingKeysCombo_Changed(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded || _suppressRecordingPreferenceChange) return;
        if (RecordingKeysCombo.SelectedItem is not ComboBoxItem { Tag: string tag }) return;

        UpdateRecordingPreference(
            "settings.recording-key-choice",
            "Keys to show",
            _settingsService.Settings.RecordingKeys,
            Enum.Parse<RecordingKeys>(tag),
            value => _settingsService.Settings.RecordingKeys = value,
            value => SelectComboByTag(RecordingKeysCombo, value.ToString()));
    }

    private void TrimRecordingsCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressRecordingPreferenceChange) return;

        UpdateRecordingPreference(
            "settings.recording-trim",
            "Trim automatically",
            _settingsService.Settings.TrimRecordings,
            TrimRecordingsCheck.IsChecked == true,
            value =>
            {
                _settingsService.Settings.TrimRecordings = value;
                TrimAmountCard.Visibility = value ? Visibility.Visible : Visibility.Collapsed;
            },
            value => TrimRecordingsCheck.IsChecked = value);
    }

    private void TrimStartCombo_Changed(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded || _suppressRecordingPreferenceChange) return;
        if (TrimStartCombo.SelectedItem is not ComboBoxItem { Tag: string tag }) return;

        UpdateRecordingPreference(
            "settings.recording-trim-start",
            "Cut from the start",
            _settingsService.Settings.TrimRecordingStartSeconds,
            double.Parse(tag, CultureInfo.InvariantCulture),
            value => _settingsService.Settings.TrimRecordingStartSeconds = value,
            value => SelectComboByTag(TrimStartCombo, value.ToString(CultureInfo.InvariantCulture)));
    }

    private void TrimEndCombo_Changed(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded || _suppressRecordingPreferenceChange) return;
        if (TrimEndCombo.SelectedItem is not ComboBoxItem { Tag: string tag }) return;

        UpdateRecordingPreference(
            "settings.recording-trim-end",
            "Cut from the end",
            _settingsService.Settings.TrimRecordingEndSeconds,
            double.Parse(tag, CultureInfo.InvariantCulture),
            value => _settingsService.Settings.TrimRecordingEndSeconds = value,
            value => SelectComboByTag(TrimEndCombo, value.ToString(CultureInfo.InvariantCulture)));
    }

    private void OpenTrimCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressRecordingPreferenceChange) return;

        UpdateRecordingPreference(
            "settings.recording-trim-window",
            "Trim by hand",
            _settingsService.Settings.OpenEditorAfterRecording,
            OpenTrimCheck.IsChecked == true,
            value => _settingsService.Settings.OpenEditorAfterRecording = value,
            value => OpenTrimCheck.IsChecked = value);
    }

    private void MaxRecordingCombo_Changed(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded || _suppressRecordingPreferenceChange) return;
        if (MaxRecordingCombo.SelectedItem is not ComboBoxItem { Tag: string tag }) return;

        UpdateRecordingPreference(
            "settings.recording-size",
            "Max recording size",
            _settingsService.Settings.MaxRecordingMegabytes,
            int.Parse(tag, CultureInfo.InvariantCulture),
            value => _settingsService.Settings.MaxRecordingMegabytes = value,
            value => SelectComboByTag(MaxRecordingCombo, value.ToString(CultureInfo.InvariantCulture)));
    }

    private void MaxScreenshotCombo_Changed(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded || _suppressRecordingPreferenceChange) return;
        if (MaxScreenshotCombo.SelectedItem is not ComboBoxItem { Tag: string tag }) return;

        UpdateRecordingPreference(
            "settings.screenshot-size",
            "Max file size",
            _settingsService.Settings.MaxScreenshotMegabytes,
            int.Parse(tag, CultureInfo.InvariantCulture),
            value => _settingsService.Settings.MaxScreenshotMegabytes = value,
            value => SelectComboByTag(MaxScreenshotCombo, value.ToString(CultureInfo.InvariantCulture)));
    }

    private void CaptionModelCombo_Changed(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded || _suppressRecordingPreferenceChange) return;
        if (CaptionModelCombo.SelectedItem is not ComboBoxItem { Tag: string tag }) return;

        UpdateRecordingPreference(
            "settings.caption-model",
            "Speech model",
            _settingsService.Settings.CaptionModel,
            Enum.Parse<CaptionModel>(tag),
            value => _settingsService.Settings.CaptionModel = value,
            value => SelectComboByTag(CaptionModelCombo, value.ToString()));
        _ = DownloadCaptionModelAsync();
    }

    private void CaptionRecordingsCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressRecordingPreferenceChange) return;

        UpdateRecordingPreference(
            "settings.recording-captions",
            "Add captions automatically",
            _settingsService.Settings.CaptionRecordings,
            CaptionRecordingsCheck.IsChecked == true,
            value => _settingsService.Settings.CaptionRecordings = value,
            value => CaptionRecordingsCheck.IsChecked = value);
        _ = DownloadCaptionModelAsync();
    }

    private bool _downloadingCaptionModel;

    private bool _captionModelFailed;
    private string _usualCaptionStatus = "";

    /// <summary>Turning captions on gets what they need. The card says how far it is.</summary>
    private async Task DownloadCaptionModelAsync()
    {
        var model = _settingsService.Settings.CaptionModel;
        if (_downloadingCaptionModel || !_settingsService.Settings.CaptionRecordings || CaptionService.IsReady(model))
            return;

        _downloadingCaptionModel = true;
        CaptionModelCombo.IsEnabled = false;
        if (!_captionModelFailed)
            _usualCaptionStatus = CaptionStatusText.Text;
        _captionModelFailed = false;
        try
        {
            var progress = new Progress<double>(done =>
            {
                if (_downloadingCaptionModel)
                    CaptionStatusText.Text = string.Format(LocalizationService.Translate("Downloading the speech model, {0}%"), (int)(done * 100));
            });
            await Task.Run(() => CaptionService.DownloadAsync(model, progress, CancellationToken.None));
            _downloadingCaptionModel = false;
            CaptionStatusText.Text = _usualCaptionStatus;
        }
        catch (Exception ex)
        {
            _downloadingCaptionModel = false;
            _captionModelFailed = true;
            AppDiagnostics.LogWarning("settings.caption-model", ex.Message, ex);
            CaptionStatusText.Text = LocalizationService.Translate("The speech model could not be downloaded. Turn this off and on to try again.");
        }
        finally
        {
            _downloadingCaptionModel = false;
            CaptionModelCombo.IsEnabled = true;
        }
    }
}
