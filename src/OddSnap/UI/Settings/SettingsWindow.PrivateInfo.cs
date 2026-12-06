using System.Windows;
using System.Windows.Controls;

namespace OddSnap.UI;

public partial class SettingsWindow
{
    private void LoadPrivateInfoSettings()
    {
        HidePrivateInfoCheck.IsChecked = _settingsService.Settings.HidePrivateInfo;
        PrivateInfoKeywordsBox.Text = _settingsService.Settings.PrivateInfoKeywords ?? "";
        UpdatePrivateInfoCard();
    }

    private void UpdatePrivateInfoCard()
        => PrivateInfoKeywordsCard.Visibility = HidePrivateInfoCheck.IsChecked == true ? Visibility.Visible : Visibility.Collapsed;

    private void HidePrivateInfoCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressGeneralPreferenceChange)
            return;

        var selected = HidePrivateInfoCheck.IsChecked == true;
        UpdateGeneralPreference(
            "settings.hide-private-info",
            "Hide private info",
            _settingsService.Settings.HidePrivateInfo,
            selected,
            value => _settingsService.Settings.HidePrivateInfo = value,
            value => HidePrivateInfoCheck.IsChecked = value);
        UpdatePrivateInfoCard();
        if (selected && PrivateInfoKeywordsBox.Text.Length == 0)
            Dispatcher.BeginInvoke(() => PrivateInfoKeywordsBox.Focus(), System.Windows.Threading.DispatcherPriority.Input);
    }

    private void PrivateInfoKeywordsBox_TextChanged(object sender, TextChangedEventArgs e)
    {
        if (!IsLoaded || _suppressGeneralPreferenceChange)
            return;

        UpdateGeneralPreference(
            "settings.private-info-keywords",
            "Words to hide",
            _settingsService.Settings.PrivateInfoKeywords,
            PrivateInfoKeywordsBox.Text,
            value => _settingsService.Settings.PrivateInfoKeywords = value,
            value => PrivateInfoKeywordsBox.Text = value ?? "");
    }
}
