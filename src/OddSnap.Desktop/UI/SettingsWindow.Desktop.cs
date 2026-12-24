using System.Windows;
using System.Windows.Controls;
using OddSnap.Capture;

namespace OddSnap.UI;

public partial class SettingsWindow
{
    /// <summary>An app of a Mac is in the Applications folder and needs no other entry.</summary>
    partial void HideWhatIsNotHere()
    {
        if (SystemLook.IsMac)
            StartMenuShortcutCard.Visibility = Visibility.Collapsed;
    }

    partial void HideWhatIsNotHereWhenCapturing()
    {
        HideCard(HdrCaptureCompatibleModeCheck); // about two ways of Windows to take the screen
        if (!ScreenCapture.CanSpanMonitors)
            HideCard(OverlayAllMonitorsCheck);
    }

    private static void HideCard(FrameworkElement setting) => ((Border)((Grid)setting.Parent!).Parent!).Visibility = Visibility.Collapsed;
}
