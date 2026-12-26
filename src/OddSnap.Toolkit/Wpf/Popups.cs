using System.Windows.Controls.Primitives;
using System.Windows.Input;
using System.Windows.Markup;
using System.Windows.Media;
using System.Windows.Threading;

namespace System.Windows.Controls.Primitives
{
    public enum PlacementMode { Absolute, Relative, Bottom, Center, Right, AbsolutePoint, RelativePoint, Mouse, MousePoint, Left, Top, Custom }

    /// <summary>Something that opens over the window and can be larger than it.</summary>
    [ContentProperty(nameof(Child))]
    public sealed class Popup : FrameworkElement
    {
        public static readonly DependencyProperty IsOpenProperty = DependencyProperty.Register("IsOpen", typeof(bool), typeof(Popup), new FrameworkPropertyMetadata(false, FrameworkPropertyMetadataOptions.BindsTwoWayByDefault, (d, e) => ((Popup)d).OpenChanged((bool)e.NewValue!))),
            PlacementTargetProperty = DependencyProperty.Register("PlacementTarget", typeof(UIElement), typeof(Popup)), PlacementProperty = DependencyProperty.Register("Placement", typeof(PlacementMode), typeof(Popup), new PropertyMetadata(PlacementMode.Bottom)),
            HorizontalOffsetProperty = DependencyProperty.Register("HorizontalOffset", typeof(double), typeof(Popup)), VerticalOffsetProperty = DependencyProperty.Register("VerticalOffset", typeof(double), typeof(Popup)), StaysOpenProperty = DependencyProperty.Register("StaysOpen", typeof(bool), typeof(Popup), new PropertyMetadata(true));

        private readonly PopupRoot _root = new();
        private PopupSurface? _surface;
        private UIElement? _child;

        public Popup()
        {
            _root.RouteTo = this;
            AddLogicalChild(_root);
            IsVisibleChanged += (_, _) =>
            {
                if (!IsVisible && VisualParent is not null)
                    IsOpen = false;
            };
        }

        public event EventHandler? Opened, Closed;
        public bool IsOpen { get => (bool)GetValue(IsOpenProperty)!; set => SetValue(IsOpenProperty, value); }
        public UIElement? PlacementTarget { get => (UIElement?)GetValue(PlacementTargetProperty); set => SetValue(PlacementTargetProperty, value); }
        public PlacementMode Placement { get => (PlacementMode)GetValue(PlacementProperty)!; set => SetValue(PlacementProperty, value); }
        public double HorizontalOffset { get => (double)GetValue(HorizontalOffsetProperty)!; set => SetValue(HorizontalOffsetProperty, value); }
        public double VerticalOffset { get => (double)GetValue(VerticalOffsetProperty)!; set => SetValue(VerticalOffsetProperty, value); }

        /// <summary>False closes it on a click beside it.</summary>
        public bool StaysOpen { get => (bool)GetValue(StaysOpenProperty)!; set => SetValue(StaysOpenProperty, value); }
        public bool AllowsTransparency { get; set; } = true;

        public UIElement? Child
        {
            get => _child;
            set => _root.Child = _child = value;
        }

        /// <summary>What it is placed at, when that isn't what it is part of.</summary>
        internal UIElement Target => PlacementTarget ?? VisualParent as UIElement ?? throw new InvalidOperationException("The popup isn't part of a window.");

        private void OpenChanged(bool open)
        {
            if (!open)
            {
                var surface = _surface;
                _surface = null;
                surface?.Close();
                Closed?.Invoke(this, EventArgs.Empty);
                return;
            }

            if (Target.Surface is null)
            {
                IsOpen = false;
                return;
            }

            if (VisualParent is null)
                InheritFromElement(Target as FrameworkElement);
            _surface = new PopupSurface(_root, this);
            _surface.Open();
            Opened?.Invoke(this, EventArgs.Empty);
        }

        /// <summary>It was closed by a click somewhere else, or with its window.</summary>
        internal void WasClosed()
        {
            if (_surface is not null)
                IsOpen = false;
        }

        protected override Size MeasureOverride(Size availableSize) => default;
    }

    /// <summary>The top of what is in a popup. Its events go on to the popup.</summary>
    internal sealed class PopupRoot : Decorator
    {
        public UIElement? RouteTo { get; set; }
        internal override UIElement? RouteParent => RouteTo;
    }
}

namespace System.Windows.Controls
{
    /// <summary>Commands in a list, for a menu and for the ones inside it.</summary>
    public abstract class MenuBase : HeaderedItemsControl
    {
        private DispatcherTimer? _delay;
        internal MenuItem? Current { get; private set; }

        protected override bool IsItemItsOwnContainerOverride(object item) => item is MenuItem or Separator;
        protected override FrameworkElement GetContainerForItemOverride() => new MenuItem();

        private protected override void Prepare(FrameworkElement container, object item)
        {
            if (container != item && container is MenuItem made)
                made.Header = item;
        }

        internal void Point(MenuItem? item, bool fromKeyboard = false)
        {
            if (Current == item)
                return;
            var before = Current;
            Current = item;
            if (before is not null)
                before.IsHighlighted = false;
            if (item is not null)
                item.IsHighlighted = true;
            _delay?.Stop();
            if (fromKeyboard)
            {
                if (before is not null)
                    before.IsSubmenuOpen = false;
                return;
            }

            // A list inside opens after a moment, so that passing over it doesn't.
            _delay ??= new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(180) };
            _delay.Stop();
            _delay = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(180) };
            _delay.Tick += (timer, _) =>
            {
                ((DispatcherTimer)timer!).Stop();
                foreach (var other in Containers.OfType<MenuItem>().Where(other => other != Current))
                    other.IsSubmenuOpen = false;
                if (Current is { HasItems: true, IsEnabled: true } current)
                    current.IsSubmenuOpen = true;
            };
            _delay.Start();
        }

        /// <summary>The keys while this is the innermost open menu.</summary>
        internal void KeyPressed(KeyEventArgs e)
        {
            if (Current is { IsSubmenuOpen: true, Current: not null } inner)
            {
                inner.KeyPressed(e);
                return;
            }

            int index = Current is null ? -1 : Containers.ToList().IndexOf(Current);
            switch (AsRead(e.Key))
            {
                case Key.Down: Point((index < 0 ? Next(-1, 1, true) : Next(index, 1, true)) as MenuItem, true); break;
                case Key.Up: Point((index < 0 ? Next(0, -1, true) : Next(index, -1, true)) as MenuItem, true); break;
                case Key.Home: Point(Next(-1, 1, true) as MenuItem, true); break;
                case Key.End: Point(Next(0, -1, true) as MenuItem, true); break;
                case Key.Right or Key.Enter or Key.Space when Current is { HasItems: true, IsEnabled: true } opens:
                    opens.IsSubmenuOpen = true;
                    opens.Point(opens.Next(-1, 1, true) as MenuItem, true);
                    break;
                case Key.Enter or Key.Space when Current is { IsEnabled: true } chosen: chosen.Choose(); break;
                case Key.Left when this is MenuItem self: self.IsSubmenuOpen = false; self.Point(null, true); break;
                case Key.Escape when this is MenuItem self: self.IsSubmenuOpen = false; self.Point(null, true); break;
                case Key.Escape: ((ContextMenu)this).IsOpen = false; break;
                default: return;
            }

            e.Handled = true;
        }

        internal void CloseInside()
        {
            _delay?.Stop();
            Point(null, true);
            foreach (var item in Containers.OfType<MenuItem>())
                item.IsSubmenuOpen = false;
        }
    }

    public class ContextMenu : MenuBase
    {
        public static readonly RoutedEvent OpenedEvent = EventManager.RegisterRoutedEvent("Opened", RoutingStrategy.Bubble, typeof(ContextMenu)), ClosedEvent = EventManager.RegisterRoutedEvent("Closed", RoutingStrategy.Bubble, typeof(ContextMenu));
        public static readonly DependencyProperty IsOpenProperty = DependencyProperty.Register("IsOpen", typeof(bool), typeof(ContextMenu), new PropertyMetadata(false, (d, e) => ((ContextMenu)d).OpenChanged((bool)e.NewValue!)));

        private Popup? _popup;
        private IInputElement? _focusedBefore;

        public event RoutedEventHandler Opened { add => AddHandler(OpenedEvent, value); remove => RemoveHandler(OpenedEvent, value); }
        public event RoutedEventHandler Closed { add => AddHandler(ClosedEvent, value); remove => RemoveHandler(ClosedEvent, value); }
        public bool IsOpen { get => (bool)GetValue(IsOpenProperty)!; set => SetValue(IsOpenProperty, value); }
        public UIElement? PlacementTarget { get; set; }
        public PlacementMode Placement { get; set; } = PlacementMode.MousePoint;
        public double HorizontalOffset { get; set; }
        public double VerticalOffset { get; set; }
        public bool StaysOpen { get; set; }

        private void OpenChanged(bool open)
        {
            if (open)
            {
                if (_popup is null)
                {
                    _popup = new Popup { Child = this };
                    _popup.Closed += (_, _) => IsOpen = false;
                }

                (_popup.PlacementTarget, _popup.Placement, _popup.HorizontalOffset, _popup.VerticalOffset, _popup.StaysOpen) = (PlacementTarget ?? Application.ActiveElement, Placement, HorizontalOffset, VerticalOffset, StaysOpen);
                _focusedBefore = Keyboard.FocusedElement;
                _popup.IsOpen = true;
                if (!_popup.IsOpen)
                    return;
                RaiseEvent(new RoutedEventArgs(OpenedEvent));
                Focus();
                return;
            }

            CloseInside();
            _popup!.IsOpen = false;
            if (IsKeyboardFocusWithin)
                Keyboard.Focus(_focusedBefore);
            _focusedBefore = null;
            RaiseEvent(new RoutedEventArgs(ClosedEvent));
        }

        protected override void OnKeyDown(KeyEventArgs e) => KeyPressed(e);
        protected override void OnMouseLeave(MouseEventArgs e)
        {
            if (Current is { IsSubmenuOpen: false })
                Point(null);
        }

        /// <summary>After a right click, or the key for it.</summary>
        internal static bool OpenFor(UIElement? element)
        {
            for (; element is not null; element = element.RouteParent)
            {
                if (element is not FrameworkElement { IsEnabled: true } owner)
                    continue;
                var e = new ContextMenuEventArgs { RoutedEvent = ContextMenuOpeningEvent };
                if ((owner.ContextMenu ?? owner.DefaultContextMenu) is not { } menu)
                    continue;
                owner.RaiseEvent(e);
                if (e.Handled)
                    return true;
                (menu.PlacementTarget, menu.Placement) = (owner, PlacementMode.MousePoint);
                menu.IsOpen = true;
                return true;
            }

            return false;
        }
    }

    /// <summary>The template has a Popup named PART_Popup for the items inside it.</summary>
    public class MenuItem : MenuBase
    {
        private static DependencyProperty Property<T>(string name, T value, PropertyChangedCallback? changed = null) => DependencyProperty.Register(name, typeof(T), typeof(MenuItem), new FrameworkPropertyMetadata(value, FrameworkPropertyMetadataOptions.AffectsMeasure, changed));
        public static readonly DependencyProperty IconProperty = Property<object?>("Icon", null, (d, e) =>
            {
                ((MenuItem)d).RemoveLogicalChild(e.OldValue);
                ((MenuItem)d).AddLogicalChild(e.NewValue);
            }),
            InputGestureTextProperty = Property("InputGestureText", ""), IsCheckableProperty = Property("IsCheckable", false), IsHighlightedProperty = Property("IsHighlighted", false),
            IsCheckedProperty = Property("IsChecked", false, (d, e) => ((MenuItem)d).RaiseEvent(new RoutedEventArgs((bool)e.NewValue! ? CheckedEvent! : UncheckedEvent!))),
            HasItemsProperty = Property("HasItems", false), IsSubmenuOpenProperty = Property("IsSubmenuOpen", false, (d, e) => ((MenuItem)d).SubmenuChanged((bool)e.NewValue!));
        public static readonly RoutedEvent ClickEvent = EventManager.RegisterRoutedEvent("Click", RoutingStrategy.Bubble, typeof(MenuItem)), CheckedEvent = EventManager.RegisterRoutedEvent("Checked", RoutingStrategy.Bubble, typeof(MenuItem)),
            UncheckedEvent = EventManager.RegisterRoutedEvent("Unchecked", RoutingStrategy.Bubble, typeof(MenuItem)), SubmenuOpenedEvent = EventManager.RegisterRoutedEvent("SubmenuOpened", RoutingStrategy.Bubble, typeof(MenuItem));

        public event RoutedEventHandler Click { add => AddHandler(ClickEvent, value); remove => RemoveHandler(ClickEvent, value); }
        public event RoutedEventHandler Checked { add => AddHandler(CheckedEvent, value); remove => RemoveHandler(CheckedEvent, value); }
        public event RoutedEventHandler Unchecked { add => AddHandler(UncheckedEvent, value); remove => RemoveHandler(UncheckedEvent, value); }
        public event RoutedEventHandler SubmenuOpened { add => AddHandler(SubmenuOpenedEvent, value); remove => RemoveHandler(SubmenuOpenedEvent, value); }
        public object? Icon { get => GetValue(IconProperty); set => SetValue(IconProperty, value); }
        public string InputGestureText { get => (string)GetValue(InputGestureTextProperty)!; set => SetValue(InputGestureTextProperty, value); }
        public bool IsCheckable { get => (bool)GetValue(IsCheckableProperty)!; set => SetValue(IsCheckableProperty, value); }
        public bool IsChecked { get => (bool)GetValue(IsCheckedProperty)!; set => SetValue(IsCheckedProperty, value); }
        public bool IsHighlighted { get => (bool)GetValue(IsHighlightedProperty)!; internal set => SetValue(IsHighlightedProperty, value); }
        public bool IsSubmenuOpen { get => (bool)GetValue(IsSubmenuOpenProperty)!; set => SetValue(IsSubmenuOpenProperty, value); }
        public bool StaysOpenOnClick { get; set; }
        public ICommand? Command { get; set; }
        private MenuBase? Menu => Parent as MenuBase;

        internal override void ItemAdded(int index, object item)
        {
            base.ItemAdded(index, item);
            SetValue(HasItemsProperty, true);
        }

        internal override void ItemRemoved(int index, object item)
        {
            base.ItemRemoved(index, item);
            SetValue(HasItemsProperty, Items.Count > 0);
        }

        private void SubmenuChanged(bool open)
        {
            ApplyTemplate();
            if (GetTemplateChild("PART_Popup") is Popup popup)
                popup.IsOpen = open;
            if (open)
                RaiseEvent(new RoutedEventArgs(SubmenuOpenedEvent));
            else
                CloseInside();
        }

        internal void Choose()
        {
            if (IsCheckable)
                IsChecked = !IsChecked;
            // Closed first: what the command opens should not be closed with it.
            if (!StaysOpenOnClick)
            {
                var menu = Menu;
                while (menu is MenuItem item)
                    menu = item.Menu;
                if (menu is ContextMenu context)
                    context.IsOpen = false;
            }

            RaiseEvent(new RoutedEventArgs(ClickEvent));
            Command?.Execute(null);
        }

        private bool IsOwn(RoutedEventArgs e) => e.Source is Visual source && (source == this || IsAncestorOf(source));

        protected override void OnMouseMove(MouseEventArgs e)
        {
            if (IsOwn(e))
                Menu?.Point(this);
            e.Handled = true;
        }

        protected override void OnMouseLeftButtonDown(MouseButtonEventArgs e) => e.Handled = true;

        protected override void OnMouseUp(MouseButtonEventArgs e)
        {
            e.Handled = true;
            if (!IsOwn(e) || e.ChangedButton is not (MouseButton.Left or MouseButton.Right))
                return;
            if (HasItems)
                IsSubmenuOpen = true;
            else
                Choose();
        }
    }

    public class ToolTip : ContentControl
    {
        public static readonly RoutedEvent OpenedEvent = EventManager.RegisterRoutedEvent("Opened", RoutingStrategy.Direct, typeof(ToolTip));

        static ToolTip() => FocusableProperty.OverrideMetadata(typeof(ToolTip), new PropertyMetadata(false));
        public ToolTip() => IsHitTestVisible = false;
        public PlacementMode Placement { get; set; } = PlacementMode.Mouse;
        internal bool WasMade { get; init; }
    }

    public static class ToolTipService
    {
        private static DependencyProperty Property<T>(string name, T value) => DependencyProperty.RegisterAttached(name, typeof(T), typeof(ToolTipService), new PropertyMetadata(value));
        public static readonly DependencyProperty InitialShowDelayProperty = Property("InitialShowDelay", OperatingSystem.IsMacOS() ? 900 : 500), BetweenShowDelayProperty = Property("BetweenShowDelay", 100),
            ShowDurationProperty = Property("ShowDuration", int.MaxValue), ShowOnDisabledProperty = Property("ShowOnDisabled", false), ToolTipProperty = FrameworkElement.ToolTipProperty;

        public static void SetShowOnDisabled(DependencyObject element, bool value) => element.SetValue(ShowOnDisabledProperty, value);
        public static void SetInitialShowDelay(DependencyObject element, int value) => element.SetValue(InitialShowDelayProperty, value);

        private static readonly DispatcherTimer Wait = new();
        private static FrameworkElement? _over;
        private static Popup? _popup;
        private static long _closedAt;

        /// <summary>Whether a tip is open now.</summary>
        internal static bool IsShowing => _popup is { IsOpen: true };

        static ToolTipService() => Wait.Tick += (_, _) =>
        {
            Wait.Stop();
            Open();
        };

        /// <summary>The mouse is over another element.</summary>
        internal static void Over(UIElement? element)
        {
            FrameworkElement? found = null;
            for (; element is not null && found is null; element = element.RouteParent)
                if (element is FrameworkElement { ToolTip: not null } owner && (owner.IsEnabled || (bool)owner.GetValue(ShowOnDisabledProperty)!))
                    found = owner;
            if (found == _over)
                return;
            Close();
            _over = found;
            if (found is null)
                return;
            // Right after another one was shown, the next comes at once.
            bool soon = Environment.TickCount64 - _closedAt < 300;
            Wait.Interval = TimeSpan.FromMilliseconds((int)found.GetValue(soon ? BetweenShowDelayProperty : InitialShowDelayProperty)!);
            Wait.Start();
        }

        internal static void Close()
        {
            Wait.Stop();
            if (_popup is null)
                return;
            _closedAt = Environment.TickCount64;
            _popup.IsOpen = false;
            _popup.Child = null;
            _popup = null;
        }

        private static void Open()
        {
            if (_over is not { ToolTip: { } content, Surface: not null } owner || content is string { Length: 0 })
                return;
            var tip = content as ToolTip ?? new ToolTip { Content = content, WasMade = true };
            _popup = new Popup { PlacementTarget = owner, Placement = PlacementMode.Mouse, Child = tip };
            _popup.IsOpen = true;
            tip.RaiseEvent(new RoutedEventArgs(Controls.ToolTip.OpenedEvent));
        }
    }
}
