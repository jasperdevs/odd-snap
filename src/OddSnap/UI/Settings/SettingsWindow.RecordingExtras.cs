using System.Globalization;
using System.Windows;
using System.Windows.Controls;
using OddSnap.Models;
using ComboBoxItem = System.Windows.Controls.ComboBoxItem;

namespace OddSnap.UI;

/// <summary>Recording page: clicks, keys and trimming.</summary>
public partial class SettingsWindow
{
    private void LoadRecordingExtras()
    {
        var s = _settingsService.Settings;
        ShowClicksCheck.IsChecked = s.ShowClicksInRecordings;
        ShowKeysCheck.IsChecked = s.ShowKeysInRecordings;
        RecordingKeysCombo.Visibility = s.ShowKeysInRecordings ? Visibility.Visible : Visibility.Collapsed;
        SelectComboByTag(RecordingKeysCombo, s.RecordingKeys.ToString());
        TrimRecordingsCheck.IsChecked = s.TrimRecordings;
        TrimAmountCard.Visibility = s.TrimRecordings ? Visibility.Visible : Visibility.Collapsed;
        SelectComboByTag(TrimStartCombo, s.TrimRecordingStartSeconds.ToString(CultureInfo.InvariantCulture));
        SelectComboByTag(TrimEndCombo, s.TrimRecordingEndSeconds.ToString(CultureInfo.InvariantCulture));
        OpenTrimCheck.IsChecked = s.OpenTrimAfterRecording;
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
            _settingsService.Settings.OpenTrimAfterRecording,
            OpenTrimCheck.IsChecked == true,
            value => _settingsService.Settings.OpenTrimAfterRecording = value,
            value => OpenTrimCheck.IsChecked = value);
    }
}
