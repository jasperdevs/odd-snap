using System.Windows;
using System.Windows.Controls;
using OddSnap.Helpers;
using OddSnap.Presentation;
using OddSnap.UI;
using Wpf.Ui.Controls;
using ToggleSwitch = Wpf.Ui.Controls.ToggleSwitch;
using Orientation = System.Windows.Controls.Orientation;
using TextBlock = System.Windows.Controls.TextBlock;

namespace OddSnap.Tests;

/// <summary>Everything from <see cref="Sizes"/> on one page, with the controls of the app. The same code draws it for every system.</summary>
internal sealed class SizeBoard : Window
{
    public SizeBoard(string system)
    {
        // Apple's own are lower, in the same room.
        double high = system == "Mac" ? 24 : Sizes.ControlHeight;
        Title = "OddSnap sizes";
        Width = 1000;
        SizeToContent = SizeToContent.Height;
        ResizeMode = ResizeMode.NoResize;
        FontFamily = UiChrome.UiFontFamily;
        SetResourceReference(BackgroundProperty, "SolidBackgroundFillColorBaseBrush");
        SetResourceReference(ForegroundProperty, "TextFillColorPrimaryBrush");

        var left = new StackPanel
        {
            Children =
            {
                WindowParts.Heading("Text", first: true),
                Card(Text("Title", Sizes.Title, strong: true), Text("Subtitle", Sizes.Subtitle, strong: true), Text("Text, semibold", Sizes.Text, strong: true), Text("Text", Sizes.Text), Text("Small text", Sizes.SmallText)),
                WindowParts.Heading("Icons"),
                Card(WindowParts.Row(24, Glyph(Sizes.TitleBarIcon), Glyph(Sizes.SmallIcon), Glyph(Sizes.TextIcon), Glyph(Sizes.Icon), Picture())),
                WindowParts.Heading("Space"),
                Card([.. ((double[])[4, 8, 12, 16, 20, 24]).Select(Space)]),
                WindowParts.Heading("Corners"),
                Card(WindowParts.Row(24, Corner("Controls", Look.ControlRadius), Corner("Surfaces", Look.SurfaceRadius))),
            },
        };

        var list = new System.Windows.Controls.ComboBox { Width = 160, Height = Sizes.ControlHeight, FontSize = Sizes.Text };
        list.Items.Add(new ComboBoxItem { Content = "Drop-down list" });
        list.SelectedIndex = 0;
        var off = WindowParts.Answer("Not now", () => { });
        off.IsEnabled = false;
        var right = new StackPanel
        {
            Margin = new Thickness(24, 0, 0, 0),
            Children =
            {
                WindowParts.Heading($"Buttons, {high} high", first: true),
                Card(WindowParts.Row(8, WindowParts.Answer("Save", () => { }, does: true), WindowParts.Answer("Cancel", () => { }), off),
                    WindowParts.Row(8, WindowParts.Tool(SymbolRegular.Delete20, "Delete", null, () => { }, showText: true), WindowParts.Tool(SymbolRegular.ArrowUndo20, "Undo", null, () => { }), WindowParts.Preset("50%", () => { }))),
                WindowParts.Heading($"Fields, {high} high"),
                Card(WindowParts.Row(8, new Wpf.Ui.Controls.TextBox { Text = "Text box", Width = 160, Height = Sizes.ControlHeight, FontSize = Sizes.Text, ClearButtonEnabled = false }, list)),
                WindowParts.Heading("Choices"),
                Card(WindowParts.Row(24, new ToggleSwitch { IsChecked = true }, new ToggleSwitch(), new System.Windows.Controls.CheckBox { Content = "Check box", IsChecked = true, FontSize = Sizes.Text }),
                    new Slider { Maximum = 100, Value = 40 }, new System.Windows.Controls.ProgressBar { Maximum = 100, Value = 60, Height = 3 }),
                WindowParts.Heading("Colors"),
                Card(WindowParts.Row(8, Color("SolidBackgroundFillColorBaseBrush"), Color("CardBackgroundFillColorDefaultBrush"), Color("ControlFillColorDefaultBrush"), Color("AccentFillColorDefaultBrush"), Color("TextFillColorPrimaryBrush"), Color("TextFillColorSecondaryBrush"))),
            },
        };

        var columns = new Grid { Margin = new Thickness(0, 24, 0, 0) };
        columns.ColumnDefinitions.Add(new ColumnDefinition());
        columns.ColumnDefinitions.Add(new ColumnDefinition());
        Grid.SetColumn(right, 1);
        columns.Children.Add(left);
        columns.Children.Add(right);
        Content = new Border
        {
            Padding = new Thickness(Sizes.WindowEdge),
            Child = new StackPanel { Children = { Text("OddSnap on " + system, Sizes.Title, strong: true), columns } },
        };
    }

    private static TextBlock Text(string text, double size, bool strong = false) => new()
    {
        Text = text + (text.Contains("OddSnap") ? "" : $"  {size}"),
        FontSize = size,
        FontWeight = strong ? FontWeights.SemiBold : FontWeights.Normal,
    };

    private static Border Card(params UIElement[] rows)
    {
        var inside = new StackPanel();
        foreach (var row in rows)
        {
            if (inside.Children.Count > 0 && row is FrameworkElement element)
                element.Margin = new Thickness(0, 12, 0, 0);
            inside.Children.Add(row);
        }

        var card = new Border { Padding = new Thickness(Sizes.PanelEdge), CornerRadius = new CornerRadius(Look.ControlRadius), BorderThickness = new Thickness(1), Child = inside };
        card.SetResourceReference(Border.BackgroundProperty, "CardBackgroundFillColorDefaultBrush");
        card.SetResourceReference(Border.BorderBrushProperty, "CardStrokeColorDefaultBrush");
        return card;
    }

    private static StackPanel Named(UIElement what, string name)
    {
        var text = new TextBlock { Text = name, FontSize = Sizes.SmallText, Margin = new Thickness(0, 4, 0, 0) };
        text.SetResourceReference(TextBlock.ForegroundProperty, "TextFillColorSecondaryBrush");
        return new StackPanel { Children = { what, text } };
    }

    private static StackPanel Glyph(double size) => Named(new TextBlock { Text = "\uE713", FontFamily = new System.Windows.Media.FontFamily("Segoe Fluent Icons, Segoe MDL2 Assets"), FontSize = size, Height = 24 }, size.ToString());

    private static StackPanel Picture() => Named(new Border { Height = 24, Child = new SymbolIcon(SymbolRegular.ZoomFit20, Sizes.PictureIcon) }, Sizes.PictureIcon.ToString());

    private static StackPanel Space(double size)
    {
        var bar = new Border { Width = size * 8, Height = 8, CornerRadius = new CornerRadius(2) };
        bar.SetResourceReference(Border.BackgroundProperty, "AccentFillColorDefaultBrush");
        return WindowParts.Row(12, new TextBlock { Text = size.ToString(), FontSize = Sizes.SmallText, Width = 24 }, bar);
    }

    private static StackPanel Corner(string name, double radius)
    {
        var box = new Border { Width = 96, Height = 48, CornerRadius = new CornerRadius(radius), BorderThickness = new Thickness(1) };
        box.SetResourceReference(Border.BackgroundProperty, "ControlFillColorDefaultBrush");
        box.SetResourceReference(Border.BorderBrushProperty, "ControlStrongStrokeColorDefaultBrush");
        return Named(box, $"{name}  {radius}");
    }

    private static Border Color(string brush)
    {
        var box = new Border { Width = 48, Height = 32, CornerRadius = new CornerRadius(Look.ControlRadius), BorderThickness = new Thickness(1) };
        box.SetResourceReference(Border.BackgroundProperty, brush);
        box.SetResourceReference(Border.BorderBrushProperty, "ControlStrongStrokeColorDefaultBrush");
        return box;
    }
}
