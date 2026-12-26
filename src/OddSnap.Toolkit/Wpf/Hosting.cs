using System.Windows.Controls.Primitives;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Shell;
using Avalonia;
using Avalonia.Controls.Platform;
using Avalonia.Controls.Templates;
using Avalonia.Input;
using Avalonia.Input.TextInput;
using Avalonia.Media;
using Avalonia.Platform;
using Avalonia.Rendering.SceneGraph;
using Avalonia.Skia;
using Avalonia.Styling;
using OddSnap.Toolkit;
using SkiaSharp;
using AvaloniaKey = Avalonia.Input.Key;
using AvaloniaPopup = Avalonia.Controls.Primitives.Popup;
using AvaloniaPlacement = Avalonia.Controls.PlacementMode;
using AvaloniaWindow = Avalonia.Controls.Window;
using MouseButton = System.Windows.Input.MouseButton;
using AvaloniaDrag = Avalonia.Input.DragDrop;
using ButtonState = System.Windows.Input.MouseButtonState;

namespace System.Windows;

/// <summary>Avalonia opens the windows, and tells what the mouse and the keyboard do. What is in them is ours.</summary>
internal sealed class HostApp : Avalonia.Application
{
    /// <summary>What opens the windows. Every system sets its own, and tests have windows that are only in memory.</summary>
    public static Func<Avalonia.AppBuilder, Avalonia.AppBuilder>? Platform { get; set; }

    /// <summary>Menus and lists inside of their window. Windows that are only in memory can't have others over them.</summary>
    internal static bool PopupsStayInside { get; set; }

    internal static Avalonia.Controls.Control WithPopups(Avalonia.Controls.Control view)
    {
        var layers = new Avalonia.Controls.Primitives.VisualLayerManager { Child = view };
        typeof(Avalonia.Controls.Primitives.VisualLayerManager).GetProperty("EnablePopupOverlayLayer", System.Reflection.BindingFlags.Instance | System.Reflection.BindingFlags.Public | System.Reflection.BindingFlags.NonPublic)!.SetValue(layers, true);
        return layers;
    }

    public static void Start()
    {
        if (Avalonia.Application.Current is not null)
            return;
        var platform = Platform ?? throw new InvalidOperationException("The desktop has to be there before its windows.");
        platform(Avalonia.AppBuilder.Configure<HostApp>().UseSkia().UseHarfBuzz()).SetupWithoutStarting();
    }

    public override void Initialize()
    {
        // Without a theme these have nothing in them.
        Styles.Add(new Avalonia.Styling.Style(selector => selector.OfType<Avalonia.Controls.Primitives.PopupRoot>())
        {
            Setters = { new Avalonia.Styling.Setter(Avalonia.Controls.TopLevel.TransparencyLevelHintProperty, new Avalonia.Controls.WindowTransparencyLevelCollection([Avalonia.Controls.WindowTransparencyLevel.Transparent])), new Avalonia.Styling.Setter(Avalonia.Controls.Primitives.TemplatedControl.TemplateProperty, new FuncControlTemplate<Avalonia.Controls.Primitives.PopupRoot>((root, scope) =>
                new Avalonia.Controls.Presenters.ContentPresenter { Name = "PART_ContentPresenter", [~Avalonia.Controls.Presenters.ContentPresenter.ContentProperty] = root[~Avalonia.Controls.ContentControl.ContentProperty] }.RegisterInNameScope(scope))) }
        });
    }
}

/// <summary>Shows a surface in a window of Avalonia, and passes the input on to it.</summary>
internal sealed class SurfaceView : Avalonia.Controls.Control
{
    private readonly ViewSurface _surface;
    private double _wheel;

    public SurfaceView(ViewSurface surface)
    {
        _surface = surface;
        Focusable = true;
        FocusAdorner = null;
        AddHandler(TextInputMethodClientRequestedEvent, (_, e) => e.Client = _client ??= new Composer(this));
        AvaloniaDrag.SetAllowDrop(this, true);
        AvaloniaDrag.AddDragEnterHandler(this, (_, e) => _surface.Drops.Over(e));
        AvaloniaDrag.AddDragOverHandler(this, (_, e) => _surface.Drops.Over(e));
        AvaloniaDrag.AddDragLeaveHandler(this, (_, _) => _surface.Drops.Leave());
        AvaloniaDrag.AddDropHandler(this, (_, e) => _surface.Drops.Drop(e));
    }

    public PointerPressedEventArgs? LastPress { get; private set; }

    // Drawing. The tree is put into one picture here, and another thread draws it.

    public override void Render(Avalonia.Media.DrawingContext context)
    {
        using var recorder = new SKPictureRecorder();
        var canvas = recorder.BeginRecording(new SKRect(0, 0, (float)Bounds.Width, (float)Bounds.Height));
        if (Desktop.Current.Glass == GlassKind.None || HostApp.PopupsStayInside)
            _surface.DrawUnscaled(canvas);
        else
        {
            var (controls, glass) = SystemControls.Collect(() => Media.Glass.Collect(() => _surface.DrawUnscaled(canvas)));
            ShowGlass(glass);
            ShowControls(controls);
        }

        context.Custom(new Picture(recorder.EndRecording(), new Avalonia.Rect(Bounds.Size)));
    }

    private List<SystemControl> _controls = [];
    private (Avalonia.Size, bool) _controlsFor;

    private void ShowControls(List<SystemControl> controls)
    {
        var now = (Bounds.Size, SystemLook.IsDark);
        if (controls.SequenceEqual(_controls) && (now == _controlsFor || controls.Count == 0) || Avalonia.Controls.TopLevel.GetTopLevel(this)?.TryGetPlatformHandle()?.Handle is not { } window)
            return;
        (_controls, _controlsFor) = (controls, now);
        Desktop.Current.SetControls(window, controls, SystemLook.IsDark);
    }

    public bool IsShownBySystem(ISystemControlOwner owner) => _controls.Exists(control => ReferenceEquals(control.Owner, owner));

    private List<GlassArea> _glass = [];
    private (Avalonia.Size, bool) _glassFor;

    private void ShowGlass(List<GlassArea> areas)
    {
        var now = (Bounds.Size, SystemLook.IsDark);
        if (areas.SequenceEqual(_glass) && (now == _glassFor || areas.Count == 0) || Avalonia.Controls.TopLevel.GetTopLevel(this)?.TryGetPlatformHandle()?.Handle is not { } window)
            return;
        // The others stay solid, or the system lets the background shine through their title bars.
        if (areas.Count > 0 && Avalonia.Controls.TopLevel.GetTopLevel(this) is WindowHost { TransparencyLevelHint.Count: 0 } host)
            host.TransparencyLevelHint = [Avalonia.Controls.WindowTransparencyLevel.Transparent];
        (_glass, _glassFor) = (areas, now);
        Desktop.Current.SetGlass(window, areas, SystemLook.IsDark);
    }

    private sealed class Picture(SKPicture picture, Avalonia.Rect bounds) : ICustomDrawOperation
    {
        public Avalonia.Rect Bounds => bounds;
        public bool HitTest(Avalonia.Point point) => bounds.Contains(point);
        public bool Equals(ICustomDrawOperation? other) => ReferenceEquals(this, other);
        public void Dispose() { }

        public void Render(ImmediateDrawingContext context)
        {
            if (context.TryGetFeature(typeof(ISkiaSharpApiLeaseFeature)) is not ISkiaSharpApiLeaseFeature feature)
                return;
            using var lease = feature.Lease();
            lease.SkCanvas.DrawPicture(picture);
        }
    }

    // Input

    private static ModifierKeys ToModifiers(KeyModifiers held)
    {
        // What Control does elsewhere, Command does on a Mac. Its own Control is what the Windows key is elsewhere.
        bool mac = OperatingSystem.IsMacOS();
        return ((held & KeyModifiers.Shift) != 0 ? ModifierKeys.Shift : 0) | ((held & KeyModifiers.Alt) != 0 ? ModifierKeys.Alt : 0) |
            ((held & (mac ? KeyModifiers.Meta : KeyModifiers.Control)) != 0 ? ModifierKeys.Control : 0) | ((held & (mac ? KeyModifiers.Control : KeyModifiers.Meta)) != 0 ? ModifierKeys.Windows : 0);
    }

    internal static Input.Key ToKey(AvaloniaKey key) => (Input.Key)(!OperatingSystem.IsMacOS() ? key : key switch
    {
        AvaloniaKey.LWin => AvaloniaKey.LeftCtrl,
        AvaloniaKey.RWin => AvaloniaKey.RightCtrl,
        AvaloniaKey.LeftCtrl => AvaloniaKey.LWin,
        AvaloniaKey.RightCtrl => AvaloniaKey.RWin,
        _ => key
    });

    private Point At(PointerEventArgs e)
    {
        Keyboard.Modifiers = ToModifiers(e.KeyModifiers);
        var at = e.GetPosition(this);
        return new Point(at.X, at.Y);
    }

    /// <summary>Only where the pointer is, without the modifiers an exit event may not carry.</summary>
    private Point Position(PointerEventArgs e)
    {
        var at = e.GetPosition(this);
        return new Point(at.X, at.Y);
    }

    private static MouseButton? ToButton(PointerUpdateKind kind) => kind switch
    {
        PointerUpdateKind.LeftButtonPressed or PointerUpdateKind.LeftButtonReleased => MouseButton.Left,
        PointerUpdateKind.RightButtonPressed or PointerUpdateKind.RightButtonReleased => MouseButton.Right,
        PointerUpdateKind.MiddleButtonPressed or PointerUpdateKind.MiddleButtonReleased => MouseButton.Middle,
        PointerUpdateKind.XButton1Pressed or PointerUpdateKind.XButton1Released => MouseButton.XButton1,
        PointerUpdateKind.XButton2Pressed or PointerUpdateKind.XButton2Released => MouseButton.XButton2,
        _ => null
    };

    protected override void OnPointerMoved(PointerEventArgs e)
    {
        Mouse.Moved(_surface, At(e));
        e.Handled = true;
    }

    protected override void OnPointerPressed(PointerPressedEventArgs e)
    {
        LastPress = e;
        if (ToButton(e.GetCurrentPoint(this).Properties.PointerUpdateKind) is not { } button)
            return;
        var at = At(e);
        // Control and a click is a right click on a Mac.
        if (OperatingSystem.IsMacOS() && button == MouseButton.Left && (Keyboard.Modifiers & ModifierKeys.Windows) != 0)
            _controlClick = button = MouseButton.Right;
        if (!Mouse.Pressed(_surface, at, button, e.ClickCount) && button == MouseButton.Left)
            _surface.PressedEmpty(at, e);
        e.Handled = true;
    }

    private MouseButton? _controlClick;

    protected override void OnPointerReleased(PointerReleasedEventArgs e)
    {
        if (ToButton(e.GetCurrentPoint(this).Properties.PointerUpdateKind) is not { } button)
            return;
        if (button == MouseButton.Left && _controlClick is { } instead)
            (button, _controlClick) = (instead, null);
        Mouse.Released(_surface, At(e), button);
        e.Handled = true;
    }

    protected override void OnPointerCaptureLost(PointerCaptureLostEventArgs e)
    {
        // The system took the mouse, for moving the window for example: the release never comes.
        if (Mouse.LeftButton == ButtonState.Pressed)
            Mouse.WasTaken();
    }

    protected override void OnPointerExited(PointerEventArgs e) => Mouse.Left(_surface, Position(e));

    protected override void OnPointerWheelChanged(PointerWheelEventArgs e)
    {
        var at = At(e);
        // A touchpad sends small parts of a step.
        _wheel += (e.Delta.Y != 0 ? e.Delta.Y : e.Delta.X) * Mouse.WheelDelta;
        int delta = (int)_wheel;
        if (delta == 0)
            return;
        _wheel -= delta;
        Mouse.Wheeled(_surface, at, delta);
        e.Handled = true;
    }

    protected override void OnKeyDown(Avalonia.Input.KeyEventArgs e)
    {
        var key = ToKey(e.Key);
        Keyboard.Modifiers = ToModifiers(e.KeyModifiers) | OwnModifier(key);
        e.Handled = Keyboard.Pressed(_surface, key);
    }

    protected override void OnKeyUp(Avalonia.Input.KeyEventArgs e)
    {
        var key = ToKey(e.Key);
        Keyboard.Modifiers = ToModifiers(e.KeyModifiers) & ~OwnModifier(key);
        e.Handled = Keyboard.Released(_surface, key);
    }

    private static ModifierKeys OwnModifier(Input.Key key) => key switch
    {
        Input.Key.LeftShift or Input.Key.RightShift => ModifierKeys.Shift,
        Input.Key.LeftCtrl or Input.Key.RightCtrl => ModifierKeys.Control,
        Input.Key.LeftAlt or Input.Key.RightAlt => ModifierKeys.Alt,
        Input.Key.LWin or Input.Key.RWin => ModifierKeys.Windows,
        _ => ModifierKeys.None
    };

    protected override void OnTextInput(TextInputEventArgs e)
    {
        if (e.Text is { Length: > 0 } text)
            e.Handled = Keyboard.Typed(_surface, text);
    }

    // Writing with an input method, as for Chinese and Japanese

    private Composer? _client;
    public void CaretMoved() => _client?.Moved();

    private sealed class Composer(SurfaceView view) : TextInputMethodClient
    {
        private static TextBoxBase.TextView? Text => (Keyboard.FocusedElement as TextBoxBase)?.View;
        public override Avalonia.Visual TextViewVisual => view;
        public override bool SupportsPreedit => true;
        public override bool SupportsSurroundingText => false;
        public override string SurroundingText => "";
        public override TextSelection Selection { get => default; set { } }
        public override void SetPreeditText(string? preeditText) => Text?.Compose(preeditText ?? "");
        public void Moved() => RaiseCursorRectangleChanged();

        public override Avalonia.Rect CursorRectangle
        {
            get
            {
                if (Text is not { Surface: { } surface } text || surface != view._surface)
                    return default;
                var area = text.TransformToAncestor(surface.Root).TransformBounds(text.CaretArea);
                return new Avalonia.Rect(area.X, area.Y, area.Width, area.Height);
            }
        }
    }
}

/// <summary>A surface that is shown by Avalonia.</summary>
internal abstract class ViewSurface : Surface
{
    protected ViewSurface(UIElement root) : base(root)
    {
        View = new SurfaceView(this);
        Drops = new DropTarget(this);
    }

    public SurfaceView View { get; }
    public DropTarget Drops { get; }
    public override void Redraw() => View.InvalidateVisual();
    public override void ShowCursor(Input.Cursor cursor) => View.Cursor = cursor.Avalonia;
    public override void CaretMoved(FrameworkElement text) => View.CaretMoved();

    public override bool OpenForSystem(ISystemControlOwner list)
    {
        if (!View.IsShownBySystem(list))
            return false;
        View.Dispatcher.Post(() => Desktop.Current.OpenList(list));
        return true;
    }

    public void DrawUnscaled(SKCanvas canvas)
    {
        canvas.Scale((float)(1 / Scale));
        Draw(canvas);
    }

    /// <summary>A press that nothing in it wanted.</summary>
    public virtual void PressedEmpty(Point at, PointerPressedEventArgs e) { }

    public override Point ToScreen(Point point)
    {
        var pixels = ScreenSpace.FromSystem(View.PointToScreen(new Avalonia.Point(point.X, point.Y)));
        return new Point(pixels.X, pixels.Y);
    }

    public override Point FromScreen(Point point)
    {
        var at = View.PointToClient(ScreenSpace.ToSystem(new Drawing.Point((int)Math.Round(point.X), (int)Math.Round(point.Y))));
        return new Point(at.X, at.Y);
    }
}

internal sealed class WindowSurface(Window window, WindowHost host) : ViewSurface(window)
{
    private HwndSource? _source;
    public HwndSource Source => _source ??= new HwndSource(host);
    public override double Scale => host.Scale;
    protected override void LayOutRoot() => host.LayOut();

    public override void PressedEmpty(Point at, PointerPressedEventArgs e)
    {
        if (window.WindowStyle != WindowStyle.None && !window.ExtendsIntoTitleBar || WindowChrome.GetWindowChrome(window) is not { } chrome)
            return;
        var edge = chrome.ResizeBorderThickness;
        var size = window.RenderSize;
        if (window.WindowState == WindowState.Normal && window.WindowStyle == WindowStyle.None)
        {
            bool left = at.X < edge.Left, right = at.X >= size.Width - edge.Right, top = at.Y < edge.Top, bottom = at.Y >= size.Height - edge.Bottom;
            Avalonia.Controls.WindowEdge? side = (left, right, top, bottom) switch
            {
                (true, _, true, _) => Avalonia.Controls.WindowEdge.NorthWest,
                (_, true, true, _) => Avalonia.Controls.WindowEdge.NorthEast,
                (true, _, _, true) => Avalonia.Controls.WindowEdge.SouthWest,
                (_, true, _, true) => Avalonia.Controls.WindowEdge.SouthEast,
                (true, _, _, _) => Avalonia.Controls.WindowEdge.West,
                (_, true, _, _) => Avalonia.Controls.WindowEdge.East,
                (_, _, true, _) => Avalonia.Controls.WindowEdge.North,
                (_, _, _, true) => Avalonia.Controls.WindowEdge.South,
                _ => null
            };
            if (side is { } edgeOfWindow)
            {
                host.BeginResizeDrag(edgeOfWindow, e);
                return;
            }
        }

        if (at.Y >= chrome.CaptionHeight + edge.Top || Mouse.DirectlyOver is { } over && WindowChrome.GetIsHitTestVisibleInChrome(over))
            return;
        if (e.ClickCount == 2 && window.ResizeMode is ResizeMode.CanResize or ResizeMode.CanResizeWithGrip)
            window.WindowState = window.WindowState == WindowState.Maximized ? WindowState.Normal : WindowState.Maximized;
        else
            host.BeginMove();
    }
}

internal sealed class WindowHost : AvaloniaWindow
{
    private readonly Window _window;
    private bool _closeForGood, _sizing;
    private double _scale;

    public WindowHost(Window window)
    {
        _window = window;
        Surface = new WindowSurface(window, this);
        WindowStartupLocation = Avalonia.Controls.WindowStartupLocation.Manual;
        Template = new FuncControlTemplate<AvaloniaWindow>((_, _) => HostApp.PopupsStayInside ? HostApp.WithPopups(Surface.View) : Surface.View);
        if (window.AllowsTransparency)
            TransparencyLevelHint = [Avalonia.Controls.WindowTransparencyLevel.Transparent];
        // The frame of a window on Linux, see WindowFrame.
        if (OperatingSystem.IsLinux() && !HostApp.PopupsStayInside && window.WindowStyle != WindowStyle.None)
        {
            _frame = new WindowFrame(this, hasBar: !window.ExtendsIntoTitleBar);
            if (Desktop.Current.BlendsWindows)
                TransparencyLevelHint = [Avalonia.Controls.WindowTransparencyLevel.Transparent];
            Opened += (_, _) => FrameChanged();
            // GNOME makes a window bigger by the shadow if it only hears about it once the window is open.
            FrameChanged();
        }
        else if (window.ExtendsIntoTitleBar)
        {
            ExtendClientAreaToDecorationsHint = true;
            ExtendClientAreaTitleBarHeightHint = window.TitleBarHeight;
            const double tall = 50;
            if (window.TitleBarHeight >= tall && !HostApp.PopupsStayInside && TryGetPlatformHandle()?.Handle is { } handle)
                Desktop.Current.SetTallTitleBar(handle);
        }

        _scale = Scale;
        ApplyLook();
        SizeWasSet();
        Activated += (_, _) =>
        {
            Surface.View.Focus();
            _window.WasActivated(true);
            _frame?.Update();
        };
        Deactivated += (_, _) =>
        {
            _window.WasActivated(false);
            _frame?.Update();
        };
        PositionChanged += (_, _) => Follow();
        Resized += (_, _) =>
        {
            _frame?.Update();
            Follow();
            if (!_sizing)
                _window.InvalidateMeasure();
        };
        ScalingChanged += (_, _) =>
        {
            double before = _scale;
            _scale = Scale;
            _window.ScaleChanged(before, _scale);
        };
        Closing += (_, e) =>
        {
            if (_closeForGood)
                return;
            e.Cancel = true;
            _window.Close();
        };
    }

    protected override Type StyleKeyOverride => typeof(AvaloniaWindow);
    public WindowSurface Surface { get; }
    public nint Handle => TryGetPlatformHandle()?.Handle ?? 0;
    public double Scale => ScreenSpace.PerUnit(RenderScaling);

    /// <summary>In pixels of the whole desktop.</summary>
    public Drawing.Rectangle Bounds_ => new(Place, new Drawing.Size((int)Math.Round(ClientSize.Width * Scale), (int)Math.Round((ClientSize.Height + (_frame?.Above ?? 0)) * Scale)));

    private readonly WindowFrame? _frame;

    /// <summary>For the system the shadow that we draw is a part of the window. For everybody else it is not.</summary>
    private int Around => (int)Math.Round((_frame?.Around ?? 0) * Scale);

    private Drawing.Point Place
    {
        get
        {
            var at = ScreenSpace.FromSystem(Position);
            return new Drawing.Point(at.X + Around, at.Y + Around);
        }
    }

    private void FrameChanged()
    {
        _frame?.Update();
        if (_frame is not null && Handle is not 0 and var handle)
            Desktop.Current.SetShadow(handle, Around);
    }

    public void ApplyLook()
    {
        Title = _window.Title;
        WindowDecorations = _window.WindowStyle == WindowStyle.None ? Avalonia.Controls.WindowDecorations.None : Avalonia.Controls.WindowDecorations.Full;
        CanResize = _window.ResizeMode is ResizeMode.CanResize or ResizeMode.CanResizeWithGrip;
        CanMaximize = CanResize;
        CanMinimize = _window.ResizeMode != ResizeMode.NoResize;
        Topmost = _window.Topmost;
        ShowInTaskbar = _window.ShowInTaskbar;
        Background = _window.AllowsTransparency ? null : _window.Background is System.Windows.Media.SolidColorBrush { Color: var color } ? new Avalonia.Media.SolidColorBrush(Avalonia.Media.Color.FromArgb(color.A, color.R, color.G, color.B)) : null;
        // The title bar goes with the window: light text on dark.
        if (_window.Background is System.Windows.Media.SolidColorBrush { Color: { A: > 0 } back })
            RequestedThemeVariant = back.R * 0.299 + back.G * 0.587 + back.B * 0.114 < 128 ? ThemeVariant.Dark : ThemeVariant.Light;
        if (_window.Icon is Media.Imaging.BitmapSource { Pixels: { } pixels } && !ReferenceEquals(pixels, _iconShown))
        {
            _iconShown = pixels;
            using var data = pixels.Encode(SKEncodedImageFormat.Png, 100);
            using var stream = new MemoryStream(data.ToArray());
            Icon = new Avalonia.Controls.WindowIcon(stream);
        }

        _frame?.Update(_window.IsRightToLeft);
    }

    private SKBitmap? _iconShown;

    // Size and place

    public void SizeWasSet()
    {
        MinWidth = _window.MinWidth;
        MinHeight = _window.MinHeight;
        MaxWidth = _window.MaxWidth;
        MaxHeight = _window.MaxHeight;
        if (_window.SizeToContent != System.Windows.SizeToContent.Manual)
        {
            _window.InvalidateMeasure();
            return;
        }

        var size = _window.WantedSize(ClientSize is { Width: > 0 } now ? new Size(now.Width, now.Height) : new Size(800, 600));
        Resize(size);
    }

    private void Resize(Size size)
    {
        if (WindowState != Avalonia.Controls.WindowState.Normal || Math.Abs(ClientSize.Width - size.Width) < 0.01 && Math.Abs(ClientSize.Height - size.Height) < 0.01 && !double.IsNaN(Width))
            return;
        _sizing = true;
        (Width, Height) = (size.Width, size.Height);
        _sizing = false;
    }

    public void LayOut()
    {
        if (_window.SizeToContent != System.Windows.SizeToContent.Manual)
            Resize(_window.WantedSize(new Size(ClientSize.Width, ClientSize.Height)));
        // Until the system has given it that size, it is laid out for the size it will have.
        bool own = WindowState == Avalonia.Controls.WindowState.Normal && (!IsVisible || _window.SizeToContent != System.Windows.SizeToContent.Manual) && !double.IsNaN(Width) && !double.IsNaN(Height);
        var size = own ? new Size(Width, Height) : new Size(ClientSize.Width, ClientSize.Height);
        _window.Measure(size);
        _window.Arrange(new Rect(size));
    }

    /// <summary>The system moves a window around while it opens it. That is not where it should be.</summary>
    public bool IsOpening { get; set; }

    /// <summary>The size it will have. Before it is on the screen, Linux says the one of an empty window.</summary>
    public Avalonia.Size OpeningSize => new(double.IsNaN(Width) ? ClientSize.Width : Width, (double.IsNaN(Height) ? ClientSize.Height : Height) + (_frame?.Above ?? 0));

    public Drawing.Point ToPixels(double left, double top) => new((int)Math.Round(left * Scale), (int)Math.Round(top * Scale));

    public void Put(double left, double top)
    {
        var place = ToPixels(left, top);
        PutPixels(place.X, place.Y);
    }

    /// <summary>To its place after it was opened, also for what the window knows about it.</summary>
    public void PutBack(Drawing.Point place)
    {
        PutPixels(place.X, place.Y);
        _window.Follow(place.X / Scale, place.Y / Scale, new Size(ClientSize.Width, ClientSize.Height), System.Windows.WindowState.Normal);
    }

    public void PutPixels(int x, int y) => Position = ScreenSpace.ToSystem(new Drawing.Point(x - Around, y - Around));

    public void ApplyState(WindowState state) => WindowState = state switch
    {
        System.Windows.WindowState.Minimized => Avalonia.Controls.WindowState.Minimized,
        System.Windows.WindowState.Maximized => Avalonia.Controls.WindowState.Maximized,
        _ => Avalonia.Controls.WindowState.Normal
    };

    private void Follow()
    {
        if (_closeForGood || !IsVisible || IsOpening)
            return;
        var at = Place;
        var state = WindowState switch { Avalonia.Controls.WindowState.Minimized => System.Windows.WindowState.Minimized, Avalonia.Controls.WindowState.Normal => System.Windows.WindowState.Normal, _ => System.Windows.WindowState.Maximized };
        _window.Follow(at.X / Scale, at.Y / Scale, new Size(ClientSize.Width, ClientSize.Height), state);
    }

    protected override void OnPropertyChanged(Avalonia.AvaloniaPropertyChangedEventArgs change)
    {
        base.OnPropertyChanged(change);
        if (change.Property == WindowStateProperty && Surface is not null)
        {
            FrameChanged();
            Follow();
        }
    }

    public void BeginMove()
    {
        if (Surface.View.LastPress is { } press)
            BeginMoveDrag(press);
    }

    /// <summary>When the first picture of it is on its way to the screen.</summary>
    public void AfterFrame(Action action) => RequestAnimationFrame(_ => _window.Dispatcher.BeginInvoke(action, Threading.DispatcherPriority.Background));

    public void CloseForGood()
    {
        _closeForGood = true;
        Close();
    }
}

/// <summary>Something that is open over a window, like a menu. Avalonia finds a place for it on the screen.</summary>
internal sealed class PopupSurface : ViewSurface
{
    private readonly Popup _owner;
    private readonly ViewSurface _below;
    private readonly AvaloniaPopup _popup;
    private readonly Frame _frame;
    private bool _isOpen;

    /// <summary>The room for the shadow around it. On a Mac the system draws one, and tips of GNOME have none.</summary>
    private readonly double _shadow;

    /// <summary>The ones that are open, for tests.</summary>
    internal static readonly List<PopupSurface> All = [];

    /// <summary>Gives the popup the size of what is in it.</summary>
    private sealed class Frame(PopupSurface surface) : Avalonia.Controls.Decorator
    {
        protected override Avalonia.Size MeasureOverride(Avalonia.Size availableSize)
        {
            double around = surface._shadow * 2;
            surface.Root.Measure(new Size(Math.Max(0, availableSize.Width - around), Math.Max(0, availableSize.Height - around)));
            var size = new Avalonia.Size(surface.Root.DesiredSize.Width, surface.Root.DesiredSize.Height);
            Child?.Measure(size);
            return new Avalonia.Size(size.Width + around, size.Height + around);
        }

        protected override Avalonia.Size ArrangeOverride(Avalonia.Size finalSize)
        {
            var inside = new Avalonia.Rect(finalSize).Deflate(surface._shadow);
            surface.Root.Arrange(new Rect(0, 0, inside.Width, inside.Height));
            Child?.Arrange(inside);
            return finalSize;
        }

        public override void Render(Avalonia.Media.DrawingContext context)
        {
            if (surface._shadow > 0)
                context.DrawRectangle(null, null, new Avalonia.RoundedRect(new Avalonia.Rect(Bounds.Size).Deflate(surface._shadow), RadiusOf(surface.Root)), Shadow);
        }

        /// <summary>The corners of the panel that everything else is on.</summary>
        private static double RadiusOf(Media.Visual visual)
        {
            if (visual is Controls.Border { Background: not null } panel)
                return panel.CornerRadius.TopLeft;
            return visual.VisualChildrenCountCore > 0 ? RadiusOf(visual.GetVisualChildCore(0)) : 0;
        }

        /// <summary>As libadwaita has it around what opens over a window.</summary>
        private static readonly Avalonia.Media.BoxShadows Shadow = Avalonia.Media.BoxShadows.Parse("0 1 5 1 #17000000, 0 2 14 3 #17000000");
    }

    public PopupSurface(PopupRoot root, Popup owner) : base(root)
    {
        _owner = owner;
        _below = (ViewSurface)owner.Target.Surface!;
        _shadow = SystemLook.IsMac || IsTip || !Desktop.Current.BlendsWindows ? 0 : 18;
        _frame = new Frame(this) { Child = View, IsHitTestVisible = !IsTip };
        var target = owner.Target;
        var area = target.TransformToAncestor(_below.Root).TransformBounds(new Rect(target.RenderSize));
        bool rightToLeft = target is FrameworkElement { IsRightToLeft: true };
        var placement = !rightToLeft ? owner.Placement : owner.Placement switch { PlacementMode.Left => PlacementMode.Right, PlacementMode.Right => PlacementMode.Left, var other => other };
        _popup = new AvaloniaPopup
        {
            Child = _frame,
            PlacementTarget = _below.View,
            PlacementRect = new Avalonia.Rect(area.X, area.Y, area.Width, area.Height),
            Placement = placement switch
            {
                PlacementMode.Bottom => rightToLeft ? AvaloniaPlacement.BottomEdgeAlignedRight : AvaloniaPlacement.BottomEdgeAlignedLeft,
                PlacementMode.Top => rightToLeft ? AvaloniaPlacement.TopEdgeAlignedRight : AvaloniaPlacement.TopEdgeAlignedLeft,
                PlacementMode.Right => AvaloniaPlacement.RightEdgeAlignedTop,
                PlacementMode.Left => AvaloniaPlacement.LeftEdgeAlignedTop,
                PlacementMode.Center => AvaloniaPlacement.Center,
                _ => AvaloniaPlacement.Pointer
            },
            HorizontalOffset = (rightToLeft ? -owner.HorizontalOffset : owner.HorizontalOffset) + placement switch
            {
                PlacementMode.Left => _shadow,
                PlacementMode.Center => 0,
                PlacementMode.Bottom or PlacementMode.Top when rightToLeft => _shadow,
                _ => -_shadow
            },
            VerticalOffset = owner.VerticalOffset + (owner.Placement == PlacementMode.Mouse ? 18 : 0) + (owner.Placement switch { PlacementMode.Top => _shadow, PlacementMode.Center => 0, _ => -_shadow }),
            IsLightDismissEnabled = !owner.StaysOpen,
            Topmost = true,
            WindowManagerAddShadowHint = SystemLook.IsMac, // the shadow of the system
            ShouldUseOverlayLayer = HostApp.PopupsStayInside
        };
        _popup.Closed += (_, _) =>
        {
            if (!_isOpen)
                return;
            _isOpen = false;
            All.Remove(this);
            _owner.WasClosed();
        };
    }

    public override double Scale => ScreenSpace.PerUnit((Avalonia.Controls.TopLevel.GetTopLevel(View) ?? Avalonia.Controls.TopLevel.GetTopLevel(_below.View))?.RenderScaling ?? 1);

    /// <summary>The mouse goes through it, or it would close itself when it opens under the pointer.</summary>
    private bool IsTip => ((PopupRoot)Root).Child is Controls.ToolTip;

    protected override void LayOutRoot()
    {
        _frame.InvalidateMeasure();
        _frame.InvalidateArrange();
    }

    public void Open()
    {
        Root.HostIsVisible = true;
        Root.UpdateIsVisible();
        Root.InvalidateMeasure();
        ((Avalonia.Controls.ISetLogicalParent)_popup).SetParent(_below.View);
        _isOpen = true;
        All.Add(this);
        _popup.IsOpen = true;
        if (IsTip && !HostApp.PopupsStayInside && Avalonia.Controls.TopLevel.GetTopLevel(View)?.TryGetPlatformHandle()?.Handle is { } window)
            Desktop.Current.SetClickThrough(window, true);
        Root.SurfaceIsShown = true;
        (Root as FrameworkElement)!.SurfaceChanged();
    }

    public void Close()
    {
        _isOpen = false;
        All.Remove(this);
        Mouse.Forget(this);
        Root.HostIsVisible = Root.SurfaceIsShown = false;
        Root.UpdateIsVisible();
        (Root as FrameworkElement)!.SurfaceChanged();
        _popup.IsOpen = false;
        _popup.Child = null;
        ((Avalonia.Controls.ISetLogicalParent)_popup).SetParent(null);
        Root.OwnSurface = null;
    }
}
