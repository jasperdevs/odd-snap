using System.Drawing;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Threading;
using OddSnap.Helpers;
using OddSnap.Models;
using OddSnap.Services;
using Wpf.Ui.Controls;
using Button = Wpf.Ui.Controls.Button;
using Color = System.Windows.Media.Color;
using HorizontalAlignment = System.Windows.HorizontalAlignment;
using Image = System.Windows.Controls.Image;
using Orientation = System.Windows.Controls.Orientation;
using Point = System.Windows.Point;
using RadioButton = System.Windows.Controls.RadioButton;
using TextBlock = System.Windows.Controls.TextBlock;

namespace OddSnap.UI;

/// <summary>Choose a background, frame and shape for a screenshot, with a live preview.</summary>
internal sealed class BackdropWindow : Window
{
    private const int PreviewEdge = 900;

    private readonly Bitmap _sample;
    private readonly Image _preview = new() { Stretch = Stretch.Uniform, StretchDirection = StretchDirection.DownOnly, Margin = new Thickness(24) };
    private readonly WrapPanel _swatches = new() { Margin = new Thickness(0, 0, -8, 0) };
    private readonly WrapPanel _frames = new() { Margin = new Thickness(0, 0, -8, 0) };
    private readonly Wpf.Ui.Controls.TextBox _ownColors = new() { ClearButtonEnabled = false, MaxLength = 60 };
    private readonly DispatcherTimer _redraw = new() { Interval = TimeSpan.FromMilliseconds(25) };

    /// <summary>The chosen look. Only meant to be used when <see cref="Accepted"/> is set.</summary>
    public BackdropStyle Look { get; private set; }

    public bool Accepted { get; private set; }

    /// <summary>The background the picture already has should go.</summary>
    public bool Removed { get; private set; }

    /// <summary>Every new screenshot should get this look too.</summary>
    public bool ForEveryScreenshot { get; private set; }

    public bool WasForEveryScreenshot { get; }

    /// <param name="screenshot">Only used while this constructor runs.</param>
    /// <param name="action">The text of the button that accepts the look.</param>
    /// <param name="forEveryScreenshot">Null when there is nothing to choose, because it always is.</param>
    public BackdropWindow(Bitmap screenshot, BackdropStyle look, string action, bool canRemove = false, bool? forEveryScreenshot = null)
    {
        ForEveryScreenshot = WasForEveryScreenshot = forEveryScreenshot == true;
        Look = look;
        _sample = CaptureOutputService.PrepareBitmap(screenshot, PreviewEdge);
        Title = T("Background");
        Width = 980;
        Height = 740;
        MinWidth = 760;
        MinHeight = 560;
        WindowStartupLocation = WindowStartupLocation.CenterScreen;
        FontFamily = UiChrome.UiFontFamily;
        SetResourceReference(BackgroundProperty, "SolidBackgroundFillColorBaseBrush");
        SetResourceReference(ForegroundProperty, "TextFillColorPrimaryBrush");

        var options = new StackPanel { Margin = new Thickness(20, 16, 20, 16) };
        options.Children.Add(Label("Background", first: true));
        options.Children.Add(_swatches);
        _ownColors.Text = look.OwnColorList ?? "#FF8A5C, #7A5CFF";
        _ownColors.Margin = new Thickness(0, 4, 0, 0);
        _ownColors.ToolTip = T("One to five colors, separated by commas");
        AutomationProperties.SetName(_ownColors, T("Your own colors"));
        _ownColors.TextChanged += (_, _) => Change(Look with { OwnColorList = _ownColors.Text });
        options.Children.Add(_ownColors);
        ShowOwnColors();
        options.Children.Add(Label("Frame"));
        options.Children.Add(_frames);
        options.Children.Add(Label("Shape"));
        options.Children.Add(Choice("Shape", look.Shape, value => Change(Look with { Shape = value }),
            ("Same as the screenshot", BackdropShape.Auto), ("Square", BackdropShape.Square), ("Wide, 16:9", BackdropShape.Widescreen16x9),
            ("Wide, 4:3", BackdropShape.Landscape4x3), ("Tall, 4:5", BackdropShape.Portrait4x5), ("Tall, 9:16", BackdropShape.Portrait9x16)));
        options.Children.Add(Label("Placement"));
        options.Children.Add(Choice("Placement", look.Placement, value => Change(Look with { Placement = value }),
            ("Center", BackdropPlacement.Center), ("Top", BackdropPlacement.Top), ("Bottom", BackdropPlacement.Bottom),
            ("Left", BackdropPlacement.Left), ("Right", BackdropPlacement.Right)));
        var even = new System.Windows.Controls.CheckBox { Content = T("Even margins"), IsChecked = look.EvenMargins, Margin = new Thickness(0, 12, 0, 0) };
        even.Click += (_, _) => Change(Look with { EvenMargins = even.IsChecked == true });
        options.Children.Add(even);
        options.Children.Add(Amount("Space around it", 20, look.Padding, value => Change(Look with { Padding = value })));
        options.Children.Add(Amount("Round corners", 40, look.Corners, value => Change(Look with { Corners = value })));
        options.Children.Add(Amount("Shadow", 100, look.Shadow, value => Change(Look with { Shadow = value })));

        var side = new Border { Width = 304, Child = new ScrollViewer { VerticalScrollBarVisibility = ScrollBarVisibility.Auto, Content = options } };
        var accept = new Button { Content = T(action), Appearance = ControlAppearance.Primary, MinWidth = 112, IsDefault = true, Margin = new Thickness(8, 0, 0, 0) };
        accept.Click += (_, _) => { Accepted = true; Close(); };
        var cancel = new Button { Content = T("Cancel"), MinWidth = 112, IsCancel = true };
        cancel.Click += (_, _) => Close();
        var remove = new Button { Content = T("Remove background"), HorizontalAlignment = HorizontalAlignment.Left, Visibility = canRemove ? Visibility.Visible : Visibility.Collapsed };
        remove.Click += (_, _) => { Removed = true; Close(); };
        remove.Margin = new Thickness(0, 0, 16, 0);
        var every = new System.Windows.Controls.CheckBox
        {
            Content = T("Use for every screenshot"),
            IsChecked = ForEveryScreenshot,
            Visibility = forEveryScreenshot is null ? Visibility.Collapsed : Visibility.Visible,
            VerticalAlignment = VerticalAlignment.Center,
        };
        every.Click += (_, _) => ForEveryScreenshot = every.IsChecked == true;
        var answers = new StackPanel { Orientation = Orientation.Horizontal, Children = { cancel, accept } };
        DockPanel.SetDock(answers, Dock.Right);
        var footer = new Border
        {
            Padding = new Thickness(24, 16, 24, 16),
            Child = new DockPanel { Children = { answers, new WrapPanel { Children = { remove, every } } } },
        };

        // A checkerboard, so "no background" looks like one.
        var stage = new Border { Background = Checkerboard(), Child = _preview, ClipToBounds = true };
        DockPanel.SetDock(footer, Dock.Bottom);
        DockPanel.SetDock(side, Dock.Right);
        var layout = new DockPanel { Children = { footer, side, stage } };
        Content = layout;

        AddSwatches();
        AddFrames();
        _redraw.Tick += (_, _) => { _redraw.Stop(); Draw(); };
        Draw();
        Closed += (_, _) => { _redraw.Stop(); _sample.Dispose(); };
        OddSnapUiCaptureVisibility.Track(this);
        WindowReveal.ShowWhenDrawn(this);
        UiScale.ApplyToWindow(this, layout, scaleWindowBounds: true);
        OddSnapWindowChrome.BlendTitleBar(this);
    }

    private static string T(string text) => LocalizationService.Translate(text);

    private void Change(BackdropStyle look)
    {
        Look = look;
        _redraw.Stop();
        _redraw.Start();
    }

    private void Draw()
    {
        using var rendered = BackdropRenderer.Render(_sample, Look);
        _preview.Source = BitmapPerf.ToBitmapSource(rendered);
    }

    private static TextBlock Label(string text, bool first = false) =>
        new() { Text = T(text), FontSize = 14, FontWeight = FontWeights.SemiBold, Margin = new Thickness(0, first ? 0 : 16, 0, 8) };

    private static System.Windows.Controls.ComboBox Choice<TValue>(string name, TValue current, Action<TValue> changed, params (string Label, TValue Value)[] items)
        where TValue : struct
    {
        var box = new System.Windows.Controls.ComboBox { HorizontalAlignment = HorizontalAlignment.Stretch };
        AutomationProperties.SetName(box, T(name));
        foreach (var (label, value) in items)
            box.Items.Add(new ComboBoxItem { Content = T(label), Tag = value });
        box.SelectedIndex = Math.Max(0, Array.FindIndex(items, item => item.Value.Equals(current)));
        box.SelectionChanged += (_, _) =>
        {
            if (box.SelectedItem is ComboBoxItem { Tag: TValue value })
                changed(value);
        };
        return box;
    }

    private static StackPanel Amount(string name, double max, double current, Action<double> changed)
    {
        var slider = new Slider { Maximum = max, Value = current, SmallChange = max / 20, LargeChange = max / 5, IsMoveToPointEnabled = true };
        AutomationProperties.SetName(slider, T(name));
        slider.ValueChanged += (_, e) => changed(e.NewValue);
        return new StackPanel { Children = { Label(name), slider } };
    }

    private void AddSwatches()
    {
        AddSwatch(BackdropStyle.Match, "Match the screenshot", Picture(BackdropStyle.Match), "\uE790");
        AddSwatch(BackdropStyle.Blur, "Blurred screenshot", Picture(BackdropStyle.Blur));
        AddSwatch(BackdropStyle.Blue, "OddSnap blue", Picture(BackdropStyle.Blue));
        AddSwatch(BackdropStyle.Sunset, "OddSnap sunset", Picture(BackdropStyle.Sunset));
        AddSwatch(BackdropStyle.Night, "OddSnap night", Picture(BackdropStyle.Night));
        for (int i = 0; i < BackdropWaves.All.Count; i++)
            AddSwatch(BackdropWaves.All[i].Name, "Waves", Picture(BackdropWaves.All[i].Name));
        foreach (var (name, _) in BackdropRenderer.Presets)
            AddSwatch(name, char.ToUpperInvariant(name[0]) + name[1..], Picture(name));

        if (System.IO.File.Exists(Native.DesktopWallpaper.GetPath()))
            AddSwatch(BackdropStyle.Wallpaper, "Desktop wallpaper", Picture(BackdropStyle.Wallpaper));
        AddSwatch(BackdropStyle.Transparent, "No background", Checkerboard());
        var empty = new SolidColorBrush(Color.FromArgb(40, 128, 128, 128));
        AddSwatch(BackdropStyle.OwnColors, "Your own colors", empty, "\uE70F");
        AddSwatch(BackdropStyle.OwnImage, "Choose a picture...", empty, "\uE710");
    }

    private void AddSwatch(string background, string label, System.Windows.Media.Brush fill, string? glyph = null)
    {
        var swatch = new RadioButton
        {
            GroupName = "Background",
            IsChecked = Look.Background == background,
            ToolTip = T(label),
            Tag = background,
            Margin = new Thickness(0, 0, 3, 3),
            Cursor = System.Windows.Input.Cursors.Hand,
            Template = SwatchTemplate.Value,
            Background = fill,
            Content = glyph,
            MinWidth = 0,
            MinHeight = 0,
            Padding = default,
        };
        AutomationProperties.SetName(swatch, T(label));
        swatch.Click += (_, _) =>
        {
            if (background == BackdropStyle.OwnImage && !ChoosePicture())
            {
                foreach (RadioButton other in _swatches.Children)
                    other.IsChecked = other.Tag as string == Look.Background;
                return;
            }

            Change(Look with { Background = background });
            ShowOwnColors();
        };
        _swatches.Children.Add(swatch);
    }

    /// <summary>Every frame as it looks, instead of only its name.</summary>
    private void AddFrames()
    {
        using var small = SampleScreenshot();
        foreach (var (label, frame) in ((string, BackdropFrame)[])[("None", BackdropFrame.None), ("Glass edge", BackdropFrame.Glass), ("White edge", BackdropFrame.Edge), ("Stack", BackdropFrame.Stack),
            ("Windows window", BackdropFrame.Window), ("Window with dots", BackdropFrame.Dots), ("Browser", BackdropFrame.Browser), ("Instant photo", BackdropFrame.Photo)])
        {
            using var tile = BackdropRenderer.Render(small, new BackdropStyle { Background = BackdropStyle.Blue, Frame = frame, Padding = 16, Corners = 30, Shadow = 30 });
            var choice = new RadioButton
            {
                GroupName = "Frame",
                IsChecked = Look.Frame == frame,
                ToolTip = T(label),
                Margin = new Thickness(0, 0, 4, 4),
                Cursor = System.Windows.Input.Cursors.Hand,
                Template = FrameTemplate.Value,
                Background = new ImageBrush(BitmapPerf.ToBitmapSource(tile)) { Stretch = Stretch.UniformToFill },
                MinWidth = 0,
                MinHeight = 0,
                Padding = default,
            };
            AutomationProperties.SetName(choice, T(label));
            choice.Click += (_, _) => Change(Look with { Frame = frame });
            _frames.Children.Add(choice);
        }
    }

    /// <summary>A plain picture, small enough that a frame on it is still seen on a tile.</summary>
    private static Bitmap SampleScreenshot()
    {
        var picture = new Bitmap(190, 118);
        using var g = Graphics.FromImage(picture);
        g.Clear(System.Drawing.Color.FromArgb(203, 214, 232));
        return picture;
    }

    private void ShowOwnColors()
    {
        bool chosen = Look.Background == BackdropStyle.OwnColors;
        _ownColors.Visibility = chosen ? Visibility.Visible : Visibility.Collapsed;
        if (chosen)
            Look = Look with { OwnColorList = _ownColors.Text };
    }

    private bool ChoosePicture()
    {
        var dialog = new Microsoft.Win32.OpenFileDialog { Filter = $"{T("Pictures")}|*.png;*.jpg;*.jpeg;*.bmp;*.webp", Title = T("Choose a picture...") };
        if (dialog.ShowDialog(this) != true)
            return false;
        Look = Look with { ImagePath = dialog.FileName };
        return true;
    }

    /// <summary>A round-cornered square with a ring around the chosen one.</summary>
    private static readonly Lazy<ControlTemplate> SwatchTemplate = new(() => TileTemplate(40, 40)), FrameTemplate = new(() => TileTemplate(60, 46));

    private static ControlTemplate TileTemplate(int width, int height) => (ControlTemplate)System.Windows.Markup.XamlReader.Parse($$"""
        <ControlTemplate xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" TargetType="RadioButton">
            <Grid Width="{{width}}" Height="{{height}}">
                <Border x:Name="Ring" CornerRadius="8" BorderThickness="2" BorderBrush="Transparent"/>
                <Border Margin="4" CornerRadius="4" Background="{TemplateBinding Background}"/>
                <TextBlock Text="{TemplateBinding Content}" FontFamily="Segoe Fluent Icons, Segoe MDL2 Assets" FontSize="16" HorizontalAlignment="Center" VerticalAlignment="Center" Foreground="{DynamicResource TextFillColorPrimaryBrush}"/>
            </Grid>
            <ControlTemplate.Triggers>
                <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="Ring" Property="BorderBrush" Value="{DynamicResource ControlStrongStrokeColorDefaultBrush}"/></Trigger>
                <Trigger Property="IsChecked" Value="True"><Setter TargetName="Ring" Property="BorderBrush" Value="{DynamicResource AccentFillColorDefaultBrush}"/></Trigger>
                <Trigger Property="IsKeyboardFocused" Value="True"><Setter TargetName="Ring" Property="BorderBrush" Value="{DynamicResource FocusStrokeColorOuterBrush}"/></Trigger>
            </ControlTemplate.Triggers>
        </ControlTemplate>
        """);

    private ImageBrush Picture(string background)
    {
        using var tile = BackdropRenderer.RenderBackground(_sample, new BackdropStyle { Background = background }, new System.Drawing.Size(96, 96));
        return new ImageBrush(BitmapPerf.ToBitmapSource(tile));
    }

    private static DrawingBrush Checkerboard()
    {
        var back = new GeometryDrawing(new SolidColorBrush(Theme.IsDark ? Color.FromRgb(24, 24, 24) : Color.FromRgb(240, 240, 240)), null, new RectangleGeometry(new Rect(0, 0, 16, 16)));
        var squares = new GeometryGroup { Children = { new RectangleGeometry(new Rect(0, 0, 8, 8)), new RectangleGeometry(new Rect(8, 8, 8, 8)) } };
        var front = new GeometryDrawing(new SolidColorBrush(Theme.IsDark ? Color.FromRgb(38, 38, 38) : Color.FromRgb(222, 222, 222)), null, squares);
        return new DrawingBrush(new DrawingGroup { Children = { back, front } }) { TileMode = TileMode.Tile, Viewport = new Rect(0, 0, 16, 16), ViewportUnits = BrushMappingMode.Absolute };
    }
}
