using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using OddSnap.Helpers;
using OddSnap.Services;
using Brushes = System.Windows.Media.Brushes;
using Image = System.Windows.Controls.Image;
using MenuItem = System.Windows.Controls.MenuItem;

namespace OddSnap.UI;

/// <summary>A capture that floats above everything else. Drag to move it, drag an edge or scroll to resize it.</summary>
internal sealed class PinnedCaptureWindow : Window
{
    private const double MinOpacity = 0.2;
    private const double ZoomStep = 1.1;
    private const double SmallestEdge = 48;
    private const double GrabWidth = 10;

    private readonly string? _path;
    private readonly System.Drawing.Bitmap _bitmap;
    private readonly Image _image = new() { Stretch = Stretch.Fill };
    private readonly Border _closeButton;
    private System.Windows.Size _actualSize;
    private double _zoom = 1;

    /// <param name="bitmap">Owned by the window from here on.</param>
    /// <param name="path">The saved capture, when there is one.</param>
    public PinnedCaptureWindow(System.Drawing.Bitmap bitmap, string? path)
    {
        LocalizationService.SetIsLeftToRight(this, true);
        _bitmap = bitmap;
        _path = path;
        Title = T("Pinned capture");
        WindowStyle = WindowStyle.None;
        ResizeMode = ResizeMode.NoResize;
        AllowsTransparency = true;
        Background = Brushes.Transparent;
        Topmost = true;
        ShowInTaskbar = false;
        WindowStartupLocation = WindowStartupLocation.Manual;
        Cursor = System.Windows.Input.Cursors.SizeAll;
        AutomationProperties.SetName(this, Title);

        _image.Source = BitmapPerf.ToBitmapSource(bitmap);
        RenderOptions.SetBitmapScalingMode(_image, BitmapScalingMode.HighQuality);
        var glyph = new TextBlock
        {
            Text = "\uE711",
            FontFamily = new System.Windows.Media.FontFamily("Segoe Fluent Icons, Segoe MDL2 Assets"),
            FontSize = 10,
            Foreground = Brushes.White,
            HorizontalAlignment = System.Windows.HorizontalAlignment.Center,
            VerticalAlignment = VerticalAlignment.Center,
        };
        _closeButton = new Border
        {
            Width = 32,
            Height = 32,
            Margin = new Thickness(8),
            CornerRadius = new CornerRadius(Look.ControlRadius),
            Background = new SolidColorBrush(System.Windows.Media.Color.FromArgb(200, 32, 32, 32)),
            HorizontalAlignment = System.Windows.HorizontalAlignment.Right,
            VerticalAlignment = VerticalAlignment.Top,
            Cursor = System.Windows.Input.Cursors.Hand,
            Visibility = Visibility.Collapsed,
            ToolTip = T("Close"),
            Child = glyph,
        };
        _closeButton.MouseLeftButtonDown += (_, e) => e.Handled = true;
        _closeButton.MouseLeftButtonUp += (_, e) => { e.Handled = true; Close(); };
        Content = new Grid { Children = { _image, _closeButton } };
        ContextMenu = BuildMenu();
        // Windows has none for a see-through window.
        if (!OperatingSystem.IsWindows())
            SourceInitialized += (_, _) => Native.Dwm.TryAddShadow(new System.Windows.Interop.WindowInteropHelper(this).Handle);

        var monitor = WindowPlacement.AreaUnderMouse();
        WindowPlacement.PlaceWhileOpening(this, () => Place(monitor));
        DpiChanged += (_, _) =>
        {
            if (_actualSize.Width <= 0)
                return;
            MeasureActualSize();
            // Not inside of the event: the window gets its new size after it. That can be more than fits on the screens.
            Dispatcher.BeginInvoke(System.Windows.Threading.DispatcherPriority.Loaded, () => SetZoom(_zoom));
        };
        MouseEnter += (_, _) => _closeButton.Visibility = ActualWidth >= 80 && ActualHeight >= 50 ? Visibility.Visible : Visibility.Collapsed;
        MouseLeave += (_, _) => _closeButton.Visibility = Visibility.Collapsed;
        MouseLeftButtonDown += OnPress;
        MouseMove += OnMove;
        MouseLeftButtonUp += (_, _) => ReleaseMouseCapture();
        LostMouseCapture += (_, _) => _resizing = false;
        MouseWheel += OnWheel;
        KeyDown += OnKey;
        Closed += (_, _) => _bitmap.Dispose();
    }

    private static string T(string text) => LocalizationService.Translate(text);

    /// <summary>Real size, unless that does not fit the monitor.</summary>
    private void Place(System.Drawing.Rectangle monitor)
    {
        var area = WindowPlacement.MoveTo(this, monitor);
        MeasureActualSize();
        SetZoom(Math.Min(1, Math.Min(area.Width * 0.9 / _actualSize.Width, area.Height * 0.9 / _actualSize.Height)));
        WindowPlacement.Put(this, area.Left + (area.Width - Width) / 2, area.Top + (area.Height - Height) / 2);
    }

    /// <summary>One pixel of the picture for one of the monitor that the window is on now.</summary>
    private void MeasureActualSize()
    {
        var size = WindowPlacement.ToUnitsOf(this, new System.Drawing.Rectangle(System.Drawing.Point.Empty, _bitmap.Size)).Size;
        // On another monitor the window keeps its size in units, so it is zoomed differently from here on.
        if (_actualSize.Width > 0)
            _zoom *= _actualSize.Width / size.Width;
        _actualSize = size;
    }

    private void SetZoom(double zoom)
    {
        double smallest = Math.Min(1, SmallestEdge / Math.Min(_actualSize.Width, _actualSize.Height));
        // Windows does not make windows larger than the screens, and only one side would stop growing.
        var screens = WindowPlacement.ToUnitsOf(this, System.Windows.Forms.SystemInformation.VirtualScreen);
        double largest = Math.Min(5, Math.Min(screens.Width / _actualSize.Width, screens.Height / _actualSize.Height));
        _zoom = Math.Clamp(zoom, smallest, Math.Max(smallest, largest));
        Width = Math.Max(1, _actualSize.Width * _zoom);
        Height = Math.Max(1, _actualSize.Height * _zoom);
    }

    private bool _resizing;
    private int _side, _top;
    private System.Windows.Point _anchor;

    /// <summary>Which edge or corner is under the mouse: -1 left or top, 1 right or bottom, 0 neither.</summary>
    private (int Side, int Top) EdgeAt(System.Windows.Point p)
    {
        // On a tiny one most of it has to stay for moving.
        double width = Math.Min(GrabWidth, ActualWidth / 5), height = Math.Min(GrabWidth, ActualHeight / 5);
        return (p.X < width ? -1 : p.X > ActualWidth - width ? 1 : 0, p.Y < height ? -1 : p.Y > ActualHeight - height ? 1 : 0);
    }

    private void OnPress(object sender, MouseButtonEventArgs e)
    {
        var (side, top) = EdgeAt(e.GetPosition(this));
        if ((side, top) == (0, 0))
        {
            DragMove();
            return;
        }

        // The opposite corner, or the middle of the opposite edge, stays where it is.
        (_side, _top) = (side, top);
        _anchor = new(Left + Width * (1 - side) / 2, Top + Height * (1 - top) / 2);
        _resizing = CaptureMouse();
        e.Handled = true;
    }

    private void OnMove(object sender, System.Windows.Input.MouseEventArgs e)
    {
        var p = e.GetPosition(this);
        if (!_resizing)
        {
            Cursor = EdgeAt(p) switch
            {
                (0, 0) => System.Windows.Input.Cursors.SizeAll,
                (0, _) => System.Windows.Input.Cursors.SizeNS,
                (_, 0) => System.Windows.Input.Cursors.SizeWE,
                var (side, top) => side == top ? System.Windows.Input.Cursors.SizeNWSE : System.Windows.Input.Cursors.SizeNESW,
            };
            return;
        }

        ResizeTo(new(Left + p.X, Top + p.Y));
    }

    /// <summary>Follows the mouse and keeps the proportions.</summary>
    internal void ResizeTo(System.Windows.Point mouse)
    {
        double wide = _side == 0 ? 0 : (mouse.X - _anchor.X) * _side / _actualSize.Width, high = _top == 0 ? 0 : (mouse.Y - _anchor.Y) * _top / _actualSize.Height;
        SetZoom(Math.Max(wide, high));
        Left = _anchor.X - Width * (1 - _side) / 2;
        Top = _anchor.Y - Height * (1 - _top) / 2;
    }

    private void ZoomAround(double factor, System.Windows.Point at)
    {
        double before = Width;
        SetZoom(_zoom * factor);
        // The point under the mouse stays where it is.
        double ratio = Width / before;
        Left -= at.X * (ratio - 1);
        Top -= at.Y * (ratio - 1);
    }

    private void OnWheel(object sender, MouseWheelEventArgs e)
    {
        if (Keyboard.Modifiers.HasFlag(ModifierKeys.Control))
            Opacity = Math.Clamp(Opacity + Math.Sign(e.Delta) * 0.1, MinOpacity, 1);
        else
            ZoomAround(e.Delta > 0 ? ZoomStep : 1 / ZoomStep, e.GetPosition(this));
        e.Handled = true;
    }

    private void OnKey(object sender, System.Windows.Input.KeyEventArgs e)
    {
        double step = Keyboard.Modifiers.HasFlag(ModifierKeys.Shift) ? 10 : 1;
        switch (e.Key)
        {
            case Key.Escape: Close(); break;
            case Key.C when Keyboard.Modifiers == ModifierKeys.Control: Copy(); break;
            case Key.D0 or Key.NumPad0: ZoomAround(1 / _zoom, new(Width / 2, Height / 2)); break;
            case Key.OemPlus or Key.Add: ZoomAround(ZoomStep, new(Width / 2, Height / 2)); break;
            case Key.OemMinus or Key.Subtract: ZoomAround(1 / ZoomStep, new(Width / 2, Height / 2)); break;
            case Key.Left: Left -= step; break;
            case Key.Right: Left += step; break;
            case Key.Up: Top -= step; break;
            case Key.Down: Top += step; break;
            default: return;
        }

        e.Handled = true;
    }

    private void Copy()
    {
        try { ClipboardService.CopyToClipboard(_bitmap, _path); }
        catch (Exception ex) { ToastWindow.ShowError("Copy failed", ex.Message); }
    }

    private ContextMenu BuildMenu()
    {
        var menu = new ContextMenu();
        void Add(string label, Action action)
        {
            var item = new MenuItem { Header = T(label) };
            item.Click += (_, _) => action();
            menu.Items.Add(item);
        }

        Add("Copy", Copy);
        Add("Edit", () =>
        {
            if (_path is not null && System.IO.File.Exists(_path))
                (System.Windows.Application.Current as App)?.OpenImageEditor(_path);
            else
                (System.Windows.Application.Current as App)?.OpenImageEditor(new System.Drawing.Bitmap(_bitmap));
            Close();
        });
        Add("Print", () => PrintService.Print(new System.Drawing.Bitmap(_bitmap)));
        Add("Actual size", () => ZoomAround(1 / _zoom, new(Width / 2, Height / 2)));
        var opacity = new MenuItem { Header = T("Opacity") };
        foreach (int percent in new[] { 100, 75, 50, 25 })
        {
            var item = new MenuItem { Header = $"{percent}%" };
            item.Click += (_, _) => Opacity = percent / 100d;
            opacity.Items.Add(item);
        }

        menu.Items.Add(opacity);
        menu.Items.Add(new Separator());
        Add("Close", Close);
        Add("Close all pinned captures", CloseAll);
        return menu;
    }

    private static void CloseAll()
    {
        foreach (var window in System.Windows.Application.Current.Windows.OfType<PinnedCaptureWindow>().ToArray())
            window.Close();
    }
}
