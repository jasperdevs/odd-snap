using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using OddSnap.Helpers;
using OddSnap.Models;
using OddSnap.Services;
using OddSnap.UI.Controls;

namespace OddSnap.UI;

/// <summary>The setup demonstration on its own, opened from Settings.</summary>
internal sealed class TutorialWindow : Window
{
    public TutorialWindow(AppSettings settings)
    {
        Title = LocalizationService.Translate("How it works");
        Width = 480;
        SizeToContent = SizeToContent.Height;
        ResizeMode = ResizeMode.NoResize;
        ShowInTaskbar = false;
        WindowStartupLocation = WindowStartupLocation.CenterOwner;
        FontFamily = UiChrome.UiFontFamily;
        SetResourceReference(BackgroundProperty, "SolidBackgroundFillColorBaseBrush");

        var tutorial = new CaptureTutorial { Margin = new Thickness(24, 20, 24, 20) };
        var (modifiers, key) = settings.GetToolHotkey("rect");
        if (key != 0)
            tutorial.SetShortcut(HotkeyFormatter.Format(modifiers, key));

        var root = new Border { Child = tutorial };
        Content = root;
        OddSnapUiCaptureVisibility.Track(this);
        UiScale.ApplyToWindow(this, root, scaleWindowBounds: false);
        SourceInitialized += (_, _) =>
        {
            var hwnd = new System.Windows.Interop.WindowInteropHelper(this).Handle;
            Native.Dwm.TrySetImmersiveDarkMode(hwnd, Theme.IsDark);
            Native.Dwm.TryBlendTitleBar(hwnd, Theme.Contrast is null && TryFindResource("SolidBackgroundFillColorBaseBrush") is System.Windows.Media.SolidColorBrush background
                ? background.Color
                : null);
        };
        PreviewKeyDown += (_, e) =>
        {
            if (e.Key != Key.Escape)
                return;

            e.Handled = true;
            Close();
        };
    }
}
