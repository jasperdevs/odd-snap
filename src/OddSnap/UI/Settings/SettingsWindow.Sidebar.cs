using System.Windows;
using System.Windows.Controls;
using OddSnap.Services;
using OddSnap.UI.Controls;

namespace OddSnap.UI;

public partial class SettingsWindow
{
    private const double SidebarExpandedWidth = 208;
    private const double SidebarCompactWidth = 68;

    // Windows Settings does the same: icons only when narrow, and cards that stop growing at 1000.
    private const double CompactBelowWidth = 760;
    private const double MaxPageWidth = 1000;
    private const double PageBottomSpace = 24;
    private bool? _appliedCompact;

    /// <summary>A small window by default; smaller still on low-resolution screens.</summary>
    internal static double GetPreferredHeight(double workAreaHeight) => Math.Clamp(workAreaHeight * 0.75, 480, 634);

    private void UpdateResponsiveLayout()
    {
        bool compact = _settingsService.Settings.SettingsSidebarCompact || ActualWidth < CompactBelowWidth;
        if (_appliedCompact != compact)
            ApplySidebarMode(compact);

        FitPagesToWidth();
    }

    /// <summary>Pages are as wide as the window allows, up to a comfortable reading width.</summary>
    private void FitPagesToWidth()
    {
        if (PageHost.ActualWidth <= 0)
            return; // laid out later, and this runs again then

        foreach (var page in PageHost.Children.OfType<FrameworkElement>()
                     .Select(child => child is LazyPage lazy ? lazy.Page : child)
                     .OfType<ScrollViewer>())
        {
            if (page.Content is not FrameworkElement content)
                continue;

            // Scroll under the window edge; the space below the last card belongs to the content.
            if (page.Padding.Bottom > 0)
                page.Padding = new Thickness(page.Padding.Left, page.Padding.Top, page.Padding.Right, 0);

            double available = PageHost.ActualWidth - page.Padding.Left - page.Padding.Right;
            content.Margin = new Thickness(0, 0, Math.Max(0, available - MaxPageWidth), PageBottomSpace);
        }
    }

    private void SidebarToggleButton_Click(object sender, RoutedEventArgs e)
    {
        var compact = !_settingsService.Settings.SettingsSidebarCompact;
        _settingsService.Settings.SettingsSidebarCompact = compact;
        _settingsService.Save();
        UpdateResponsiveLayout();
    }

    // Icon-only navigation rail, like Windows Settings' collapsed pane.
    private void ApplySidebarMode(bool compact)
    {
        bool animate = _appliedCompact is not null && IsLoaded && !Motion.Disabled;
        _appliedCompact = compact;
        // Below the threshold the pane is always compact, so the button could not do anything.
        SidebarToggleButton.IsEnabled = !IsLoaded || ActualWidth >= CompactBelowWidth;
        double from = SidebarPane.ActualWidth, to = compact ? SidebarCompactWidth : SidebarExpandedWidth;
        SidebarPane.BeginAnimation(WidthProperty, null);
        SidebarPane.Width = to;
        if (animate)
        {
            var resize = Motion.FromTo(from, to, 200, Motion.SmoothOut);
            resize.FillBehavior = System.Windows.Media.Animation.FillBehavior.Stop;
            SidebarPane.BeginAnimation(WidthProperty, resize);
        }

        var hidden = compact ? Visibility.Collapsed : Visibility.Visible;
        SidebarLogo.Visibility = hidden;
        SidebarIdentityText.Visibility = hidden;
        SidebarSearch.Visibility = hidden;
        NavScroller.Tag = compact ? "Compact" : null;

        var label = LocalizationService.Translate(compact ? "Expand navigation" : "Collapse navigation");
        SidebarToggleButton.ToolTip = label;
        System.Windows.Automation.AutomationProperties.SetName(SidebarToggleButton, label);

        // In the rail, the page name moves into a tooltip.
        foreach (var item in NavItems.Children.OfType<System.Windows.Controls.RadioButton>())
            item.ToolTip = compact ? item.Content : null;
    }
}
