using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using OddSnap.Toolkit;
using OddSnap.UI.Controls;

namespace OddSnap.UI;

/// <summary>
/// Windows have the frame, buttons and title bar that the system gives them. Only what floats over your work, and the
/// questions, which have no title bar on either system, are round panels without one.
/// </summary>
public static class OddSnapWindowChrome
{
    /// <summary>Since macOS 26 windows with a sidebar have a tall one, with the buttons further from the corner.</summary>
    internal static double TitleBarHeight => !SystemLook.IsMac ? 46 : HasTallTitleBar ? 52 : 32;
    internal static bool HasTallTitleBar => Desktop.Current.Glass == GlassKind.Liquid;

    /// <summary>What the red, yellow and green button of a Mac take.</summary>
    private static double MacButtonsWidth => HasTallTitleBar ? 82 : 68;

    private static double PanelRadius => SystemLook.IsMac || !Desktop.Current.BlendsWindows ? Look.SurfaceRadius : 14;

    public static void Apply(Window window, string backgroundKey = "SolidBackgroundFillColorBaseBrush")
    {
        WindowReveal.ShowWhenDrawn(window);
        OddSnapUiCaptureVisibility.Track(window);
        if (window is CaptureToolbarWindow or WhatsNewWindow or ThemedConfirmDialog)
        {
            window.WindowStyle = WindowStyle.None;
            window.AllowsTransparency = true;
            window.SetResourceReference(System.Windows.Controls.Control.BackgroundProperty, backgroundKey);
            window.Loaded += (_, _) => RoundOff(window);
            window.SizeChanged += (_, _) => RoundOff(window);
            return;
        }

        window.SetResourceReference(System.Windows.Controls.Control.BackgroundProperty, backgroundKey);
        // The window draws its own title bar on Windows. The system has one already.
        window.SourceInitialized += (_, _) =>
        {
            if (Find<OddSnapTitleBar>(window.Content as DependencyObject) is not { } own)
                return;
            own.Visibility = Visibility.Collapsed;
            if (own.Parent is Grid grid && grid.RowDefinitions.Count > Grid.GetRow(own))
                grid.RowDefinitions[Grid.GetRow(own)].Height = GridLength.Auto;
        };
    }

    /// <summary>The card in it is drawn with straight corners, because Windows rounds the window.</summary>
    private static void RoundOff(Window window)
    {
        window.Clip = new RectangleGeometry(new Rect(window.RenderSize), PanelRadius, PanelRadius);
        if (window.Content is not Border card)
            return;
        card.CornerRadius = new CornerRadius(PanelRadius);
        if (!OperatingSystem.IsLinux())
            return;
        // Nothing there gives it a shadow. This is the line around the other windows, see WindowFrame.
        card.BorderThickness = new Thickness(1);
        card.BorderBrush = new SolidColorBrush(Theme.IsDark ? System.Windows.Media.Color.FromArgb(0x1E, 255, 255, 255) : System.Windows.Media.Color.FromArgb(0x1E, 0, 0, 0));
    }

    /// <summary>The previews draw their own corners.</summary>
    public static void ApplyRoundedCorners(Window window) => OddSnapUiCaptureVisibility.Track(window);

    /// <summary>The title bar of the system takes the color of the window by itself.</summary>
    public static void BlendTitleBar(Window window) { }

    /// <summary>The content goes on beside the window buttons, as in the settings of both systems.</summary>
    public static void ExtendIntoTitleBar(Window window)
    {
        if (window.FindName("TitleStrip") is not StackPanel strip || window.FindName("TitleText") is not TextBlock title)
            return;
        window.ExtendsIntoTitleBar = true;
        window.TitleBarHeight = TitleBarHeight;
        strip.Margin = new Thickness(SystemLook.IsMac ? MacButtonsWidth : 6, 0, 0, 0);
        title.FontWeight = SystemLook.IsMac ? FontWeights.SemiBold : FontWeights.Bold;
        System.Windows.Shell.WindowChrome.SetWindowChrome(window, new System.Windows.Shell.WindowChrome { CaptionHeight = TitleBarHeight });
    }

    public static void SetTitleBarHeight(Window window, double height)
    {
        if (System.Windows.Shell.WindowChrome.GetWindowChrome(window) is { } chrome)
            chrome.CaptionHeight = height;
    }

    private static T? Find<T>(DependencyObject? from) where T : DependencyObject
    {
        if (from is null or T)
            return from as T;
        return LogicalTreeHelper.GetChildren(from).OfType<DependencyObject>().Select(Find<T>).FirstOrDefault(found => found is not null);
    }
}

/// <summary>A window is only put on the screen with its picture here, so nothing has to be hidden until then.</summary>
internal static class WindowReveal
{
    public static void ShowWhenDrawn(Window window) => WindowPlacement.KeepCenteredWhileOpening(window);
}

/// <summary>Only Windows has these. The name is used in the title bar of the shared resources.</summary>
public static class SnapLayouts
{
    public static readonly DependencyProperty IsHotProperty =
        DependencyProperty.RegisterAttached("IsHot", typeof(bool), typeof(SnapLayouts), new PropertyMetadata(false));

    public static bool GetIsHot(DependencyObject button) => (bool)button.GetValue(IsHotProperty)!;
    public static void SetIsHot(DependencyObject button, bool hot) => button.SetValue(IsHotProperty, hot);
}

internal static class WindowsShortcutRecording
{
    /// <summary>What the system keeps for itself never gets here, and it does not let anyone change that.</summary>
    public static void Attach(System.Windows.Controls.TextBox box) { }
}

internal static partial class PopupWindowHelper
{
    public static void ApplyNoActivateChrome(Window window)
    {
        window.ShowActivated = false;
        nint handle = new System.Windows.Interop.WindowInteropHelper(window).Handle;
        Toolkit.Desktop.Current.SetFree(handle);
        Toolkit.Desktop.Current.AddShadow(handle);
    }

    private static (double X, double Y) GetScaleForPoint(System.Drawing.Point point)
    {
        var monitors = Toolkit.Desktop.Current.Monitors;
        double scale = (monitors.FirstOrDefault(monitor => monitor.Bounds.Contains(point)) ?? monitors[0]).Scale;
        return (scale, scale);
    }
}
