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
        ColorSidebar();
        Theme.Changed += ColorSidebar;
        Closed += (_, _) => Theme.Changed -= ColorSidebar;
    }

    /// <summary>As in the settings of macOS: the icon in its color on a dark tile, or white on a tile of that color in a light window.</summary>
    private void ColorSidebar()
    {
        foreach (var (tab, dark, light) in new[]
        {
            (SettingsTab, 0xA1A1A8, 0x8E8E93), (ToastTab, 0x409CFF, 0x007AFF), (HotkeysTab, 0xFF9F0A, 0xFF9500), (CaptureTab, 0x30D158, 0x34C759),
            (RecordingTab, 0xFF5349, 0xFF3B30), (OcrTab, 0xC77DFF, 0xAF52DE), (StickersTab, 0xFFD60A, 0xF5B800), (HistoryTab, 0x5EDCE6, 0x30B0C7),
            (UploadsTab, 0xFF6FA5, 0xFF2D55), (AboutTab, 0x8C8AFF, 0x5856D6)
        })
        {
            tab.Background = Solid(Theme.IsDark ? 0x17171A : light);
            tab.BorderBrush = Solid(Theme.IsDark ? dark : 0xFFFFFF);
        }

        static SolidColorBrush Solid(int color)
        {
            var brush = new SolidColorBrush(System.Windows.Media.Color.FromRgb((byte)(color >> 16), (byte)(color >> 8), (byte)color));
            brush.Freeze();
            return brush;
        }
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
