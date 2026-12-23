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
    internal const double TitleBarHeight = 32;

    /// <summary>
    /// For every window and dialog without a system title bar. To Windows it is still a normal one, so it gets the
    /// same corners and shadow as all others. A see-through window (AllowsTransparency) gets neither, and then a dialog
    /// can't be told apart from what is behind it. Call it after setting the resize mode.
    /// </summary>
    public static void Apply(Window window, string backgroundKey = "SolidBackgroundFillColorBaseBrush")
    {
        window.AllowsTransparency = false;
        window.WindowStyle = WindowStyle.SingleBorderWindow;
        window.SetResourceReference(System.Windows.Controls.Control.BackgroundProperty, backgroundKey);
        WindowChrome.SetWindowChrome(window, new WindowChrome
        {
            CaptionHeight = 0,
            CornerRadius = default,
            GlassFrameThickness = new Thickness(0, 0, 0, 1), // keeps the shadow
            ResizeBorderThickness = new Thickness(window.ResizeMode is ResizeMode.CanResize or ResizeMode.CanResizeWithGrip ? 8 : 0),
            UseAeroCaptionButtons = false
        });

        OddSnapUiCaptureVisibility.Track(window);
        window.SourceInitialized += (_, _) =>
        {
            var hwnd = new WindowInteropHelper(window).Handle;
            Dwm.TrySetWindowCornerPreference(hwnd, Dwm.DWMWCP_ROUND);
            Dwm.TrySetImmersiveDarkMode(hwnd, Theme.IsDark);
            // The size was worked out with the title bar that is not there.
            if (window.SizeToContent != SizeToContent.Manual)
                window.InvalidateMeasure();
        };
        WindowReveal.ShowWhenDrawn(window);
    }

    /// <summary>
    /// For what appears next to your work and is see-through while it fades and slides: the previews. They draw their
    /// own rounded corners, and Windows would only add its outline.
    /// </summary>
    public static void ApplyRoundedCorners(Window window)
    {
        OddSnapUiCaptureVisibility.Track(window);
        window.SourceInitialized += (_, _) =>
        {
            var hwnd = new WindowInteropHelper(window).Handle;
            Dwm.TrySetWindowCornerPreference(hwnd, Dwm.DWMWCP_DONOTROUND);
            Dwm.TrySetImmersiveDarkMode(hwnd, Theme.IsDark);
        };
    }

    /// <summary>
    /// The title bar of every window: the same color as the window, its name without an icon, and the window buttons.
    /// Call it after setting the resize mode.
    /// </summary>
    public static void BlendTitleBar(Window window)
    {
        UseOwnTitleBar(window);
        window.SourceInitialized += (_, _) =>
        {
            var hwnd = new WindowInteropHelper(window).Handle;
            Dwm.TrySetWindowCornerPreference(hwnd, Dwm.DWMWCP_ROUND);
            Dwm.TrySetImmersiveDarkMode(hwnd, Theme.IsDark);
        };
    }

    /// <summary>
    /// For a window whose content starts at the very top, next to the window buttons, as in Windows Settings. What can
    /// be clicked up there needs WindowChrome.IsHitTestVisibleInChrome; the rest moves the window.
    /// </summary>
    public static void ExtendIntoTitleBar(Window window) => UseOwnTitleBar(window, "ExtendedTitleBarWindow");

    /// <summary>How much of the top moves the window.</summary>
    public static void SetTitleBarHeight(Window window, double height)
    {
        if (WindowChrome.GetWindowChrome(window) is { IsFrozen: false } chrome)
            chrome.CaptionHeight = Math.Max(0, height - chrome.ResizeBorderThickness.Top);
    }

    private static void UseOwnTitleBar(Window window, string template = "OwnTitleBarWindow")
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
        window.SetResourceReference(System.Windows.Controls.Control.TemplateProperty, template);
        window.Loaded += (_, _) => SnapLayouts.Attach(window);
        window.CommandBindings.Add(new CommandBinding(SystemCommands.MinimizeWindowCommand, (_, _) => SystemCommands.MinimizeWindow(window)));
        window.CommandBindings.Add(new CommandBinding(SystemCommands.MaximizeWindowCommand, (_, _) => SystemCommands.MaximizeWindow(window)));
        window.CommandBindings.Add(new CommandBinding(SystemCommands.RestoreWindowCommand, (_, _) => SystemCommands.RestoreWindow(window)));
        window.CommandBindings.Add(new CommandBinding(SystemCommands.CloseWindowCommand, (_, _) => SystemCommands.CloseWindow(window)));
    }
}
