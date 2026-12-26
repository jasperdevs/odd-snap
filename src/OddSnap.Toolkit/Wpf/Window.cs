using System.ComponentModel;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Documents;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Threading;
using OddSnap.Toolkit;
using Monitor = OddSnap.Toolkit.Monitor;
using SystemDesktop = OddSnap.Toolkit.Desktop;

namespace System.Windows
{
    public delegate void DpiChangedEventHandler(object sender, DpiChangedEventArgs e);
    public delegate void HwndDpiChangedEventHandler(object sender, HwndDpiChangedEventArgs e);
    public sealed class DpiChangedEventArgs(DpiScale before, DpiScale now) : RoutedEventArgs
    {
        public DpiScale OldDpi { get; } = before;
        public DpiScale NewDpi { get; } = now;
    }

    public sealed class HwndDpiChangedEventArgs(DpiScale before, DpiScale now) : EventArgs
    {
        public DpiScale OldDpi { get; } = before;
        public DpiScale NewDpi { get; } = now;
    }

    /// <summary>A window of the system, with elements in it. Left, Top and its size are in units of its monitor, like in WPF.</summary>
    public class Window : ContentControl
    {
        private static DependencyProperty Property<T>(string name, T value, Action<Window>? changed = null) => DependencyProperty.Register(name, typeof(T), typeof(Window), new PropertyMetadata(value, changed is null ? null : (d, _) => changed((Window)d)));

        public static readonly DependencyProperty TitleProperty = Property("Title", "", window => window._host?.ApplyLook()), IconProperty = Property<ImageSource?>("Icon", null, window => window._host?.ApplyLook()),
            LeftProperty = Property("Left", double.NaN, window => window.PlaceChanged()), TopProperty = Property("Top", double.NaN, window => window.PlaceChanged()),
            WindowStateProperty = Property("WindowState", WindowState.Normal, window => window.StateWasSet()), WindowStyleProperty = Property("WindowStyle", WindowStyle.SingleBorderWindow, window => window._host?.ApplyLook()),
            ResizeModeProperty = Property("ResizeMode", ResizeMode.CanResize, window => window._host?.ApplyLook()), TopmostProperty = Property("Topmost", false, window => window._host?.ApplyLook()), ShowInTaskbarProperty = Property("ShowInTaskbar", true, window => window._host?.ApplyLook()),
            SizeToContentProperty = Property("SizeToContent", SizeToContent.Manual, window => window.InvalidateMeasure()), IsActiveProperty = Property("IsActive", false), AllowsTransparencyProperty = Property("AllowsTransparency", false);

        private static new readonly ControlTemplate Plain = new(typeof(Window)) { Factory = MakePlain };

        private static TemplateContent MakePlain()
        {
            var parent = FrameworkTemplate.TemplateParents.Peek();
            var border = new Border { TemplatedParent = parent, Child = new AdornerDecorator { TemplatedParent = parent, Child = new ContentPresenter { TemplatedParent = parent } } };
            border.SetLayer(Border.BackgroundProperty, ValueLayer.Template, new Data.TemplateBinding(BackgroundProperty));
            border.SetLayer(Border.BorderBrushProperty, ValueLayer.Template, new Data.TemplateBinding(BorderBrushProperty));
            border.SetLayer(Border.BorderThicknessProperty, ValueLayer.Template, new Data.TemplateBinding(BorderThicknessProperty));
            return new TemplateContent(border, []);
        }

        static Window()
        {
            TemplateProperty.OverrideMetadata(typeof(Window), new PropertyMetadata(Plain));
            BackgroundProperty.OverrideMetadata(typeof(Window), new PropertyMetadata(Brushes.White));
        }

        private WindowHost? _host;
        private Window? _owner;
        private nint _ownerHandle;
        private bool _following, _closing, _closed, _isDialog, _wasShown;
        private bool? _dialogResult;
        private DispatcherFrame? _dialog;
        private Rect _restore;

        public event EventHandler? SourceInitialized, ContentRendered, Closed, Activated, Deactivated, StateChanged, LocationChanged;
        public event CancelEventHandler? Closing;
        public event DpiChangedEventHandler? DpiChanged;

        public string Title { get => (string)GetValue(TitleProperty)!; set => SetValue(TitleProperty, value ?? ""); }
        public ImageSource? Icon { get => (ImageSource?)GetValue(IconProperty); set => SetValue(IconProperty, value); }
        public double Left { get => (double)GetValue(LeftProperty)!; set => SetValue(LeftProperty, value); }
        public double Top { get => (double)GetValue(TopProperty)!; set => SetValue(TopProperty, value); }
        public WindowState WindowState { get => (WindowState)GetValue(WindowStateProperty)!; set => SetValue(WindowStateProperty, value); }
        public WindowStyle WindowStyle { get => (WindowStyle)GetValue(WindowStyleProperty)!; set => SetValue(WindowStyleProperty, value); }
        public ResizeMode ResizeMode { get => (ResizeMode)GetValue(ResizeModeProperty)!; set => SetValue(ResizeModeProperty, value); }
        public SizeToContent SizeToContent { get => (SizeToContent)GetValue(SizeToContentProperty)!; set => SetValue(SizeToContentProperty, value); }
        public bool Topmost { get => (bool)GetValue(TopmostProperty)!; set => SetValue(TopmostProperty, value); }
        public bool ShowInTaskbar { get => (bool)GetValue(ShowInTaskbarProperty)!; set => SetValue(ShowInTaskbarProperty, value); }
        public bool AllowsTransparency { get => (bool)GetValue(AllowsTransparencyProperty)!; set => SetValue(AllowsTransparencyProperty, value); }
        public bool IsActive => (bool)GetValue(IsActiveProperty)!;
        public bool ShowActivated { get; set; } = true;
        public WindowStartupLocation WindowStartupLocation { get; set; }
        public Rect RestoreBounds => _restore;
        public WindowCollection OwnedWindows => new(Application.OpenWindows.Where(window => window._owner == this));

        /// <summary>The content goes on below the title bar of the system. Set it before the window is shown.</summary>
        public bool ExtendsIntoTitleBar { get; set; }

        /// <summary>How high the title bar of the system is over the content, when it goes on below it.</summary>
        public double TitleBarHeight { get; set; } = 32;

        /// <summary>Before it is shown, the desktop is asked to leave it exactly where it is put. For windows that never get the keyboard.</summary>
        internal bool LeaveWherePut { get; set; }

        public Window? Owner { get => _owner; set => _owner = value; }
        internal nint OwnerHandle { get => _owner?._host?.Handle ?? _ownerHandle; set => (_ownerHandle, _owner) = (value, Application.OpenWindows.FirstOrDefault(window => window._host?.Handle == value)); }
        internal WindowHost? Host => _host;
        internal Avalonia.Controls.Window? HostWindow => _host;

        public bool? DialogResult
        {
            get => _dialogResult;
            set
            {
                if (!_isDialog)
                    throw new InvalidOperationException("Only a dialog has a result.");
                _dialogResult = value;
                Close();
            }
        }

#nullable disable annotations // as in WPF
        public static Window GetWindow(DependencyObject element)
        {
            for (var part = element as UIElement ?? (element as TextElement)?.Host; part is not null; part = part.RouteParent)
                if (part is Window window)
                    return window;
            return null;
        }
#nullable restore annotations

        // Creating and showing

        internal nint EnsureHandle()
        {
            if (_host is not null)
                return _host.Handle;
            if (_closed)
                throw new InvalidOperationException("The window is closed.");
            EnsureStyle();
            _host = new WindowHost(this);
            Application.OpenWindows.Add(this);
            SourceInitialized?.Invoke(this, EventArgs.Empty);
            return _host?.Handle ?? 0;
        }

        public void Show()
        {
            if (_closed)
                throw new InvalidOperationException("The window is closed.");
            if (_host is { IsVisible: true })
                return;
            _changingVisibility = true;
            Visibility = Visibility.Visible;
            _changingVisibility = false;
            EnsureHandle();
            if (_host is null)
                return;
            HostIsVisible = true;
            UpdateIsVisible();
            // Its size and what is in it are there before it is on the screen. While it was hidden nothing was laid out.
            _host.Surface.QueueMeasure(this);
            _host.Surface.UpdateLayout();
            Drawing.Point? place = !_wasShown ? PutAtStart() : double.IsNaN(Left) || double.IsNaN(Top) ? null : _host.ToPixels(Left, Top);
            _host.ShowActivated = ShowActivated;
            _host.ApplyState(WindowState);
            if (LeaveWherePut)
                SystemDesktop.Current.SetFree(_host.Handle);
            _host.IsOpening = true;
            // The owner can also be a capture window or the editor.
            if ((_owner?._host ?? Forms.Form.FromHandle(_ownerHandle)?.Window) is { IsVisible: true } owner)
                _host.Show(owner);
            else
                _host.Show();
            _host.IsOpening = false;
            // macOS and some window managers choose their own place first.
            if (WindowState == WindowState.Normal && place is { } wanted)
                _host.PutBack(wanted);
            SurfaceIsShown = true;
            SurfaceChanged();
            if (_wasShown)
                return;
            _wasShown = true;
            _host.AfterFrame(() => ContentRendered?.Invoke(this, EventArgs.Empty));
        }

        public bool? ShowDialog()
        {
            _isDialog = true;
            _dialogResult = null;
            _owner ??= Application.ActiveWindow;
            var blocked = Application.OpenWindows.Where(window => window != this && window.Host is { IsEnabled: true, IsVisible: true }).ToList();
            foreach (var window in blocked)
                window.Host!.IsEnabled = false;
            try
            {
                Show();
                Activate();
                if (!_closed)
                    Dispatcher.PushFrame(_dialog = new DispatcherFrame());
            }
            finally
            {
                foreach (var window in blocked)
                    if (window.Host is { } host)
                        host.IsEnabled = true;
                _dialog = null;
            }

            _owner?.Activate();
            return _dialogResult ?? false;
        }

        internal void CancelDialog()
        {
            if (!_isDialog || _closed)
                return;
            _dialogResult ??= false;
            Close();
        }

        private bool _changingVisibility;

        public void Hide()
        {
            _changingVisibility = true;
            Visibility = Visibility.Hidden;
            _changingVisibility = false;
            HostIsVisible = false;
            UpdateIsVisible();
            _host?.Hide();
        }

        public void Close()
        {
            if (_closed || _closing)
                return;
            _closing = true;
            var e = new CancelEventArgs();
            try
            {
                OnClosing(e);
            }
            finally
            {
                _closing = false;
            }

            if (e.Cancel)
            {
                _dialogResult = null;
                return;
            }

            _closed = true;
            foreach (var owned in OwnedWindows.ToArray())
                owned.Close();
            HostIsVisible = SurfaceIsShown = false;
            UpdateIsVisible();
            SurfaceChanged();
            if (IsActive)
                SetValue(IsActiveProperty, false);
            if (_host is { } host)
            {
                Mouse.Forget(host.Surface);
                Keyboard.Deactivated(host.Surface);
                Application.OpenWindows.Remove(this);
                _host = null;
                host.CloseForGood();
            }

            OnClosed(EventArgs.Empty);
            if (_dialog is not null)
                _dialog.Continue = false;
            Application.Current?.WindowWasClosed();
        }

        protected virtual void OnClosing(CancelEventArgs e) => Closing?.Invoke(this, e);
        protected virtual void OnClosed(EventArgs e) => Closed?.Invoke(this, e);
        protected virtual void OnActivated(EventArgs e) => Activated?.Invoke(this, e);
        protected virtual void OnDeactivated(EventArgs e) => Deactivated?.Invoke(this, e);

        public bool Activate()
        {
            if (_host is null)
                return false;
            if (_host.WindowState == Avalonia.Controls.WindowState.Minimized)
                WindowState = WindowState.Normal;
            _host.Activate();
            return true;
        }

        /// <summary>Called while the mouse is down: the window goes where the mouse goes.</summary>
        public void DragMove() => _host?.BeginMove();

        internal void WasActivated(bool active)
        {
            if (IsActive == active || _closed)
                return;
            SetValue(IsActiveProperty, active);
            if (active)
            {
                if (_host!.Surface.LastFocused is { Surface: not null, IsVisible: true } last && Keyboard.FocusedElement is null)
                    Keyboard.Focus(last);
                OnActivated(EventArgs.Empty);
            }
            else
            {
                ToolTipService.Close();
                Keyboard.Deactivated(_host!.Surface);
                OnDeactivated(EventArgs.Empty);
            }
        }

        // Where it is and how large

        private double MonitorScale => _host?.Scale ?? SystemDesktop.Current.Monitors.First(monitor => monitor.IsPrimary).Scale;

        /// <summary>Where it opens, or nothing if the system chooses.</summary>
        private Drawing.Point? PutAtStart()
        {
            if (WindowStartupLocation == WindowStartupLocation.Manual)
            {
                if (double.IsNaN(Left) || double.IsNaN(Top))
                    return null;
                _host!.Put(Left, Top);
                return _host.ToPixels(Left, Top);
            }

            var monitors = SystemDesktop.Current.Monitors;
            var pointer = SystemDesktop.Current.PointerPosition;
            var monitor = monitors.FirstOrDefault(monitor => monitor.Bounds.Contains(pointer)) ?? monitors.First(monitor => monitor.IsPrimary);
            var area = monitor.WorkingArea;
            if (WindowStartupLocation == WindowStartupLocation.CenterOwner && _owner is { _host: { IsVisible: true } host } owner && owner.WindowState != WindowState.Minimized)
            {
                area = host.Bounds_;
                monitor = monitors.FirstOrDefault(monitor => monitor.Bounds.Contains(area.X + area.Width / 2, area.Y + area.Height / 2)) ?? monitor;
            }

            var size = _host!.OpeningSize;
            double x = area.X + (area.Width - size.Width * monitor.Scale) / 2, y = area.Y + (area.Height - size.Height * monitor.Scale) / 2;
            var room = monitor.WorkingArea;
            var place = new Drawing.Point((int)Math.Max(room.X, Math.Min(x, room.Right - size.Width * monitor.Scale)), (int)Math.Max(room.Y, Math.Min(y, room.Bottom - size.Height * monitor.Scale)));
            _host.PutPixels(place.X, place.Y);
            return place;
        }

        private void PlaceChanged()
        {
            if (!_following && _host is not null && !double.IsNaN(Left) && !double.IsNaN(Top))
                _host.Put(Left, Top);
        }

        private void StateWasSet()
        {
            if (!_following)
                _host?.ApplyState(WindowState);
            StateChanged?.Invoke(this, EventArgs.Empty);
        }

        /// <summary>The user or the system moved or resized it.</summary>
        internal void Follow(double left, double top, Size size, WindowState state)
        {
            _following = true;
            try
            {
                bool moved = left != Left || top != Top;
                if (moved)
                {
                    SetValue(LeftProperty, left);
                    SetValue(TopProperty, top);
                }

                if (state != WindowState)
                    WindowState = state;
                if (state == WindowState.Normal)
                    _restore = new Rect(left, top, size.Width, size.Height);
                if (state != WindowState.Minimized && SizeToContent == SizeToContent.Manual && _wasShown)
                {
                    SetValue(WidthProperty, size.Width);
                    SetValue(HeightProperty, size.Height);
                }

                if (moved)
                    LocationChanged?.Invoke(this, EventArgs.Empty);
            }
            finally
            {
                _following = false;
            }
        }

        internal void ScaleChanged(double before, double now)
        {
            var (old, scale) = (new DpiScale(before, before), new DpiScale(now, now));
            DpiChanged?.Invoke(this, new DpiChangedEventArgs(old, scale) { Source = this });
            HwndSource.FromWindow(this)?.RaiseDpiChanged(old, scale);
            InvalidateMeasure();
        }

        // The size of the window is that of its content here. Its own limits are for the window, and not for the layout.
        private protected override (double MinWidth, double MaxWidth, double MinHeight, double MaxHeight) Limits => (0, double.PositiveInfinity, 0, double.PositiveInfinity);

        /// <summary>The size the window wants, for a client area of this size now.</summary>
        internal Size WantedSize(Size client)
        {
            var mode = SizeToContent;
            bool byWidth = mode is SizeToContent.Width or SizeToContent.WidthAndHeight, byHeight = mode is SizeToContent.Height or SizeToContent.WidthAndHeight;
            double width = double.IsNaN(Width) ? client.Width : Width, height = double.IsNaN(Height) ? client.Height : Height;
            if (byWidth || byHeight)
            {
                Measure(new Size(byWidth ? MaxWidth : width, byHeight ? MaxHeight : height));
                if (byWidth)
                    width = DesiredSize.Width;
                if (byHeight)
                    height = DesiredSize.Height;
            }

            return new Size(Math.Clamp(width, MinWidth, Math.Max(MinWidth, MaxWidth)), Math.Clamp(height, MinHeight, Math.Max(MinHeight, MaxHeight)));
        }

        protected override void OnPropertyChanged(DependencyPropertyChangedEventArgs e)
        {
            base.OnPropertyChanged(e);
            if (e.Property == WidthProperty || e.Property == HeightProperty || e.Property == MinWidthProperty || e.Property == MinHeightProperty || e.Property == MaxWidthProperty || e.Property == MaxHeightProperty)
            {
                if (!_following)
                    _host?.SizeWasSet();
            }
            else if (e.Property == VisibilityProperty && !_changingVisibility)
            {
                if (e.NewValue is Visibility.Visible)
                    Show();
                else if (_host is { IsVisible: true })
                    Hide();
            }
            else if (e.Property == BackgroundProperty || e.Property == FlowDirectionProperty)
                _host?.ApplyLook();
        }

        protected override void OnKeyDown(KeyEventArgs e)
        {
            // Closing with the keys that every program has on a Mac.
            if (OperatingSystem.IsMacOS() && e.Key == Key.W && Keyboard.Modifiers == ModifierKeys.Control)
            {
                e.Handled = true;
                Close();
                return;
            }

            if (e.Key is not (Key.Enter or Key.Escape) || Buttons(this).FirstOrDefault(button => button is { IsEnabled: true, IsVisible: true } && (e.Key == Key.Enter ? button.IsDefault : button.IsCancel)) is not { } pressed)
                return;
            e.Handled = true;
            pressed.Press();

            static IEnumerable<Button> Buttons(Visual visual)
            {
                if (visual is Button button)
                    yield return button;
                for (int i = 0; i < visual.VisualChildrenCountCore; i++)
                    foreach (var inside in Buttons(visual.GetVisualChildCore(i)))
                        yield return inside;
            }
        }

        private protected override bool HitTestCore(Point point) => Background is not null && new Rect(RenderSize).Contains(point);
    }

    public sealed class WindowCollection(IEnumerable<Window> windows) : IEnumerable<Window>
    {
        private readonly List<Window> _windows = windows.ToList();
        public int Count => _windows.Count;
        public Window this[int index] => _windows[index];
        public IEnumerator<Window> GetEnumerator() => _windows.GetEnumerator();
        Collections.IEnumerator Collections.IEnumerable.GetEnumerator() => GetEnumerator();
    }

    // The app

    public enum ShutdownMode { OnLastWindowClose, OnMainWindowClose, OnExplicitShutdown }
    public enum ReasonSessionEnding { Logoff, Shutdown }
    public delegate void StartupEventHandler(object sender, StartupEventArgs e);
    public delegate void ExitEventHandler(object sender, ExitEventArgs e);
    public sealed class StartupEventArgs(string[] args) : EventArgs { public string[] Args { get; } = args; }
    public sealed class ExitEventArgs(int code) : EventArgs { public int ApplicationExitCode { get; set; } = code; }
    public sealed class SessionEndingCancelEventArgs(ReasonSessionEnding reason) : CancelEventArgs { public ReasonSessionEnding ReasonSessionEnding { get; } = reason; }

    public class Application : DispatcherObject
    {
        internal static List<Window> OpenWindows { get; } = [];
        internal static event Action? ResourcesChanged;

        private ResourceDictionary _resources = [];
        private bool _isShuttingDown, _isRunning;
        private int _exitCode;

        public Application()
        {
            Current = this;
            _resources.Changed += RaiseResourcesChanged;
        }

#nullable disable annotations // as in WPF
        public static Application Current { get; private set; }
#nullable restore annotations
        public ShutdownMode ShutdownMode { get; set; }
        public Window? MainWindow { get; set; }
        public WindowCollection Windows => new(OpenWindows);
        public event StartupEventHandler? Startup;
        public event ExitEventHandler? Exit;
        public event EventHandler<DispatcherUnhandledExceptionEventArgs>? DispatcherUnhandledException;

        internal static Window? ActiveWindow => OpenWindows.Find(window => window.IsActive);
        internal static UIElement? ActiveElement => Mouse.DirectlyOver ?? ActiveWindow ?? OpenWindows.Find(window => window.IsVisible);

        public ResourceDictionary Resources
        {
            get => _resources;
            set
            {
                _resources.Changed -= RaiseResourcesChanged;
                _resources = value;
                _resources.Changed += RaiseResourcesChanged;
                RaiseResourcesChanged();
            }
        }

        /// <summary>Also when the look of the system changed.</summary>
        internal static void RaiseResourcesChanged()
        {
            foreach (var window in OpenWindows.ToArray())
                window.RefreshResources();
            ResourcesChanged?.Invoke();
        }

        internal static object? FindOwn(object key) => Current is not null && Current._resources.TryFind(key, out var value) ? value : null;
        internal static object? FindShared(object key) => FindOwn(key) ?? (SystemLook.Resources.TryFind(key, out var value) ? value : null);
        public object? TryFindResource(object key) => FindShared(key);
        public object FindResource(object key) => FindShared(key) ?? throw new KeyNotFoundException($"There is no resource '{key}'.");
        public static Resources.StreamResourceInfo GetResourceStream(Uri uri) => new(Media.Imaging.PictureReader.Open(uri));
        public static void LoadComponent(object component, Uri uri) { }

        public int Run() => Run(Environment.GetCommandLineArgs().Skip(1).ToArray());

        public int Run(string[] args)
        {
            HostApp.Start();
            Avalonia.Threading.Dispatcher.UIThread.UnhandledException += (_, e) =>
            {
                var ours = new DispatcherUnhandledExceptionEventArgs(e.Exception);
                DispatcherUnhandledException?.Invoke(this, ours);
                e.Handled = ours.Handled;
            };
            _isRunning = true;
            Dispatcher.BeginInvoke(() =>
            {
                Startup?.Invoke(this, new StartupEventArgs(args));
                OnStartup(new StartupEventArgs(args));
            });
            Dispatcher.Run();
            return _exitCode;
        }

        protected virtual void OnStartup(StartupEventArgs e) { }
        protected virtual void OnExit(ExitEventArgs e) => Exit?.Invoke(this, e);
        protected virtual void OnSessionEnding(SessionEndingCancelEventArgs e) { }
        internal void SessionEnds() => OnSessionEnding(new SessionEndingCancelEventArgs(ReasonSessionEnding.Logoff));

        public void Shutdown(int exitCode = 0)
        {
            if (_isShuttingDown)
                return;
            _isShuttingDown = true;
            Dispatcher.BeginInvoke(() =>
            {
                foreach (var window in OpenWindows.ToArray())
                    window.Close();
                var e = new ExitEventArgs(exitCode);
                OnExit(e);
                _exitCode = e.ApplicationExitCode;
                Dispatcher.InvokeShutdown();
            });
        }

        internal void WindowWasClosed()
        {
            if (_isRunning && ShutdownMode == ShutdownMode.OnLastWindowClose && OpenWindows.Count == 0)
                Shutdown();
        }
    }

    // Settings of the system

    public static class SystemParameters
    {
        private static Monitor Primary => SystemDesktop.Current.Monitors.First(monitor => monitor.IsPrimary);

        /// <summary>False when the user turned animations off for the whole system.</summary>
        public static bool ClientAreaAnimation => !SystemDesktop.Current.ReducesMotion;
        public static int WheelScrollLines => 3;
        public static double MinimumHorizontalDragDistance => 4;
        public static double MinimumVerticalDragDistance => 4;

        public static Rect WorkArea
        {
            get
            {
                var (area, scale) = (Primary.WorkingArea, Primary.Scale);
                return new Rect(area.X / scale, area.Y / scale, area.Width / scale, area.Height / scale);
            }
        }

        public static double PrimaryScreenWidth => Primary.Bounds.Width / Primary.Scale;
        public static double PrimaryScreenHeight => Primary.Bounds.Height / Primary.Scale;
    }

    public static class SystemCommands
    {
        public static RoutedCommand MinimizeWindowCommand { get; } = new("MinimizeWindow");
        public static RoutedCommand MaximizeWindowCommand { get; } = new("MaximizeWindow");
        public static RoutedCommand RestoreWindowCommand { get; } = new("RestoreWindow");
        public static RoutedCommand CloseWindowCommand { get; } = new("CloseWindow");
        public static void MinimizeWindow(Window window) => window.WindowState = WindowState.Minimized;
        public static void MaximizeWindow(Window window) => window.WindowState = WindowState.Maximized;
        public static void RestoreWindow(Window window) => window.WindowState = WindowState.Normal;
        public static void CloseWindow(Window window) => window.Close();
    }

    public enum ResourceDictionaryLocation { None, SourceAssembly, ExternalAssembly }

    [AttributeUsage(AttributeTargets.Assembly)]
    public sealed class ThemeInfoAttribute(ResourceDictionaryLocation themes, ResourceDictionaryLocation generic) : Attribute
    {
        public ResourceDictionaryLocation ThemeDictionaryLocation { get; } = themes;
        public ResourceDictionaryLocation GenericDictionaryLocation { get; } = generic;
    }

    public abstract class PresentationSource
    {
        public HwndTarget? CompositionTarget { get; private protected init; }
        public static PresentationSource? FromVisual(Visual visual) => (visual.Surface as WindowSurface)?.Source;
    }
}

namespace System.Windows.Resources
{
    public sealed class StreamResourceInfo(IO.Stream stream) { public IO.Stream Stream { get; } = stream; }
}

namespace System.Windows.Shell
{
    /// <summary>Which part of a window without a frame moves it, and how wide its edges are.</summary>
    public sealed class WindowChrome : Freezable
    {
        private static readonly DependencyProperty WindowChromeProperty = DependencyProperty.RegisterAttached("WindowChrome", typeof(WindowChrome), typeof(WindowChrome));
        public static readonly DependencyProperty IsHitTestVisibleInChromeProperty = DependencyProperty.RegisterAttached("IsHitTestVisibleInChrome", typeof(bool), typeof(WindowChrome), new FrameworkPropertyMetadata(false, FrameworkPropertyMetadataOptions.Inherits));
        public double CaptionHeight { get; set; }
        public Thickness ResizeBorderThickness { get; set; }
        public CornerRadius CornerRadius { get; set; }
        public Thickness GlassFrameThickness { get; set; }
        public bool UseAeroCaptionButtons { get; set; }
        public static void SetWindowChrome(Window window, WindowChrome? chrome) => window.SetValue(WindowChromeProperty, chrome);
        public static WindowChrome? GetWindowChrome(Window window) => (WindowChrome?)window.GetValue(WindowChromeProperty);
        public static void SetIsHitTestVisibleInChrome(DependencyObject element, bool value) => element.SetValue(IsHitTestVisibleInChromeProperty, value);
        public static bool GetIsHitTestVisibleInChrome(DependencyObject element) => (bool)element.GetValue(IsHitTestVisibleInChromeProperty)!;
    }
}

namespace System.Windows.Interop
{
    public delegate nint HwndSourceHook(nint hwnd, int msg, nint wParam, nint lParam, ref bool handled);

    public sealed class HwndTarget
    {
        internal HwndTarget(WindowHost host) => _host = host;
        private readonly WindowHost _host;
        public Matrix TransformToDevice => new(_host.Scale, 0, 0, _host.Scale, 0, 0);
        public Matrix TransformFromDevice => new(1 / _host.Scale, 0, 0, 1 / _host.Scale, 0, 0);
    }

    /// <summary>The window of the system behind a <see cref="Window"/>.</summary>
    public sealed class HwndSource : PresentationSource
    {
        internal HwndSource(WindowHost host)
        {
            Handle = host.Handle;
            CompositionTarget = new HwndTarget(host);
        }

        public nint Handle { get; }
        public event HwndDpiChangedEventHandler? DpiChanged;
        internal void RaiseDpiChanged(DpiScale before, DpiScale now) => DpiChanged?.Invoke(this, new HwndDpiChangedEventArgs(before, now));
        public static HwndSource? FromHwnd(nint handle) => FromWindow(Application.OpenWindows.Find(window => window.Host?.Handle == handle));
        internal static HwndSource? FromWindow(Window? window) => window?.Host?.Surface.Source;
    }

    public sealed class WindowInteropHelper(Window window)
    {
        public nint Handle => window.Host?.Handle ?? 0;
        public nint Owner { get => window.OwnerHandle; set => window.OwnerHandle = value; }
        public nint EnsureHandle() => window.EnsureHandle();
    }
}
