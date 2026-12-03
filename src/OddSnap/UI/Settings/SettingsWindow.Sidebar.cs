using System.Windows;
using System.Windows.Controls;
using OddSnap.Services;

namespace OddSnap.UI;

public partial class SettingsWindow
{
    private const double SidebarExpandedWidth = 232;
    private const double SidebarCompactWidth = 68;

    private void SidebarToggleButton_Click(object sender, RoutedEventArgs e)
    {
        var compact = !_settingsService.Settings.SettingsSidebarCompact;
        _settingsService.Settings.SettingsSidebarCompact = compact;
        _settingsService.Save();
        ApplySidebarMode(compact);
    }

    // Icon-only navigation rail, like Windows Settings' collapsed pane.
    private void ApplySidebarMode(bool compact)
    {
        SidebarColumn.Width = new GridLength(compact ? SidebarCompactWidth : SidebarExpandedWidth);
        var hidden = compact ? Visibility.Collapsed : Visibility.Visible;
        SidebarLogo.Visibility = hidden;
        SidebarIdentityText.Visibility = hidden;
        SidebarSearch.Visibility = hidden;
        NavScroller.Tag = compact ? "Compact" : null;

        var label = LocalizationService.Translate(compact ? "Expand navigation" : "Collapse navigation");
        SidebarToggleButton.ToolTip = label;
        System.Windows.Automation.AutomationProperties.SetName(SidebarToggleButton, label);

        // In the rail, the page name moves into a tooltip.
        if (NavScroller.Content is System.Windows.Controls.Panel nav)
            foreach (var item in nav.Children.OfType<System.Windows.Controls.RadioButton>())
                item.ToolTip = compact ? item.Content : null;
    }
}
