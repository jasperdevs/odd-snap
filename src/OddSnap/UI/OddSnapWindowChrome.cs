using System.Windows;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Shell;
using OddSnap.Native;

namespace OddSnap.UI;

public static class OddSnapWindowChrome
{
    /// <summary>As in the OwnTitleBarWindow template in App.xaml.</summary>
    private const double TitleBarHeight = 32;

    public static void Apply(Window window)
    {
        WindowChrome.SetWindowChrome(window, new WindowChrome
        {
            CaptionHeight = 0,
            CornerRadius = new CornerRadius(7),
            GlassFrameThickness = new Thickness(0),
            ResizeBorderThickness = new Thickness(8),
            UseAeroCaptionButtons = false
        });

        ApplyRoundedCorners(window);
    }

    /// <summary>
    /// For transparent windows that draw their own rounded corners. Windows 11 rounds the window as well;
    /// on Windows 10 what the window draws is all there is.
    /// </summary>
    /// <param name="systemBorder">
    /// False for a window with room around it for its shadow: rounding it also gives it Windows' own border,
    /// which then shows as a frame around that room.
    /// </param>
    public static void ApplyRoundedCorners(Window window, bool systemBorder = true)
    {
        OddSnapUiCaptureVisibility.Track(window);
        window.SourceInitialized += (_, _) =>
        {
            var hwnd = new WindowInteropHelper(window).Handle;
            Dwm.TrySetWindowCornerPreference(hwnd, systemBorder ? Dwm.DWMWCP_ROUND : Dwm.DWMWCP_DONOTROUND);
            Dwm.TrySetImmersiveDarkMode(hwnd, Theme.IsDark);
        };
    }

    /// <summary>
    /// Makes the title bar part of the window: same color, no repeated icon and name. Windows 10 can't color
    /// its title bar, so there the window gets one of its own. Call it after setting the resize mode.
    /// </summary>
    public static void BlendTitleBar(Window window, string backgroundKey = "SolidBackgroundFillColorBaseBrush")
    {
        if (!Dwm.IsWindows11)
            UseOwnTitleBar(window);
        window.SourceInitialized += (_, _) => RefreshTitleBar(window, backgroundKey);
    }

    public static void RefreshTitleBar(Window window, string backgroundKey)
    {
        var hwnd = new WindowInteropHelper(window).Handle;
        if (hwnd == IntPtr.Zero)
            return;

        Dwm.TrySetImmersiveDarkMode(hwnd, Theme.IsDark);
        // A contrast theme keeps its own title bar colors.
        Dwm.TryBlendTitleBar(hwnd, Theme.Contrast is null && window.TryFindResource(backgroundKey) is SolidColorBrush background
            ? background.Color
            : null);
    }

    private static void UseOwnTitleBar(Window window)
    {
        double edge = window.ResizeMode is ResizeMode.CanResize or ResizeMode.CanResizeWithGrip ? 6 : 0;
        WindowChrome.SetWindowChrome(window, new WindowChrome
        {
            CaptionHeight = TitleBarHeight - edge,
            ResizeBorderThickness = new Thickness(edge),
            CornerRadius = default,
            GlassFrameThickness = new Thickness(0, 0, 0, 1), // keeps the shadow
            UseAeroCaptionButtons = false
        });
        window.SetResourceReference(System.Windows.Controls.Control.TemplateProperty, "OwnTitleBarWindow");
        window.CommandBindings.Add(new CommandBinding(SystemCommands.MinimizeWindowCommand, (_, _) => SystemCommands.MinimizeWindow(window)));
        window.CommandBindings.Add(new CommandBinding(SystemCommands.MaximizeWindowCommand, (_, _) => SystemCommands.MaximizeWindow(window)));
        window.CommandBindings.Add(new CommandBinding(SystemCommands.RestoreWindowCommand, (_, _) => SystemCommands.RestoreWindow(window)));
        window.CommandBindings.Add(new CommandBinding(SystemCommands.CloseWindowCommand, (_, _) => SystemCommands.CloseWindow(window)));
    }
}
