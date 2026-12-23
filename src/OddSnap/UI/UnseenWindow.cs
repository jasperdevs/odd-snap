using System.Windows;

namespace OddSnap.UI;

/// <summary>
/// For what needs a window to belong to: the tray menu, and Windows' share window. One see-through pixel without a frame.
/// </summary>
internal sealed class UnseenWindow : Window
{
    public UnseenWindow()
    {
        // The Windows 11 style makes every window at least 460 by 320, and that flashed before the menu or Settings came.
        Style = null;
        WindowStyle = WindowStyle.None;
        ResizeMode = ResizeMode.NoResize;
        AllowsTransparency = true;
        Background = System.Windows.Media.Brushes.Transparent;
        Opacity = 0;
        ShowInTaskbar = false;
        Width = Height = 1;
    }
}
