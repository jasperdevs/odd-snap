using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Animation;
using SkiaSharp;

namespace System.Windows.Media
{
    public abstract class Visual : DependencyObject
    {
        internal Visual? VisualParent { get; private set; }
        internal Surface? OwnSurface { get; set; }
        internal Vector Offset { get; private protected set; }
        internal Surface? Surface => OwnSurface ?? VisualParent?.Surface;
        internal int Depth => VisualParent is null ? 0 : VisualParent.Depth + 1;

        protected virtual int VisualChildrenCount => 0;
        protected virtual Visual GetVisualChild(int index) => throw new ArgumentOutOfRangeException(nameof(index));
        internal int VisualChildrenCountCore => VisualChildrenCount;
        internal Visual GetVisualChildCore(int index) => GetVisualChild(index);

        protected void AddVisualChild(Visual? child)
        {
            if (child is null)
                return;
            if (child.VisualParent is not null)
                throw new InvalidOperationException($"This {child.GetType().Name} is inside something else already.");
            child.SetVisualParent(this);
        }

        protected void RemoveVisualChild(Visual? child)
        {
            if (child?.VisualParent == this)
                child.SetVisualParent(null);
        }

        private void SetVisualParent(Visual? parent)
        {
            var before = VisualParent;
            VisualParent = parent;
            OnVisualParentChanged(before);
        }

        private protected virtual void OnVisualParentChanged(Visual? before) { }

        /// <summary>From the coordinates of this one to those of its parent.</summary>
        internal virtual Matrix ToParent => new(1, 0, 0, 1, Offset.X, Offset.Y);

        public bool IsAncestorOf(DependencyObject other)
        {
            for (var visual = other as Visual; visual is not null; visual = visual.VisualParent)
                if (visual == this)
                    return true;
            return false;
        }

        public bool IsDescendantOf(DependencyObject other) => other is Visual visual && visual.IsAncestorOf(this);

        public GeneralTransform TransformToAncestor(Visual ancestor)
        {
            var matrix = Matrix.Identity;
            Visual? visual = this;
            for (; visual is not null && visual != ancestor; visual = visual.VisualParent)
                matrix *= visual.ToParent;
            return visual is null ? throw new InvalidOperationException("The element is not inside that one.") : new MatrixTransform(matrix);
        }

        internal Matrix ToRoot
        {
            get
            {
                var matrix = Matrix.Identity;
                for (var visual = this; visual?.VisualParent is not null; visual = visual.VisualParent)
                    matrix *= visual.ToParent;
                return matrix;
            }
        }

        internal Point TransformToDescendantPoint(Visual descendant, Point point)
        {
            var matrix = descendant.ToRoot;
            if (!matrix.HasInverse)
                return default;
            matrix.Invert();
            return matrix.Transform(point);
        }

        /// <summary>In pixels of the whole desktop.</summary>
        public Point PointToScreen(Point point) => (Surface ?? throw new InvalidOperationException("The element is not in a window.")).ToScreen(ToRoot.Transform(point));

        public Point PointFromScreen(Point point)
        {
            var surface = Surface ?? throw new InvalidOperationException("The element is not in a window.");
            return surface.Root.TransformToDescendantPoint(this, surface.FromScreen(point));
        }

        internal abstract void RenderTo(SKCanvas canvas);
    }

    public static class VisualTreeHelper
    {
#nullable disable annotations // as in WPF
        public static DependencyObject GetParent(DependencyObject element) => (element as Visual)?.VisualParent;
#nullable restore annotations
        public static int GetChildrenCount(DependencyObject element) => (element as Visual)?.VisualChildrenCountCore ?? 0;
        public static DependencyObject GetChild(DependencyObject element, int index) => ((Visual)element).GetVisualChildCore(index);
        public static Vector GetOffset(Visual visual) => visual.Offset;

        public static DpiScale GetDpi(Visual visual)
        {
            double scale = visual.Surface?.Scale ?? OddSnap.Toolkit.Desktop.Current.Monitors.OrderByDescending(monitor => monitor.IsPrimary).First().Scale;
            return new DpiScale(scale, scale);
        }
    }

    /// <summary>Something drawn once, for making a picture of it.</summary>
    public sealed class DrawingVisual : Visual
    {
        private SKPicture? _picture;

        public DrawingContext RenderOpen()
        {
            var recorder = new SKPictureRecorder();
            return new DrawingContext(recorder.BeginRecording(new SKRect(-100_000, -100_000, 100_000, 100_000)), () =>
            {
                _picture = recorder.EndRecording();
                recorder.Dispose();
            });
        }

        internal override void RenderTo(SKCanvas canvas)
        {
            if (_picture is not null)
                canvas.DrawPicture(_picture);
        }
    }

    public sealed class VisualBrush(Visual visual) : TileBrush
    {
        private protected override (Rect, Action<DrawingContext>)? Content => visual is UIElement { RenderSize: { Width: > 0, Height: > 0 } size }
            ? (new Rect(size), context => ((UIElement)visual).RenderTo(context.Canvas, inPlace: false)) : null;
    }

    public static class RenderOptions
    {
        public static readonly DependencyProperty BitmapScalingModeProperty = DependencyProperty.RegisterAttached("BitmapScalingMode", typeof(BitmapScalingMode), typeof(RenderOptions),
            new FrameworkPropertyMetadata(BitmapScalingMode.Unspecified, FrameworkPropertyMetadataOptions.Inherits | FrameworkPropertyMetadataOptions.AffectsRender));
        public static readonly DependencyProperty EdgeModeProperty = DependencyProperty.RegisterAttached("EdgeMode", typeof(EdgeMode), typeof(RenderOptions));

        public static void SetBitmapScalingMode(DependencyObject element, BitmapScalingMode mode) => element.SetValue(BitmapScalingModeProperty, mode);
        public static BitmapScalingMode GetBitmapScalingMode(DependencyObject element) => (BitmapScalingMode)element.GetValue(BitmapScalingModeProperty)!;
        public static void SetEdgeMode(DependencyObject element, EdgeMode mode) => element.SetValue(EdgeModeProperty, mode);
    }

    public enum EdgeMode { Unspecified, Aliased }
}

namespace System.Windows.Media.Effects
{
    public abstract class Effect : Freezable
    {
        internal abstract SKImageFilter ToFilter();
    }

    public sealed class DropShadowEffect : Effect
    {
        public double BlurRadius { get; set; } = 5;
        public double ShadowDepth { get; set; } = 5;
        public double Direction { get; set; } = 315;
        public double Opacity { get; set; } = 1;
        public Color Color { get; set; } = Colors.Black;

        internal override SKImageFilter ToFilter()
        {
            var (sin, cos) = Math.SinCos(Direction * Math.PI / 180);
            return SKImageFilter.CreateDropShadow((float)(ShadowDepth * cos), (float)(-ShadowDepth * sin), (float)BlurRadius / 3, (float)BlurRadius / 3, new SKColor(Color.R, Color.G, Color.B, (byte)(Color.A * Opacity)));
        }
    }
}

namespace System.Windows
{
    public class UIElement : Visual, IInputElement
    {
        private static DependencyProperty Property<T>(string name, T value, FrameworkPropertyMetadataOptions options = 0, PropertyChangedCallback? changed = null) =>
            DependencyProperty.Register(name, typeof(T), typeof(UIElement), new FrameworkPropertyMetadata(value, options, changed));

        public static readonly DependencyProperty VisibilityProperty = Property("Visibility", Visibility.Visible, 0, (d, e) => ((UIElement)d).VisibilityChanged((Visibility)e.OldValue!, (Visibility)e.NewValue!));
        public static readonly DependencyProperty OpacityProperty = Property("Opacity", 1.0, 0, Redrawn);
        public static readonly DependencyProperty OpacityMaskProperty = Property<Brush?>("OpacityMask", null, 0, Redrawn);
        public static readonly DependencyProperty RenderTransformProperty = Property<Transform?>("RenderTransform", null, 0, Redrawn);
        public static readonly DependencyProperty RenderTransformOriginProperty = Property("RenderTransformOrigin", default(Point), 0, Redrawn);
        public static readonly DependencyProperty ClipProperty = Property<Geometry?>("Clip", null, 0, Redrawn);
        public static readonly DependencyProperty ClipToBoundsProperty = Property("ClipToBounds", false, 0, Redrawn);
        public static readonly DependencyProperty EffectProperty = Property<Media.Effects.Effect?>("Effect", null, 0, Redrawn);
        public static readonly DependencyProperty SnapsToDevicePixelsProperty = Property("SnapsToDevicePixels", false, FrameworkPropertyMetadataOptions.Inherits);
        public static readonly DependencyProperty IsHitTestVisibleProperty = Property("IsHitTestVisible", true);
        public static readonly DependencyProperty FocusableProperty = Property("Focusable", false);
        public static readonly DependencyProperty AllowDropProperty = Property("AllowDrop", false, FrameworkPropertyMetadataOptions.Inherits);
        public static readonly DependencyProperty IsMouseOverProperty = Property("IsMouseOver", false);
        public static readonly DependencyProperty IsKeyboardFocusedProperty = Property("IsKeyboardFocused", false);
        public static readonly DependencyProperty IsKeyboardFocusWithinProperty = Property("IsKeyboardFocusWithin", false);

        /// <summary>Off for everything inside something that is off.</summary>
        public static readonly DependencyProperty IsEnabledProperty = DependencyProperty.Register("IsEnabled", typeof(bool), typeof(UIElement), new FrameworkPropertyMetadata(true, 0, (d, _) => ((UIElement)d).EnabledChanged()));
        internal static readonly DependencyProperty IsEnabledNowProperty = DependencyProperty.Register("IsEnabledNow", typeof(bool), typeof(UIElement), new PropertyMetadata(true));

        private static void Redrawn(DependencyObject d, DependencyPropertyChangedEventArgs e)
        {
            var element = (UIElement)d;
            if (e.OldValue is Freezable before)
                before.Changed -= element.PartChanged;
            if (e.NewValue is Freezable { IsFrozen: false } now)
                now.Changed += element.PartChanged;
            element.Surface?.Redraw();
        }

        private void PartChanged(object? sender, EventArgs e) => Surface?.Redraw();

        // Events

        private static RoutedEvent Event(string name, RoutingStrategy strategy) => EventManager.RegisterRoutedEvent(name, strategy, typeof(UIElement));

        public static readonly RoutedEvent PreviewMouseDownEvent = Event("PreviewMouseDown", RoutingStrategy.Tunnel), MouseDownEvent = Event("MouseDown", RoutingStrategy.Bubble),
            PreviewMouseUpEvent = Event("PreviewMouseUp", RoutingStrategy.Tunnel), MouseUpEvent = Event("MouseUp", RoutingStrategy.Bubble),
            PreviewMouseMoveEvent = Event("PreviewMouseMove", RoutingStrategy.Tunnel), MouseMoveEvent = Event("MouseMove", RoutingStrategy.Bubble),
            PreviewMouseWheelEvent = Event("PreviewMouseWheel", RoutingStrategy.Tunnel), MouseWheelEvent = Event("MouseWheel", RoutingStrategy.Bubble),
            MouseEnterEvent = Event("MouseEnter", RoutingStrategy.Direct), MouseLeaveEvent = Event("MouseLeave", RoutingStrategy.Direct), LostMouseCaptureEvent = Event("LostMouseCapture", RoutingStrategy.Bubble),
            MouseLeftButtonDownEvent = Event("MouseLeftButtonDown", RoutingStrategy.Direct), MouseLeftButtonUpEvent = Event("MouseLeftButtonUp", RoutingStrategy.Direct),
            PreviewMouseLeftButtonDownEvent = Event("PreviewMouseLeftButtonDown", RoutingStrategy.Direct), PreviewMouseLeftButtonUpEvent = Event("PreviewMouseLeftButtonUp", RoutingStrategy.Direct),
            MouseRightButtonDownEvent = Event("MouseRightButtonDown", RoutingStrategy.Direct), MouseRightButtonUpEvent = Event("MouseRightButtonUp", RoutingStrategy.Direct),
            PreviewKeyDownEvent = Event("PreviewKeyDown", RoutingStrategy.Tunnel), KeyDownEvent = Event("KeyDown", RoutingStrategy.Bubble),
            PreviewKeyUpEvent = Event("PreviewKeyUp", RoutingStrategy.Tunnel), KeyUpEvent = Event("KeyUp", RoutingStrategy.Bubble),
            PreviewTextInputEvent = Event("PreviewTextInput", RoutingStrategy.Tunnel), TextInputEvent = Event("TextInput", RoutingStrategy.Bubble),
            GotKeyboardFocusEvent = Event("GotKeyboardFocus", RoutingStrategy.Bubble), LostKeyboardFocusEvent = Event("LostKeyboardFocus", RoutingStrategy.Bubble),
            GotFocusEvent = Event("GotFocus", RoutingStrategy.Bubble), LostFocusEvent = Event("LostFocus", RoutingStrategy.Bubble),
            DragEnterEvent = Event("DragEnter", RoutingStrategy.Bubble), DragOverEvent = Event("DragOver", RoutingStrategy.Bubble), DragLeaveEvent = Event("DragLeave", RoutingStrategy.Bubble),
            DropEvent = Event("Drop", RoutingStrategy.Bubble), GiveFeedbackEvent = Event("GiveFeedback", RoutingStrategy.Bubble);

        public event MouseButtonEventHandler PreviewMouseDown { add => AddHandler(PreviewMouseDownEvent, value); remove => RemoveHandler(PreviewMouseDownEvent, value); }
        public event MouseButtonEventHandler MouseDown { add => AddHandler(MouseDownEvent, value); remove => RemoveHandler(MouseDownEvent, value); }
        public event MouseButtonEventHandler PreviewMouseUp { add => AddHandler(PreviewMouseUpEvent, value); remove => RemoveHandler(PreviewMouseUpEvent, value); }
        public event MouseButtonEventHandler MouseUp { add => AddHandler(MouseUpEvent, value); remove => RemoveHandler(MouseUpEvent, value); }
        public event MouseEventHandler PreviewMouseMove { add => AddHandler(PreviewMouseMoveEvent, value); remove => RemoveHandler(PreviewMouseMoveEvent, value); }
        public event MouseEventHandler MouseMove { add => AddHandler(MouseMoveEvent, value); remove => RemoveHandler(MouseMoveEvent, value); }
        public event MouseWheelEventHandler PreviewMouseWheel { add => AddHandler(PreviewMouseWheelEvent, value); remove => RemoveHandler(PreviewMouseWheelEvent, value); }
        public event MouseWheelEventHandler MouseWheel { add => AddHandler(MouseWheelEvent, value); remove => RemoveHandler(MouseWheelEvent, value); }
        public event MouseEventHandler MouseEnter { add => AddHandler(MouseEnterEvent, value); remove => RemoveHandler(MouseEnterEvent, value); }
        public event MouseEventHandler MouseLeave { add => AddHandler(MouseLeaveEvent, value); remove => RemoveHandler(MouseLeaveEvent, value); }
        public event MouseEventHandler LostMouseCapture { add => AddHandler(LostMouseCaptureEvent, value); remove => RemoveHandler(LostMouseCaptureEvent, value); }
        public event MouseButtonEventHandler MouseLeftButtonDown { add => AddHandler(MouseLeftButtonDownEvent, value); remove => RemoveHandler(MouseLeftButtonDownEvent, value); }
        public event MouseButtonEventHandler MouseLeftButtonUp { add => AddHandler(MouseLeftButtonUpEvent, value); remove => RemoveHandler(MouseLeftButtonUpEvent, value); }
        public event MouseButtonEventHandler PreviewMouseLeftButtonDown { add => AddHandler(PreviewMouseLeftButtonDownEvent, value); remove => RemoveHandler(PreviewMouseLeftButtonDownEvent, value); }
        public event MouseButtonEventHandler PreviewMouseLeftButtonUp { add => AddHandler(PreviewMouseLeftButtonUpEvent, value); remove => RemoveHandler(PreviewMouseLeftButtonUpEvent, value); }
        public event MouseButtonEventHandler MouseRightButtonDown { add => AddHandler(MouseRightButtonDownEvent, value); remove => RemoveHandler(MouseRightButtonDownEvent, value); }
        public event MouseButtonEventHandler MouseRightButtonUp { add => AddHandler(MouseRightButtonUpEvent, value); remove => RemoveHandler(MouseRightButtonUpEvent, value); }
        public event KeyEventHandler PreviewKeyDown { add => AddHandler(PreviewKeyDownEvent, value); remove => RemoveHandler(PreviewKeyDownEvent, value); }
        public event KeyEventHandler KeyDown { add => AddHandler(KeyDownEvent, value); remove => RemoveHandler(KeyDownEvent, value); }
        public event KeyEventHandler PreviewKeyUp { add => AddHandler(PreviewKeyUpEvent, value); remove => RemoveHandler(PreviewKeyUpEvent, value); }
        public event KeyEventHandler KeyUp { add => AddHandler(KeyUpEvent, value); remove => RemoveHandler(KeyUpEvent, value); }
        public event TextCompositionEventHandler PreviewTextInput { add => AddHandler(PreviewTextInputEvent, value); remove => RemoveHandler(PreviewTextInputEvent, value); }
        public event TextCompositionEventHandler TextInput { add => AddHandler(TextInputEvent, value); remove => RemoveHandler(TextInputEvent, value); }
        public event KeyboardFocusChangedEventHandler GotKeyboardFocus { add => AddHandler(GotKeyboardFocusEvent, value); remove => RemoveHandler(GotKeyboardFocusEvent, value); }
        public event KeyboardFocusChangedEventHandler LostKeyboardFocus { add => AddHandler(LostKeyboardFocusEvent, value); remove => RemoveHandler(LostKeyboardFocusEvent, value); }
        public event RoutedEventHandler GotFocus { add => AddHandler(GotFocusEvent, value); remove => RemoveHandler(GotFocusEvent, value); }
        public event RoutedEventHandler LostFocus { add => AddHandler(LostFocusEvent, value); remove => RemoveHandler(LostFocusEvent, value); }
        public event DragEventHandler DragEnter { add => AddHandler(DragEnterEvent, value); remove => RemoveHandler(DragEnterEvent, value); }
        public event DragEventHandler DragOver { add => AddHandler(DragOverEvent, value); remove => RemoveHandler(DragOverEvent, value); }
        public event DragEventHandler DragLeave { add => AddHandler(DragLeaveEvent, value); remove => RemoveHandler(DragLeaveEvent, value); }
        public event DragEventHandler Drop { add => AddHandler(DropEvent, value); remove => RemoveHandler(DropEvent, value); }
        public event GiveFeedbackEventHandler GiveFeedback { add => AddHandler(GiveFeedbackEvent, value); remove => RemoveHandler(GiveFeedbackEvent, value); }
        public event DependencyPropertyChangedEventHandler? IsVisibleChanged, IsEnabledChanged;

        private Dictionary<RoutedEvent, Delegate>? _handlers;
        private CommandBindingCollection? _commands;

        public CommandBindingCollection CommandBindings => _commands ??= [];
        public void AddHandler(RoutedEvent routedEvent, Delegate handler) => (_handlers ??= [])[routedEvent] = Delegate.Combine(_handlers.GetValueOrDefault(routedEvent), handler);

        public void RemoveHandler(RoutedEvent routedEvent, Delegate handler)
        {
            if (_handlers is null || !_handlers.TryGetValue(routedEvent, out var handlers))
                return;
            if (Delegate.Remove(handlers, handler) is { } rest)
                _handlers[routedEvent] = rest;
            else
                _handlers.Remove(routedEvent);
        }

        /// <summary>Where events go after this element. A list that is open passes them on to what opened it.</summary>
        internal virtual UIElement? RouteParent => VisualParent as UIElement;

        public void RaiseEvent(RoutedEventArgs e)
        {
            e.OriginalSource ??= this;
            e.Source ??= this;
            if (e.RoutedEvent!.RoutingStrategy == RoutingStrategy.Direct)
            {
                Call(e);
                return;
            }

            var route = new List<UIElement>();
            for (var element = this; element is not null; element = element.RouteParent)
                route.Add(element);
            if (e.RoutedEvent.RoutingStrategy == RoutingStrategy.Tunnel)
                route.Reverse();
            foreach (var element in route)
                element.Call(e);
        }

        private void Call(RoutedEventArgs e)
        {
            EventManager.CallFor(this, e);
            if (e.Handled)
                return;
            OnEvent(e);
            if (!e.Handled && _handlers is not null && _handlers.TryGetValue(e.RoutedEvent!, out var handlers))
                foreach (var handler in handlers.GetInvocationList())
                {
                    e.Call(handler, this);
                    if (e.Handled)
                        return;
                }
        }

        /// <summary>The methods that elements override instead of listening to themselves.</summary>
        private void OnEvent(RoutedEventArgs e)
        {
            var routed = e.RoutedEvent;
            if (e is MouseButtonEventArgs button)
            {
                // The events of one button are part of those of all.
                bool left = button.ChangedButton == MouseButton.Left, right = button.ChangedButton == MouseButton.Right;
                if (routed == PreviewMouseDownEvent && left) As(PreviewMouseLeftButtonDownEvent);
                else if (routed == PreviewMouseUpEvent && left) As(PreviewMouseLeftButtonUpEvent);
                else if (routed == MouseDownEvent)
                {
                    if (left || right) As(left ? MouseLeftButtonDownEvent : MouseRightButtonDownEvent);
                    if (!e.Handled) OnMouseDown(button);
                }
                else if (routed == MouseUpEvent)
                {
                    if (left || right) As(left ? MouseLeftButtonUpEvent : MouseRightButtonUpEvent);
                    if (!e.Handled) OnMouseUp(button);
                }
                else if (routed == MouseLeftButtonDownEvent) OnMouseLeftButtonDown(button);
                else if (routed == MouseLeftButtonUpEvent) OnMouseLeftButtonUp(button);

                void As(RoutedEvent other)
                {
                    e.RoutedEvent = other;
                    Call(e);
                    e.RoutedEvent = routed;
                }
            }
            else if (routed == MouseWheelEvent) OnMouseWheel((MouseWheelEventArgs)e);
            else if (routed == MouseMoveEvent) OnMouseMove((MouseEventArgs)e);
            else if (routed == MouseEnterEvent) OnMouseEnter((MouseEventArgs)e);
            else if (routed == MouseLeaveEvent) OnMouseLeave((MouseEventArgs)e);
            else if (routed == LostMouseCaptureEvent) OnLostMouseCapture((MouseEventArgs)e);
            else if (routed == KeyDownEvent) OnKeyDown((KeyEventArgs)e);
            else if (routed == PreviewKeyDownEvent) OnPreviewKeyDown((KeyEventArgs)e);
            else if (routed == KeyUpEvent) OnKeyUp((KeyEventArgs)e);
            else if (routed == TextInputEvent) OnTextInput((TextCompositionEventArgs)e);
            else if (routed == GotKeyboardFocusEvent) OnGotKeyboardFocus((KeyboardFocusChangedEventArgs)e);
            else if (routed == LostKeyboardFocusEvent) OnLostKeyboardFocus((KeyboardFocusChangedEventArgs)e);
        }

        protected virtual void OnMouseDown(MouseButtonEventArgs e) { }
        protected virtual void OnMouseUp(MouseButtonEventArgs e) { }
        protected virtual void OnMouseLeftButtonDown(MouseButtonEventArgs e) { }
        protected virtual void OnMouseLeftButtonUp(MouseButtonEventArgs e) { }
        protected virtual void OnMouseMove(MouseEventArgs e) { }
        protected virtual void OnMouseEnter(MouseEventArgs e) { }
        protected virtual void OnMouseLeave(MouseEventArgs e) { }
        protected virtual void OnMouseWheel(MouseWheelEventArgs e) { }
        protected virtual void OnLostMouseCapture(MouseEventArgs e) { }
        protected virtual void OnPreviewKeyDown(KeyEventArgs e) { }
        protected virtual void OnKeyDown(KeyEventArgs e) { }
        protected virtual void OnKeyUp(KeyEventArgs e) { }
        protected virtual void OnTextInput(TextCompositionEventArgs e) { }
        protected virtual void OnGotKeyboardFocus(KeyboardFocusChangedEventArgs e) { }
        protected virtual void OnLostKeyboardFocus(KeyboardFocusChangedEventArgs e) { }
        protected virtual Automation.Peers.AutomationPeer? OnCreateAutomationPeer() => null;
        internal Automation.Peers.AutomationPeer? CreatePeer() => OnCreateAutomationPeer();

        // Properties

        public Visibility Visibility { get => (Visibility)GetValue(VisibilityProperty)!; set => SetValue(VisibilityProperty, value); }
        public double Opacity { get => (double)GetValue(OpacityProperty)!; set => SetValue(OpacityProperty, value); }
        public Brush? OpacityMask { get => (Brush?)GetValue(OpacityMaskProperty); set => SetValue(OpacityMaskProperty, value); }
        public Transform? RenderTransform { get => (Transform?)GetValue(RenderTransformProperty); set => SetValue(RenderTransformProperty, value); }
        public Point RenderTransformOrigin { get => (Point)GetValue(RenderTransformOriginProperty)!; set => SetValue(RenderTransformOriginProperty, value); }
        public Geometry? Clip { get => (Geometry?)GetValue(ClipProperty); set => SetValue(ClipProperty, value); }
        public bool ClipToBounds { get => (bool)GetValue(ClipToBoundsProperty)!; set => SetValue(ClipToBoundsProperty, value); }
        public Media.Effects.Effect? Effect { get => (Media.Effects.Effect?)GetValue(EffectProperty); set => SetValue(EffectProperty, value); }
        public bool SnapsToDevicePixels { get => (bool)GetValue(SnapsToDevicePixelsProperty)!; set => SetValue(SnapsToDevicePixelsProperty, value); }
        public bool IsHitTestVisible { get => (bool)GetValue(IsHitTestVisibleProperty)!; set => SetValue(IsHitTestVisibleProperty, value); }
        public bool Focusable { get => (bool)GetValue(FocusableProperty)!; set => SetValue(FocusableProperty, value); }
        public bool AllowDrop { get => (bool)GetValue(AllowDropProperty)!; set => SetValue(AllowDropProperty, value); }
        public bool IsEnabled { get => (bool)GetValue(IsEnabledNowProperty)!; set => SetValue(IsEnabledProperty, value); }
        public bool IsMouseOver => (bool)GetValue(IsMouseOverProperty)!;
        public bool IsKeyboardFocused => (bool)GetValue(IsKeyboardFocusedProperty)!;
        public bool IsKeyboardFocusWithin => (bool)GetValue(IsKeyboardFocusWithinProperty)!;
        public bool IsMouseCaptured => Mouse.Captured == this;
        public bool IsMouseCaptureWithin => Mouse.Captured is { } captured && IsAncestorOf(captured);
        internal void SetIsMouseOver(bool value) => SetValue(IsMouseOverProperty, value);
        internal void SetIsKeyboardFocused(bool value) => SetValue(IsKeyboardFocusedProperty, value);
        internal void SetIsKeyboardFocusWithin(bool value) => SetValue(IsKeyboardFocusWithinProperty, value);

        public virtual bool Focus() => Keyboard.Focus(this) == this;
        public bool CaptureMouse() => Mouse.Capture(this);

        public void ReleaseMouseCapture()
        {
            if (IsMouseCaptured)
                Mouse.Capture(null);
        }

        public bool MoveFocus(TraversalRequest request) => KeyboardNavigation.Move(this, request.FocusNavigationDirection);
        public void BeginAnimation(DependencyProperty property, AnimationTimeline? animation) => Clock.Begin(this, property, animation);

        private void EnabledChanged()
        {
            bool now = (bool)GetValue(IsEnabledProperty)! && (RouteParent?.IsEnabled ?? true), before = IsEnabled;
            if (now == before)
                return;
            SetValue(IsEnabledNowProperty, now);
            if (!now && IsKeyboardFocused)
                Keyboard.Focus(null);
            IsEnabledChanged?.Invoke(this, new DependencyPropertyChangedEventArgs(IsEnabledProperty, before, now));
            for (int i = 0; i < VisualChildrenCount; i++)
                (GetVisualChild(i) as UIElement)?.EnabledChanged();
        }

        // Whether it can be seen

        public bool IsVisible { get; private set; }

        internal void UpdateIsVisible()
        {
            bool now = Visibility == Visibility.Visible && (VisualParent is UIElement parent ? parent.IsVisible : OwnSurface is not null && HostIsVisible);
            if (now == IsVisible)
                return;
            IsVisible = now;
            if (!now && IsKeyboardFocused)
                Keyboard.Focus(null);
            for (int i = 0; i < VisualChildrenCount; i++)
                (GetVisualChild(i) as UIElement)?.UpdateIsVisible();
            IsVisibleChanged?.Invoke(this, new DependencyPropertyChangedEventArgs(VisibilityProperty, !now, now));
        }

        /// <summary>The window has been opened, and not closed yet.</summary>
        internal bool SurfaceIsShown { get; set; }

        /// <summary>Not while the window is hidden.</summary>
        internal bool HostIsVisible { get; set; }

        private void VisibilityChanged(Visibility before, Visibility now)
        {
            if (before == Visibility.Collapsed || now == Visibility.Collapsed)
            {
                IsMeasureDirty = true;
                if (VisualParent is UIElement parent)
                    parent.InvalidateMeasure();
                else
                    Surface?.QueueMeasure(this);
                if (before == Visibility.Collapsed)
                    QueueDirtyInside();
            }

            UpdateIsVisible();
            Surface?.Redraw();
        }

        // Layout

        private Size _available, _desired, _renderSize;
        private Rect _slot;
        private bool _wasMeasured, _wasArranged, _inMeasure;

        internal bool IsMeasureDirty { get; private set; } = true;
        internal bool IsArrangeDirty { get; private set; } = true;
        public Size DesiredSize => Visibility == Visibility.Collapsed ? default : _desired;
        public Size RenderSize { get => _renderSize; set => _renderSize = value; }
        internal Rect LayoutSlot => _slot;

        /// <summary>What sticks out of the space that the element got is cut off.</summary>
        internal Rect? LayoutClip { get; private protected set; }

        internal bool IsInsideCollapsed
        {
            get
            {
                for (var element = this; element is not null; element = element.VisualParent as UIElement)
                    if (element.Visibility == Visibility.Collapsed)
                        return true;
                return false;
            }
        }

        /// <summary>What was changed while it was collapsed has not been laid out.</summary>
        internal void QueueDirtyInside()
        {
            if (Surface is { } surface)
                QueueDirtyInside(surface);
        }

        private void QueueDirtyInside(Surface surface)
        {
            if (IsMeasureDirty)
                surface.QueueMeasure(this);
            if (IsArrangeDirty)
                surface.QueueArrange(this);
            for (int i = 0; i < VisualChildrenCount; i++)
                (GetVisualChild(i) as UIElement)?.QueueDirtyInside(surface);
        }

        public void InvalidateMeasure()
        {
            if (IsMeasureDirty || _inMeasure)
                return;
            IsMeasureDirty = true;
            Surface?.QueueMeasure(this);
        }

        public void InvalidateArrange()
        {
            if (IsArrangeDirty)
                return;
            IsArrangeDirty = true;
            Surface?.QueueArrange(this);
        }

        public void UpdateLayout() => Surface?.UpdateLayout();
        internal void MeasureAgain() => Measure(_wasMeasured ? _available : new Size(double.PositiveInfinity, double.PositiveInfinity));

        internal void ArrangeAgain()
        {
            if (_wasArranged)
                Arrange(_slot);
        }

        public void Measure(Size available)
        {
            if (Visibility == Visibility.Collapsed)
            {
                if (available != _available)
                    IsMeasureDirty = true;
                (_available, _wasMeasured) = (available, true);
                return;
            }

            if (!IsMeasureDirty && _wasMeasured && available == _available)
                return;
            var before = _desired;
            (_available, _wasMeasured, _inMeasure) = (available, true, true);
            InvalidateArrange();
            try
            {
                _desired = MeasureCore(available);
            }
            finally
            {
                _inMeasure = false;
            }

            IsMeasureDirty = false;
            if (_desired != before && VisualParent is UIElement { _inMeasure: false } parent)
                parent.OnChildDesiredSizeChanged(this);
        }

        protected virtual void OnChildDesiredSizeChanged(UIElement child) => InvalidateMeasure();

        public void Arrange(Rect slot)
        {
            if (Visibility == Visibility.Collapsed)
            {
                _slot = slot;
                _wasArranged = true;
                return;
            }

            if (IsMeasureDirty || !_wasMeasured)
                Measure(_wasMeasured ? _available : slot.Size);
            if (!IsArrangeDirty && _wasArranged && slot == _slot)
                return;
            var before = _renderSize;
            bool first = !_wasArranged;
            (_slot, _wasArranged) = (slot, true);
            ArrangeCore(slot);
            IsArrangeDirty = false;
            if (_renderSize == before && !first)
                return;
            InvalidateVisual();
            if (_renderSize != before)
                OnRenderSizeChanged(before);
        }

        protected virtual Size MeasureCore(Size available) => default;
        protected virtual void ArrangeCore(Rect slot) => (_renderSize, Offset) = (slot.Size, slot.Location - default(Point));
        private protected virtual void OnRenderSizeChanged(Size before) { }

        private protected override void OnVisualParentChanged(Visual? before)
        {
            if (VisualParent is null)
                (before as UIElement)?.InvalidateMeasure();
            else
            {
                IsMeasureDirty = IsArrangeDirty = true;
                (VisualParent as UIElement)?.InvalidateMeasure();
                QueueDirtyInside();
            }

            UpdateIsVisible();
            EnabledChanged();
            (Surface ?? before?.Surface)?.Redraw();
        }

        // Drawing

        private SKPicture? _picture;
        private Rect _drawn = Rect.Empty;

        protected virtual void OnRender(DrawingContext drawingContext) { }

        public void InvalidateVisual()
        {
            _picture = null;
            _drawn = Rect.Empty;
            Surface?.Redraw();
        }

        internal override Matrix ToParent
        {
            get
            {
                var matrix = base.ToParent;
                if (LayoutScale != 1)
                    matrix = new Matrix(LayoutScale, 0, 0, LayoutScale, 0, 0) * matrix;
                if (RenderTransform is { Value: { IsIdentity: false } transform })
                {
                    double x = RenderTransformOrigin.X * RenderSize.Width, y = RenderTransformOrigin.Y * RenderSize.Height;
                    matrix = new Matrix(1, 0, 0, 1, -x, -y) * transform * new Matrix(1, 0, 0, 1, x, y) * matrix;
                }

                return IsTurned ? new Matrix(-1, 0, 0, 1, RenderSize.Width, 0) * matrix : matrix;
            }
        }

        /// <summary>Left and right are the other way round in it than in what is around it.</summary>
        internal virtual bool IsTurned => false;

        internal virtual double LayoutScale => 1;

        /// <summary>The children in the order they are drawn.</summary>
        internal virtual IEnumerable<Visual> InDrawingOrder
        {
            get
            {
                for (int i = 0; i < VisualChildrenCount; i++)
                    yield return GetVisualChild(i);
            }
        }

        internal override void RenderTo(SKCanvas canvas) => RenderTo(canvas, inPlace: true);

        internal void RenderTo(SKCanvas canvas, bool inPlace)
        {
            if (Visibility != Visibility.Visible || Opacity <= 0)
                return;
            int saved = canvas.Save();
            var bounds = new Rect(RenderSize);
            if (inPlace)
            {
                canvas.Concat(ToParent.ToSk());
                if (LayoutClip is { } layoutClip)
                    canvas.ClipRect(DrawingContext.ToSk(layoutClip), SKClipOperation.Intersect, true);
            }

            if (ClipToBounds)
                ClipToOwnShape(canvas);
            if (Clip is { } clip)
                canvas.ClipPath(clip.Path, SKClipOperation.Intersect, true);

            var mask = OpacityMask;
            if (mask is not null || Opacity < 1 || Effect is not null)
            {
                using var filter = Effect?.ToFilter();
                using var paint = new SKPaint { Color = SKColors.Black.WithAlpha((byte)Math.Round(255 * Math.Min(1, Opacity))), ImageFilter = filter };
                canvas.SaveLayer(paint);
            }

            double around = Media.Glass.Opacity;
            Media.Glass.Opacity *= Opacity;
            if (!inPlace || !SystemControls.Show(this, canvas))
            {
                DrawGlass(canvas);
                _picture ??= Record();
                canvas.DrawPicture(_picture);
                foreach (var child in InDrawingOrder)
                    child.RenderTo(canvas);
            }

            Media.Glass.Opacity = around;

            if (mask?.ToPaint(bounds) is { } maskPaint)
                using (maskPaint)
                {
                    maskPaint.BlendMode = SKBlendMode.DstIn;
                    canvas.DrawRect(DrawingContext.ToSk(bounds), maskPaint);
                }

            canvas.RestoreToCount(saved);
        }

        private protected virtual void DrawGlass(SKCanvas canvas) { }

        /// <summary>What the system can show in its place, or null when only we can draw it.</summary>
        internal virtual OddSnap.Toolkit.SystemControl? ForSystem => null;
        private protected virtual void ClipToOwnShape(SKCanvas canvas) => canvas.ClipRect(DrawingContext.ToSk(new Rect(RenderSize)), SKClipOperation.Intersect, true);

        private SKPicture Record()
        {
            using var recorder = new SKPictureRecorder();
            var context = new DrawingContext(recorder.BeginRecording(new SKRect(-100_000, -100_000, 100_000, 100_000))) { Scaling = RenderOptions.GetBitmapScalingMode(this), Tracking = true };
            OnRender(context);
            _drawn = context.DrawnBounds;
            return recorder.EndRecording();
        }

        // Finding what is at a point

        internal UIElement? HitTest(Point point)
        {
            if (Visibility != Visibility.Visible || !IsHitTestVisible)
                return null;
            if (LayoutClip is { } layoutClip && !layoutClip.Contains(point) || ClipToBounds && !new Rect(RenderSize).Contains(point) || Clip is { } clip && !clip.FillContains(point))
                return null;
            foreach (var child in InDrawingOrder.Reverse())
            {
                if (child is not UIElement element)
                    continue;
                var matrix = element.ToParent;
                if (!matrix.HasInverse)
                    continue;
                matrix.Invert();
                if (element.HitTest(matrix.Transform(point)) is { } hit)
                    return hit;
            }

            return HitTestCore(point) ? this : null;
        }

        /// <summary>Only where it draws something, by the bounds of what <see cref="OnRender"/> drew through its DrawingContext. A see-through color counts, none at all doesn't. Types that say so themselves override this.</summary>
        private protected virtual bool HitTestCore(Point point)
        {
            _picture ??= Record();
            return _drawn.Contains(point);
        }

        public Point TranslatePoint(Point point, UIElement relativeTo)
        {
            if (Surface != relativeTo.Surface && Surface is not null && relativeTo.Surface is not null)
                return relativeTo.PointFromScreen(PointToScreen(point));
            return relativeTo.TransformToDescendantPoint(relativeTo, ToRoot.Transform(point));
        }

        protected override void OnPropertyChanged(DependencyPropertyChangedEventArgs e)
        {
            base.OnPropertyChanged(e);
            var options = e.Property.GetMetadata(GetType()).Options;
            if (options == 0)
                return;
            if ((options & FrameworkPropertyMetadataOptions.AffectsMeasure) != 0)
                InvalidateMeasure();
            if ((options & FrameworkPropertyMetadataOptions.AffectsArrange) != 0)
                InvalidateArrange();
            if ((options & FrameworkPropertyMetadataOptions.AffectsParentMeasure) != 0)
                (VisualParent as UIElement)?.InvalidateMeasure();
            if ((options & FrameworkPropertyMetadataOptions.AffectsParentArrange) != 0)
                (VisualParent as UIElement)?.InvalidateArrange();
            if ((options & FrameworkPropertyMetadataOptions.AffectsRender) == 0)
                return;
            if (e.OldValue is Freezable before)
                before.Changed -= ContentChanged;
            if (e.NewValue is Freezable { IsFrozen: false } now)
                now.Changed += ContentChanged;
            InvalidateVisual();
        }

        private void ContentChanged(object? sender, EventArgs e) => InvalidateVisual();
    }
}

namespace System.Windows.Automation.Peers
{
    public enum AutomationControlType { Button, Custom, Pane, Text }
    public enum PatternInterface { Invoke, Value }

    /// <summary>What an element tells screen readers about itself, where it isn't clear from its type.</summary>
    public abstract class AutomationPeer
    {
        protected virtual AutomationControlType GetAutomationControlTypeCore() => AutomationControlType.Custom;
        protected virtual string GetClassNameCore() => "";
        protected virtual bool IsControlElementCore() => true;
        protected virtual bool IsContentElementCore() => true;
        public virtual object? GetPattern(PatternInterface patternInterface) => null;
        internal AutomationControlType ControlType => GetAutomationControlTypeCore();
    }

    public class UIElementAutomationPeer(UIElement owner) : AutomationPeer
    {
        public UIElement Owner { get; } = owner;
    }

    public class FrameworkElementAutomationPeer(FrameworkElement owner) : UIElementAutomationPeer(owner);
}

namespace System.Windows.Automation.Provider
{
    public interface IInvokeProvider
    {
        void Invoke();
    }
}
