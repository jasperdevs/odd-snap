using System.Windows;
using System.Windows.Controls;
using OddSnap.Capture;
using OddSnap.Models;
using OddSnap.Services;
using ComboBox = System.Windows.Controls.ComboBox;
using ComboBoxItem = System.Windows.Controls.ComboBoxItem;

namespace OddSnap.UI;

/// <summary>Recording page: camera (facecam) overlay settings.</summary>
public partial class SettingsWindow
{
    private void LoadWebcamSettings()
    {
        var s = _settingsService.Settings;
        RecordWebcamCheck.IsChecked = s.RecordWebcam;
        WebcamPlacementCard.Visibility = s.RecordWebcam ? Visibility.Visible : Visibility.Collapsed;
        SelectComboByTag(WebcamPositionCombo, s.WebcamPosition.ToString());
        SelectComboByTag(WebcamSizeCombo, s.WebcamSize.ToString());
    }

    private async Task PopulateWebcamDevicesAsync()
    {
        IReadOnlyList<(string Id, string Name)> cameras;
        try
        {
            cameras = await WebcamSource.GetCamerasAsync();
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("settings.webcam-devices", "Could not list cameras.", ex);
            cameras = Array.Empty<(string, string)>();
        }

        _suppressRecordingPreferenceChange = true;
        try
        {
            WebcamDeviceCombo.Items.Clear();
            foreach (var (id, name) in cameras)
            {
                var item = CreateAudioDeviceItem(name, id, "WebcamDevice");
                WebcamDeviceCombo.Items.Add(item);
                if (id == _settingsService.Settings.WebcamDeviceId)
                    WebcamDeviceCombo.SelectedItem = item;
            }
            if (WebcamDeviceCombo.SelectedIndex < 0 && WebcamDeviceCombo.Items.Count > 0)
                WebcamDeviceCombo.SelectedIndex = 0;

            WebcamDeviceCombo.Visibility = cameras.Count > 0 ? Visibility.Visible : Visibility.Collapsed;
            if (cameras.Count == 0)
                WebcamStatusText.Text = LocalizationService.Translate("No camera found.");
        }
        finally
        {
            _suppressRecordingPreferenceChange = false;
        }
    }

    private void RecordWebcamCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressRecordingPreferenceChange) return;

        var selected = RecordWebcamCheck.IsChecked == true;
        UpdateRecordingPreference(
            "settings.record-webcam",
            "Camera in recordings",
            _settingsService.Settings.RecordWebcam,
            selected,
            value =>
            {
                _settingsService.Settings.RecordWebcam = value;
                WebcamPlacementCard.Visibility = value ? Visibility.Visible : Visibility.Collapsed;
            },
            value => RecordWebcamCheck.IsChecked = value);
    }

    private void WebcamDeviceCombo_Changed(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded || _suppressRecordingPreferenceChange) return;
        if (WebcamDeviceCombo.SelectedItem is not ComboBoxItem item) return;

        var previous = _settingsService.Settings.WebcamDeviceId;
        UpdateRecordingPreference(
            "settings.webcam-device",
            "Camera",
            previous,
            item.Tag as string,
            value => _settingsService.Settings.WebcamDeviceId = value,
            value => SelectComboByTag(WebcamDeviceCombo, value ?? string.Empty));
    }

    private void WebcamPositionCombo_Changed(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded || _suppressRecordingPreferenceChange) return;
        if (WebcamPositionCombo.SelectedItem is not ComboBoxItem { Tag: string tag } ||
            !Enum.TryParse<WebcamPosition>(tag, out var position)) return;

        UpdateRecordingPreference(
            "settings.webcam-position",
            "Camera position",
            _settingsService.Settings.WebcamPosition,
            position,
            value => _settingsService.Settings.WebcamPosition = value,
            value => SelectComboByTag(WebcamPositionCombo, value.ToString()));
    }

    private void WebcamSizeCombo_Changed(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded || _suppressRecordingPreferenceChange) return;
        if (WebcamSizeCombo.SelectedItem is not ComboBoxItem { Tag: string tag } ||
            !Enum.TryParse<WebcamSize>(tag, out var size)) return;

        UpdateRecordingPreference(
            "settings.webcam-size",
            "Camera size",
            _settingsService.Settings.WebcamSize,
            size,
            value => _settingsService.Settings.WebcamSize = value,
            value => SelectComboByTag(WebcamSizeCombo, value.ToString()));
    }
}
