using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using OddSnap.Helpers;
using OddSnap.Models;
using OddSnap.Services;
using Orientation = System.Windows.Controls.Orientation;
using UiButton = Wpf.Ui.Controls.Button;
using UiControlAppearance = Wpf.Ui.Controls.ControlAppearance;

namespace OddSnap.UI;

/// <summary>Quick list of capture actions, laid out like a Windows 11 command bar flyout.</summary>
internal sealed class CaptureToolbarWindow : Window
{
    // Room around the card for its drop shadow (the window itself is transparent).
    private const double ShadowMargin = 24;

    private bool _isClosing;

    public event Action<string>? ToolRequested;

    public CaptureToolbarWindow(AppSettings settings)
    {
        Title = LocalizationService.Translate("Capture");
        WindowStyle = WindowStyle.None;
        ResizeMode = ResizeMode.NoResize;
        AllowsTransparency = true;
        Background = System.Windows.Media.Brushes.Transparent;
        ShowInTaskbar = false;
        Topmost = true;
        SizeToContent = SizeToContent.WidthAndHeight;
        WindowStartupLocation = WindowStartupLocation.Manual;
        FontFamily = UiChrome.UiFontFamily;

        var area = PopupWindowHelper.GetCurrentWorkArea();
        var panel = new WrapPanel { MaxWidth = Math.Min(760, Math.Max(180, area.Width / UiScale.Current - 80)) };
        KeyboardNavigation.SetDirectionalNavigation(panel, KeyboardNavigationMode.Cycle);
        KeyboardNavigation.SetTabNavigation(panel, KeyboardNavigationMode.Cycle);
        foreach (var tool in ToolbarLayout.GetOrderedCaptureActions(settings))
            panel.Children.Add(CreateToolButton(tool, settings));

        var card = new Border
        {
            Child = panel,
            Padding = new Thickness(4),
            Margin = new Thickness(ShadowMargin),
            CornerRadius = new CornerRadius(8),
            BorderThickness = new Thickness(1),
            Effect = new System.Windows.Media.Effects.DropShadowEffect
            {
                Color = Colors.Black,
                BlurRadius = 24,
                ShadowDepth = 6,
                Direction = 270,
                Opacity = Theme.IsDark ? 0.4 : 0.18
            }
        };
        card.SetResourceReference(Border.BackgroundProperty, "SolidBackgroundFillColorQuarternaryBrush");
        card.SetResourceReference(Border.BorderBrushProperty, "SurfaceStrokeColorDefaultBrush");
        Content = card;
        OddSnapUiCaptureVisibility.Track(this);
        UiScale.ApplyToWindow(this, card, scaleWindowBounds: false);
        Loaded += (_, _) =>
        {
            Left = area.Left + Math.Max(0, (area.Width - ActualWidth) / 2);
            Top = area.Top + 12 - ShadowMargin;
            panel.Children.OfType<UiButton>().FirstOrDefault()?.Focus();
        };
        // Closing a focused window deactivates it, and calling Close again then throws.
        Closing += (_, _) => _isClosing = true;
        Deactivated += (_, _) => CloseOnce();
        PreviewKeyDown += (_, e) =>
        {
            if (e.Key != Key.Escape) return;
            e.Handled = true;
            CloseOnce();
        };
    }

    private void CloseOnce()
    {
        if (!_isClosing)
            Close();
    }

    private UiButton CreateToolButton(ToolDef tool, AppSettings settings)
    {
        var label = LocalizationService.Translate(tool.Label);
        var (modifiers, key) = settings.GetToolHotkey(tool.Id);

        var text = new TextBlock { Text = label, FontSize = 14, Margin = new Thickness(8, 0, 0, 0), VerticalAlignment = VerticalAlignment.Center };
        var content = new StackPanel { Orientation = Orientation.Horizontal };
        content.Children.Add(ToolIcons.CreateToolIconElement(tool.Id, 16));
        content.Children.Add(text);

        var button = new UiButton
        {
            Content = content,
            Appearance = UiControlAppearance.Transparent,
            BorderThickness = new Thickness(0),
            Height = 36,
            Padding = new Thickness(11, 0, 11, 0),
            Margin = new Thickness(2),
            Cursor = System.Windows.Input.Cursors.Hand,
            ToolTip = key == 0 ? label : $"{label} ({HotkeyFormatter.Format(modifiers, key)})"
        };
        AutomationProperties.SetName(button, label);
        button.Click += (_, _) =>
        {
            CloseOnce();
            ToolRequested?.Invoke(tool.Id);
        };
        return button;
    }
}
