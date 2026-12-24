using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using OddSnap.Helpers;
using OddSnap.Models;
using OddSnap.Services;
using Orientation = System.Windows.Controls.Orientation;
using Size = System.Windows.Size;
using UiButton = Wpf.Ui.Controls.Button;
using UiControlAppearance = Wpf.Ui.Controls.ControlAppearance;

namespace OddSnap.UI;

/// <summary>Quick list of capture actions, laid out like a Windows 11 command bar flyout.</summary>
internal sealed class CaptureToolbarWindow : Window
{
    private bool _isClosing;

    public string? SelectedTool { get; private set; }

    public CaptureToolbarWindow(AppSettings settings)
    {
        Title = LocalizationService.Translate("Capture");
        ResizeMode = ResizeMode.NoResize;
        OddSnapWindowChrome.Apply(this, "SolidBackgroundFillColorQuarternaryBrush");
        ShowInTaskbar = false;
        Topmost = true;
        SizeToContent = SizeToContent.WidthAndHeight;
        WindowStartupLocation = WindowStartupLocation.Manual;
        FontFamily = UiChrome.UiFontFamily;

        var monitor = WindowPlacement.AreaUnderMouse();
        var area = PopupWindowHelper.PhysicalPixelsToDips(monitor, monitor.Location);
        var panel = new EvenColumns { MaxWidth = Math.Min(760, Math.Max(180, area.Width / UiScale.Current - 80)) };
        KeyboardNavigation.SetDirectionalNavigation(panel, KeyboardNavigationMode.Cycle);
        KeyboardNavigation.SetTabNavigation(panel, KeyboardNavigationMode.Cycle);
        foreach (var tool in ToolbarLayout.GetOrderedCaptureActions(settings))
            panel.Children.Add(CreateToolButton(tool, settings));

        var card = new Border
        {
            Child = panel,
            Padding = new Thickness(2),
            BorderThickness = Look.Outline
        };
        card.SetResourceReference(Border.BackgroundProperty, Look.PanelBrush);
        card.SetResourceReference(Border.BorderBrushProperty, "SurfaceStrokeColorDefaultBrush");
        Content = card;
        LocalizationService.ApplyTo(this);
        UiScale.ApplyToWindow(this, card, scaleWindowBounds: false);
        WindowPlacement.PlaceWhileOpening(this, () =>
        {
            var room = WindowPlacement.MoveTo(this, monitor);
            WindowPlacement.Put(this, room.Left + Math.Max(0, (room.Width - ActualWidth) / 2), room.Top + 12);
        });
        Loaded += (_, _) => panel.Children.OfType<UiButton>().FirstOrDefault()?.Focus();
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
        content.Children.Add(ToolIcons.CreateToolIconElement(tool.Id, 20));
        content.Children.Add(text);

        var button = new UiButton
        {
            Content = content,
            Appearance = UiControlAppearance.Transparent,
            HorizontalAlignment = System.Windows.HorizontalAlignment.Stretch,
            HorizontalContentAlignment = System.Windows.HorizontalAlignment.Left,
            BorderThickness = new Thickness(0),
            Height = 36,
            Padding = new Thickness(12, 0, 12, 0),
            Margin = new Thickness(2),
            Cursor = System.Windows.Input.Cursors.Hand,
            ToolTip = key == 0 ? label : $"{label} ({HotkeyFormatter.Format(modifiers, key)})"
        };
        AutomationProperties.SetName(button, label);
        button.Click += (_, _) =>
        {
            SelectedTool = tool.Id;
            CloseOnce();
        };
        return button;
    }

    /// <summary>Columns of one width, so the icons are below each other: as few rows as fit, with the last one as full as it can be.</summary>
    private sealed class EvenColumns : System.Windows.Controls.Panel
    {
        private int _columns = 1;

        protected override Size MeasureOverride(Size availableSize)
        {
            double width = 0, height = 0;
            foreach (var button in Children.OfType<UIElement>())
            {
                button.Measure(availableSize);
                width = Math.Max(width, button.DesiredSize.Width);
                height = Math.Max(height, button.DesiredSize.Height);
            }

            if (width == 0)
                return default;
            _columns = Columns(Children.Count, availableSize.Width / width);
            return new Size(width * _columns, height * Math.Ceiling(Children.Count / (double)_columns));
        }

        protected override Size ArrangeOverride(Size finalSize)
        {
            if (Children.Count == 0)
                return finalSize;
            double width = finalSize.Width / _columns, height = finalSize.Height / Math.Ceiling(Children.Count / (double)_columns);
            for (int i = 0; i < Children.Count; i++)
                Children[i].Arrange(new Rect(i % _columns * width, i / _columns * height, width, height));
            return finalSize;
        }
    }

    /// <param name="fitting">How many there is room for next to each other.</param>
    internal static int Columns(int buttons, double fitting)
    {
        double rows = Math.Ceiling(buttons / Math.Max(1, Math.Floor(fitting)));
        return (int)Math.Ceiling(buttons / rows);
    }
}
