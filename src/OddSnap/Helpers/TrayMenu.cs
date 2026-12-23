using System.Windows;
using System.Windows.Controls;
using System.Windows.Interop;
using System.Windows.Media;

namespace OddSnap.Helpers;

/// <summary>
/// Tray context menu using the Windows 11 menu style (WPF-UI ContextMenu, loaded app-wide).
/// A tiny invisible host window gives the menu a foreground owner so it dismisses normally.
/// </summary>
internal sealed class TrayMenu
{
    private readonly ContextMenu _menu = new();

    public void Add(string text, string? shortcut, ImageSource? icon, Action onClick)
    {
        var item = new MenuItem { Header = text, InputGestureText = shortcut ?? string.Empty };
        if (icon is not null)
            item.Icon = new System.Windows.Controls.Image { Source = icon, Width = 20, Height = 20 };
        item.Click += (_, _) => onClick();
        _menu.Items.Add(item);
    }

    public void AddSeparator() => _menu.Items.Add(new Separator());

    public void ShowAtCursor()
    {
        var host = new Window
        {
            WindowStyle = WindowStyle.None,
            AllowsTransparency = true,
            Background = System.Windows.Media.Brushes.Transparent,
            ShowInTaskbar = false,
            ShowActivated = true,
            Topmost = true,
            Width = 0,
            Height = 0,
        };
        // The menu gets the scaling of the monitor its owner is on.
        UI.WindowPlacement.MoveTo(host, new System.Drawing.Rectangle(System.Windows.Forms.Cursor.Position, new System.Drawing.Size(1, 1)));
        host.Show();
        host.Activate();
        SetForegroundWindow(new WindowInteropHelper(host).Handle);

        _menu.Placement = System.Windows.Controls.Primitives.PlacementMode.MousePoint;
        _menu.PlacementTarget = host;
        _menu.Closed += (_, _) => host.Close();
        _menu.IsOpen = true;
    }

    [System.Runtime.InteropServices.DllImport("user32.dll")]
    private static extern bool SetForegroundWindow(IntPtr hWnd);
}
