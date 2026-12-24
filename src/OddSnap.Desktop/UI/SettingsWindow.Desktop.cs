using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using OddSnap.Capture;
using OddSnap.Toolkit;

namespace OddSnap.UI;

public partial class SettingsWindow
{
    /// <summary>An app of a Mac is in the Applications folder and needs no other entry.</summary>
    partial void HideWhatIsNotHere()
    {
        if (!SystemLook.IsMac)
            return;
        StartMenuShortcutCard.Visibility = Visibility.Collapsed;
        SettingsTab.Tag = "\uE713"; // the gear that General has on a Mac
    }

    /// <summary>
    /// In macOS 26 it is a panel with some room around it. Before and after, it is the left side of the window, as in GNOME. The
    /// buttons of a Mac are on it, those of GNOME are over the page, and the title of the page says where one is.
    /// </summary>
    partial void PutSidebarOnGlass(bool narrow)
    {
        var glass = Desktop.Current.Glass;
        if (SystemLook.IsMac && glass == GlassKind.None)
            return;
        bool panel = glass == GlassKind.Liquid && !OperatingSystem.IsMacOSVersionAtLeast(27);
        SidebarPane.SetResourceReference(Border.BackgroundProperty, "SidebarBackgroundBrush");
        SidebarPane.CornerRadius = new CornerRadius(panel ? 18 : 0);
        SidebarPane.Margin = new Thickness(panel ? 8 : 0);
        Grid.SetRow(SidebarPane, narrow ? 1 : 0);
        Grid.SetRowSpan(SidebarPane, narrow ? 1 : 2);
        SidebarPane.Padding = new Thickness(10, narrow || !SystemLook.IsMac ? 10 : panel ? 46 : glass == GlassKind.Liquid ? 52 : 40, 10, 0);
        // The page beside the menu starts next to the window buttons, a narrow one below them.
        ((Grid)TitleStrip.Parent!).RowDefinitions[0].Height = new GridLength(narrow ? OddSnapWindowChrome.TitleBarHeight : 14);
        System.Windows.Controls.Panel.SetZIndex(TitleStrip, 22);
        TitleText.Visibility = narrow ? Visibility.Visible : Visibility.Collapsed;
    }

    partial void HideWhatIsNotHereWhenCapturing()
    {
        HideCard(HdrCaptureCompatibleModeCheck); // about two ways of Windows to take the screen
        if (!ScreenCapture.CanSpanMonitors)
            HideCard(OverlayAllMonitorsCheck);
    }

    private static void HideCard(FrameworkElement setting) => ((Border)((Grid)setting.Parent!).Parent!).Visibility = Visibility.Collapsed;
}
