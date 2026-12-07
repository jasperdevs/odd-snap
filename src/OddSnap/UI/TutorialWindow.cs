using System.Windows;
using System.Windows.Controls;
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

        var done = new Wpf.Ui.Controls.Button
        {
            Content = LocalizationService.Translate("Done"),
            Appearance = Wpf.Ui.Controls.ControlAppearance.Primary,
            MinWidth = 120,
            HorizontalAlignment = System.Windows.HorizontalAlignment.Right,
            IsDefault = true,
            IsCancel = true,
        };
        done.Click += (_, _) => Close();

        // Buttons sit on their own strip at the bottom, like in Windows dialogs.
        var footer = new Border { Padding = new Thickness(24, 16, 24, 16), BorderThickness = new Thickness(0, 1, 0, 0), Child = done };
        footer.SetResourceReference(Border.BorderBrushProperty, "DividerStrokeColorDefaultBrush");
        var layout = new DockPanel();
        DockPanel.SetDock(footer, Dock.Bottom);
        layout.Children.Add(footer);
        layout.Children.Add(tutorial);

        var root = new Border { Child = layout };
        Content = root;
        OddSnapUiCaptureVisibility.Track(this);
        WindowReveal.ShowWhenDrawn(this);
        UiScale.ApplyToWindow(this, root, scaleWindowBounds: false);
        SourceInitialized += (_, _) =>
        {
            var hwnd = new System.Windows.Interop.WindowInteropHelper(this).Handle;
            Native.Dwm.TrySetImmersiveDarkMode(hwnd, Theme.IsDark);
            Native.Dwm.TryBlendTitleBar(hwnd, Theme.Contrast is null && TryFindResource("SolidBackgroundFillColorBaseBrush") is System.Windows.Media.SolidColorBrush background
                ? background.Color
                : null);
        };
    }
}
