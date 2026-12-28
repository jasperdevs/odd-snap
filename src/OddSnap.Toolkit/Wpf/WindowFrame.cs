using Avalonia.Controls;
using Avalonia.Controls.Chrome;
using Avalonia.Controls.Templates;
using Avalonia.Input;
using Avalonia.Media;
using AvaloniaWindow = Avalonia.Controls.Window;
using Thickness = Avalonia.Thickness;

namespace OddSnap.Toolkit;

/// <summary>
/// The title bar, corners and shadow of a window on Linux. Apps draw them there by themselves, and what desktops give to
/// windows without them looks different on each, often old. This is how those of GNOME look.
/// </summary>
internal sealed class WindowFrame : IWindowDrawnDecorationsTemplate
{
    public const double BarHeight = 46;
    private const double Radius = 14, Edge = 4;

    private readonly AvaloniaWindow _window;
    private readonly bool _hasBar;
    private readonly bool _blends = Desktop.Current.BlendsWindows;
    private readonly Border _back = new(), _outline = new() { IsHitTestVisible = false };
    private readonly Panel _bar = new() { Background = Brushes.Transparent, Height = BarHeight, VerticalAlignment = Avalonia.Layout.VerticalAlignment.Top };
    private readonly TextBlock _title = new() { FontWeight = FontWeight.Bold, FontSize = 14.5, TextTrimming = TextTrimming.CharacterEllipsis, IsHitTestVisible = false, HorizontalAlignment = Avalonia.Layout.HorizontalAlignment.Center, VerticalAlignment = Avalonia.Layout.VerticalAlignment.Top };
    private readonly StackPanel _left = Buttons(Avalonia.Layout.HorizontalAlignment.Left), _right = Buttons(Avalonia.Layout.HorizontalAlignment.Right);
    private readonly Panel _over = new();
    private readonly WindowFrameButton _minimize = new(WindowFrameButton.Sign.Minimize), _maximize = new(WindowFrameButton.Sign.Maximize), _close = new(WindowFrameButton.Sign.Close);

    /// <param name="hasBar">Without it the content goes on up to the top, and only the buttons are over it.</param>
    public WindowFrame(AvaloniaWindow window, bool hasBar)
    {
        _window = window;
        _hasBar = hasBar;
        // Without one, the buttons and the bar would take the X server's own cursor, in its own size instead of the system's.
        window.Cursor = SystemCursors.Get(StandardCursorType.Arrow);
        _bar.PointerPressed += (_, e) => Hold(e);
        Arrange(Desktop.Current.WindowButtons);
        var theme = new Avalonia.Styling.ControlTheme(typeof(WindowDrawnDecorations));
        theme.Setters.Add(new Avalonia.Styling.Setter(WindowDrawnDecorations.TemplateProperty, this));
        theme.Setters.Add(new Avalonia.Styling.Setter(WindowDrawnDecorations.DefaultTitleBarHeightProperty, hasBar ? BarHeight : 0));
        theme.Setters.Add(new Avalonia.Styling.Setter(WindowDrawnDecorations.DefaultFrameThicknessProperty, new Thickness(_blends ? 0 : Edge)));
        theme.Setters.Add(new Avalonia.Styling.Setter(WindowDrawnDecorations.DefaultShadowThicknessProperty, new Thickness(Shade)));
        window.ExtendClientAreaTitleBarHeightHint = hasBar ? BarHeight : 0;
        window.WindowDecorationsTheme = theme;
    }

    private double Shade => _blends ? 24 : 0;

    private bool IsLoose => _window.WindowState == Avalonia.Controls.WindowState.Normal;

    /// <summary>What is around the visible window now, for the shadow and for taking hold of its edge.</summary>
    public double Around => IsLoose ? Shade : 0;

    /// <summary>What it needs above the content.</summary>
    public double Above => _hasBar ? BarHeight : 0;

    // Avalonia's own title bar moves the window, but knows no double click.
    private void Hold(Avalonia.Input.PointerPressedEventArgs e)
    {
        if (!e.GetCurrentPoint(null).Properties.IsLeftButtonPressed)
            return;
        if (e.ClickCount != 2)
            _window.BeginMoveDrag(e);
        else if (_window.CanMaximize)
            _window.WindowState = IsLoose ? Avalonia.Controls.WindowState.Maximized : Avalonia.Controls.WindowState.Normal;
    }

    private static StackPanel Buttons(Avalonia.Layout.HorizontalAlignment side) => new() { Orientation = Avalonia.Layout.Orientation.Horizontal, HorizontalAlignment = side, VerticalAlignment = Avalonia.Layout.VerticalAlignment.Top, Height = BarHeight };

    /// <summary>As the desktop says it: names of buttons for the left side, a colon, and those for the right.</summary>
    private void Arrange(string order)
    {
        var sides = order.Split(':');
        Fill(_left, sides[0]);
        Fill(_right, sides.Length > 1 ? sides[1] : "");
        // Without this one nobody could close it with the mouse.
        if (_close.Parent is null)
            _right.Children.Add(_close);

        void Fill(StackPanel side, string names)
        {
            foreach (string name in names.Split(','))
                if (name.Trim() switch { "minimize" => _minimize, "maximize" => _maximize, "close" => _close, _ => null } is { Parent: null } button)
                    side.Children.Add(button);
            side.Margin = new Thickness(6, 0);
        }
    }

    public TemplateResult<WindowDrawnDecorationsContent> Build()
    {
        var names = new NameScope();
        void Name(Control part, string name)
        {
            part.Name = name;
            names.Register(name, part);
        }

        Name(_minimize, "PART_MinimizeButton");
        Name(_maximize, "PART_MaximizeButton");
        Name(_close, "PART_CloseButton");
        var under = new Panel { Children = { _back } };
        if (_hasBar)
        {
            under.Children.Add(_bar);
            _over.Children.Add(_title);
        }

        _over.Children.Add(_left);
        _over.Children.Add(_right);
        _over.Children.Add(_outline);
        Update();
        return new TemplateResult<WindowDrawnDecorationsContent>(new WindowDrawnDecorationsContent { Underlay = under, Overlay = _over }, names);
    }

    object? Avalonia.Styling.ITemplate.Build() => Build();

    /// <summary>After anything about the window has changed.</summary>
    /// <param name="rightToLeft">For the language of what is in it: the buttons are on the other side then, as in all of GNOME.</param>
    public void Update(bool? rightToLeft = null)
    {
        if (rightToLeft is { } turned)
            _over.FlowDirection = turned ? FlowDirection.RightToLeft : FlowDirection.LeftToRight;
        bool loose = IsLoose;
        double radius = loose && _blends ? Radius : 0;
        var around = new Thickness(Around);
        var color = _window.Background is ISolidColorBrush { Color: var own } ? own : Colors.White;
        bool dark = color.R * 0.299 + color.G * 0.587 + color.B * 0.114 < 128;
        var ink = dark ? Colors.White : Color.FromRgb(0x33, 0x33, 0x38);
        double strength = _window.IsActive ? 1 : 0.5;

        _back.Margin = _bar.Margin = _over.Margin = around;
        _back.Background = new SolidColorBrush(color);
        _back.CornerRadius = _outline.CornerRadius = new Avalonia.CornerRadius(radius);
        _back.BoxShadow = loose && _blends ? BoxShadows.Parse(_window.IsActive ? "0 2 8 1 #26000000, 0 4 18 4 #1C000000" : "0 1 5 0 #22000000, 0 3 14 2 #14000000") : default;
        _outline.BorderThickness = new Thickness(loose ? 1 : 0);
        _outline.BorderBrush = new SolidColorBrush(dark ? Color.FromArgb(0x1E, 255, 255, 255) : Color.FromArgb(0x1E, 0, 0, 0));

        _title.Text = _window.Title;
        _title.Foreground = new SolidColorBrush(ink);
        _title.Opacity = strength;
        _title.Margin = new Thickness(120, (BarHeight - 20) / 2, 120, 0);
        if (System.Windows.Application.Current?.TryFindResource("UiFontFamily") is System.Windows.Media.FontFamily { Source: { Length: > 0 } font })
            _title.FontFamily = new FontFamily(font);

        _minimize.IsVisible = _window.CanMinimize;
        _maximize.IsVisible = _window.CanMaximize;
        foreach (var button in (WindowFrameButton[])[_minimize, _maximize, _close])
            button.Show(ink, strength, isMaximized: _window.WindowState == Avalonia.Controls.WindowState.Maximized);

        // What is in the window goes up to its corners.
        var size = _window.ClientSize;
        _window.Clip = radius == 0 || size.Width <= 0 ? null : new RectangleGeometry(new Avalonia.Rect(0, _hasBar ? -radius : 0, size.Width, size.Height + (_hasBar ? radius : 0)), radius, radius);
    }
}

/// <summary>One of the round buttons in the title bar.</summary>
internal sealed class WindowFrameButton : Button
{
    public enum Sign { Minimize, Maximize, Close }

    private readonly Sign _sign;
    private Color _ink;
    private bool _isMaximized;

    public WindowFrameButton(Sign sign)
    {
        _sign = sign;
        Focusable = false;
        WindowDecorationProperties.SetElementRole(this, WindowDecorationsElementRole.DecorationsElement);
        Avalonia.Automation.AutomationProperties.SetName(this, sign.ToString());
    }

    public void Show(Color ink, double strength, bool isMaximized)
    {
        (_ink, Opacity, _isMaximized) = (ink, strength, isMaximized);
        InvalidateVisual();
    }

    protected override Avalonia.Size MeasureOverride(Avalonia.Size availableSize) => new(36, WindowFrame.BarHeight);

    protected override void OnPropertyChanged(Avalonia.AvaloniaPropertyChangedEventArgs change)
    {
        base.OnPropertyChanged(change);
        if (change.Property == IsPointerOverProperty || change.Property == IsPressedProperty)
            InvalidateVisual();
    }

    public override void Render(DrawingContext context)
    {
        context.FillRectangle(Brushes.Transparent, new Avalonia.Rect(Bounds.Size)); // all of it can be clicked
        double x = Math.Round(Bounds.Width / 2), y = Math.Round(Bounds.Height / 2);
        byte fill = IsPressed ? (byte)77 : IsPointerOver ? (byte)38 : (byte)26;
        context.DrawEllipse(new SolidColorBrush(Color.FromArgb(fill, _ink.R, _ink.G, _ink.B)), null, new Avalonia.Point(x, y), 12, 12);
        // Thin and on whole pixels, so that the lines are sharp.
        var pen = new Pen(new SolidColorBrush(_ink), 1.2, lineCap: PenLineCap.Round);
        switch (_sign)
        {
            case Sign.Close:
                context.DrawLine(pen, new(x - 4, y - 4), new(x + 4, y + 4));
                context.DrawLine(pen, new(x + 4, y - 4), new(x - 4, y + 4));
                break;
            case Sign.Minimize:
                context.DrawLine(pen, new(x - 4.5, y + 0.5), new(x + 4.5, y + 0.5));
                break;
            case Sign.Maximize when _isMaximized: // two windows, one behind the other
                context.DrawRectangle(null, pen, new Avalonia.Rect(x - 4.5, y - 1.5, 6, 6), 1, 1);
                context.DrawLine(pen, new(x - 1.5, y - 4.5), new(x + 4.5, y - 4.5));
                context.DrawLine(pen, new(x + 4.5, y - 4.5), new(x + 4.5, y + 1.5));
                break;
            case Sign.Maximize:
                context.DrawRectangle(null, pen, new Avalonia.Rect(x - 4.5, y - 4.5, 9, 9), 1.5, 1.5);
                break;
        }
    }
}
