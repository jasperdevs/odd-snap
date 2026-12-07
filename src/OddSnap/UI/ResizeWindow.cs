using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using OddSnap.Helpers;
using OddSnap.Services;
using Wpf.Ui.Controls;
using Button = Wpf.Ui.Controls.Button;
using HorizontalAlignment = System.Windows.HorizontalAlignment;
using Orientation = System.Windows.Controls.Orientation;
using Size = System.Drawing.Size;
using TextBlock = System.Windows.Controls.TextBlock;

namespace OddSnap.UI;

/// <summary>Asks for a new picture size. Width and height always keep their proportions.</summary>
internal sealed class ResizeWindow : Window
{
    private const int MaxEdge = 16_000;

    private readonly Size _original;
    private readonly Wpf.Ui.Controls.TextBox _width = Field("Width");
    private readonly Wpf.Ui.Controls.TextBox _height = Field("Height");
    private readonly Button _accept;
    private bool _updating;

    public Size? Result { get; private set; }

    public ResizeWindow(Size original)
    {
        _original = original;
        Title = T("Resize");
        Width = 380;
        SizeToContent = SizeToContent.Height;
        ResizeMode = ResizeMode.NoResize;
        ShowInTaskbar = false;
        WindowStartupLocation = WindowStartupLocation.CenterScreen;
        FontFamily = UiChrome.UiFontFamily;
        SetResourceReference(BackgroundProperty, "SolidBackgroundFillColorBaseBrush");
        SetResourceReference(ForegroundProperty, "TextFillColorPrimaryBrush");

        var fields = new Grid { Margin = new Thickness(24, 20, 24, 0) };
        fields.ColumnDefinitions.Add(new ColumnDefinition());
        fields.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(28) });
        fields.ColumnDefinitions.Add(new ColumnDefinition());
        var left = new StackPanel { Children = { Caption("Width"), _width } };
        var times = new TextBlock { Text = "×", FontSize = 16, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Bottom, Margin = new Thickness(0, 0, 0, 6) };
        var right = new StackPanel { Children = { Caption("Height"), _height } };
        Grid.SetColumn(times, 1);
        Grid.SetColumn(right, 2);
        fields.Children.Add(left);
        fields.Children.Add(times);
        fields.Children.Add(right);

        var presets = new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(24, 12, 24, 20) };
        foreach (int percent in new[] { 25, 50, 75, 100, 200 })
        {
            var preset = new Button { Content = $"{percent}%", Margin = new Thickness(0, 0, 6, 0), MinWidth = 56, HorizontalContentAlignment = HorizontalAlignment.Center };
            preset.Click += (_, _) => SetSize(_original.Width * percent / 100d);
            presets.Children.Add(preset);
        }

        _accept = new Button { Content = T("Resize"), Appearance = ControlAppearance.Primary, MinWidth = 112, IsDefault = true, Margin = new Thickness(8, 0, 0, 0) };
        _accept.Click += (_, _) => { Result = Read(); Close(); };
        var cancel = new Button { Content = T("Cancel"), MinWidth = 112, IsCancel = true };
        cancel.Click += (_, _) => Close();
        var footer = new Border
        {
            Padding = new Thickness(24, 16, 24, 16),
            BorderThickness = new Thickness(0, 1, 0, 0),
            Child = new StackPanel { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Right, Children = { cancel, _accept } },
        };
        footer.SetResourceReference(Border.BorderBrushProperty, "DividerStrokeColorDefaultBrush");
        var layout = new StackPanel { Children = { fields, presets, footer } };
        Content = layout;

        _width.TextChanged += (_, _) => Follow(_width, _height, (double)_original.Height / _original.Width);
        _height.TextChanged += (_, _) => Follow(_height, _width, (double)_original.Width / _original.Height);
        SetSize(original.Width);
        Loaded += (_, _) => { _width.Focus(); _width.SelectAll(); };
        OddSnapUiCaptureVisibility.Track(this);
        WindowReveal.ShowWhenDrawn(this);
        UiScale.ApplyToWindow(this, layout, scaleWindowBounds: false);
        SourceInitialized += (_, _) =>
        {
            var hwnd = new System.Windows.Interop.WindowInteropHelper(this).Handle;
            Native.Dwm.TrySetImmersiveDarkMode(hwnd, Theme.IsDark);
            Native.Dwm.TryBlendTitleBar(hwnd, Theme.Contrast is null && TryFindResource("SolidBackgroundFillColorBaseBrush") is System.Windows.Media.SolidColorBrush background
                ? background.Color
                : null);
        };
    }

    private static string T(string text) => LocalizationService.Translate(text);

    private static TextBlock Caption(string text) => new() { Text = T(text), FontSize = 13, Margin = new Thickness(0, 0, 0, 6) };

    private static Wpf.Ui.Controls.TextBox Field(string name)
    {
        var box = new Wpf.Ui.Controls.TextBox { ClearButtonEnabled = false, MaxLength = 5 };
        AutomationProperties.SetName(box, T(name));
        return box;
    }

    private void SetSize(double width)
    {
        _updating = true;
        _width.Text = Math.Max(1, (int)Math.Round(width)).ToString();
        _height.Text = Math.Max(1, (int)Math.Round(width * _original.Height / _original.Width)).ToString();
        _updating = false;
        _accept.IsEnabled = Read() is not null;
    }

    private void Follow(Wpf.Ui.Controls.TextBox changed, Wpf.Ui.Controls.TextBox other, double ratio)
    {
        if (_updating)
            return;

        _updating = true;
        if (int.TryParse(changed.Text, out int value) && value > 0)
            other.Text = Math.Max(1, (int)Math.Round(value * ratio)).ToString();
        _updating = false;
        _accept.IsEnabled = Read() is not null;
    }

    private Size? Read() =>
        int.TryParse(_width.Text, out int width) && int.TryParse(_height.Text, out int height) && width is > 0 and <= MaxEdge && height is > 0 and <= MaxEdge
            ? new Size(width, height)
            : null;
}
