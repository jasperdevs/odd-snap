using System.Windows;
using System.Windows.Controls;
using OddSnap.Services;
using OddSnap.UI.Controls;

namespace OddSnap.UI;

public partial class SettingsWindow
{
    // Windows Settings does the same: when narrow the menu opens over the page, and cards stop growing at 1000.
    private const double NarrowBelowWidth = 760;
    private const double MaxPageWidth = 1000;
    private const double PageBottomSpace = 24;
    private bool? _narrow;
    private bool _menuOpen;
    private System.Windows.Controls.RadioButton? _currentTab;

    /// <summary>A small window by default; smaller still on low-resolution screens.</summary>
    internal static double GetPreferredHeight(double workAreaHeight) => Math.Clamp(workAreaHeight * 0.75, 480, 634);

    private void UpdateResponsiveLayout()
    {
        bool narrow = ActualWidth < NarrowBelowWidth * UiScale.Current && Look.SystemMenuWidth == 0;
        if (_narrow != narrow)
            ApplySidebarMode(narrow);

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

    /// <summary>On a Mac the menu is a panel of glass that reaches to the top of the window.</summary>
    partial void PutSidebarOnGlass(bool narrow);

    /// <summary>The page, a word or the colors of the menu are others now. For a system that shows the menu by itself.</summary>
    partial void MenuChanged();

    private void ApplySidebarMode(bool narrow)
    {
        _narrow = narrow;
        // In a narrow window it takes no room of its own.
        Grid.SetColumnSpan(SidebarPane, narrow ? 2 : 1);
        if (narrow)
            SidebarPane.SetResourceReference(Border.BackgroundProperty, "SolidBackgroundFillColorQuarternaryBrush");
        else
            SidebarPane.Background = null;
        PutSidebarOnGlass(narrow);
        MenuButton.Visibility = SearchButton.Visibility = narrow ? Visibility.Visible : Visibility.Collapsed;
        SetMenuOpen(false);
    }

    /// <summary>Only matters in a narrow window; in a wide one the menu is always there.</summary>
    private void SetMenuOpen(bool open)
    {
        bool slide = open && !_menuOpen && !Motion.Disabled;
        _menuOpen = open;
        // The menu of the system is above the room of ours.
        SidebarPane.Visibility = Look.SystemMenuWidth > 0 ? Visibility.Hidden : open || _narrow == false ? Visibility.Visible : Visibility.Collapsed;
        MenuDismissArea.Visibility = open ? Visibility.Visible : Visibility.Collapsed;
        SidebarOffset.BeginAnimation(System.Windows.Media.TranslateTransform.XProperty,
            slide ? Motion.FromTo(-SidebarPane.Width, 0, 200, Motion.SmoothOut) : null);
    }

    private void MenuButton_Click(object sender, RoutedEventArgs e)
    {
        SetMenuOpen(!_menuOpen);
        if (_menuOpen)
            _currentTab?.Focus();
    }

    private void SearchButton_Click(object sender, RoutedEventArgs e)
    {
        SetMenuOpen(true);
        UpdateLayout(); // it can't have the keyboard before it is there
        SettingsSearchBox.Focus();
    }

    private void MenuDismissArea_MouseLeftButtonDown(object sender, System.Windows.Input.MouseButtonEventArgs e) => SetMenuOpen(false);

    /// <summary>The page that was opened: the menu goes away, and starts there next time.</summary>
    private void RememberPage()
    {
        SetMenuOpen(false);
        var opened = NavItems.Children.OfType<System.Windows.Controls.RadioButton>().FirstOrDefault(item => item.IsChecked == true);
        if (opened is not null)
            _currentTab = opened;
    }

    private void HookNavigationKeys()
    {
        // Not the Preview event: a shortcut box that is recording comes first.
        KeyDown += (_, e) =>
        {
            if (e.Key != System.Windows.Input.Key.Escape || !_menuOpen)
                return;
            SetMenuOpen(false);
            e.Handled = true;
        };
    }
}
