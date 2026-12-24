using System.Windows.Controls.Primitives;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Threading;

namespace System.Windows.Controls.Primitives
{
    public abstract class RangeBase : Control
    {
        private static DependencyProperty Property(string name, double value, PropertyChangedCallback? changed = null) => DependencyProperty.Register(name, typeof(double), typeof(RangeBase),
            new FrameworkPropertyMetadata(value, FrameworkPropertyMetadataOptions.AffectsRender | FrameworkPropertyMetadataOptions.BindsTwoWayByDefault, changed));

        public static readonly DependencyProperty MinimumProperty = Property("Minimum", 0, (d, _) => ((RangeBase)d).Fit()), MaximumProperty = Property("Maximum", 1, (d, _) => ((RangeBase)d).Fit()),
            SmallChangeProperty = Property("SmallChange", 0.1), LargeChangeProperty = Property("LargeChange", 1),
            ValueProperty = Property("Value", 0, (d, e) => ((RangeBase)d).ValueChanged?.Invoke(d, new RoutedPropertyChangedEventArgs<double>((double)e.OldValue!, (double)e.NewValue!)));

        static RangeBase() => ValueProperty.OverrideMetadata(typeof(RangeBase), new PropertyMetadata { CoerceValueCallback = (d, value) => ((RangeBase)d).Limit((double)value!) });

        public event RoutedPropertyChangedEventHandler<double>? ValueChanged;
        public double Minimum { get => (double)GetValue(MinimumProperty)!; set => SetValue(MinimumProperty, value); }
        public double Maximum { get => (double)GetValue(MaximumProperty)!; set => SetValue(MaximumProperty, value); }
        public double SmallChange { get => (double)GetValue(SmallChangeProperty)!; set => SetValue(SmallChangeProperty, value); }
        public double LargeChange { get => (double)GetValue(LargeChangeProperty)!; set => SetValue(LargeChangeProperty, value); }
        public double Value { get => (double)GetValue(ValueProperty)!; set => SetValue(ValueProperty, value); }

        private double Limit(double value) => Math.Max(Minimum, Math.Min(value, Math.Max(Minimum, Maximum)));
        private void Fit()
        {
            if (Limit(Value) is var value && value != Value)
                Value = value;
        }

        private protected double Share => Maximum > Minimum ? (Value - Minimum) / (Maximum - Minimum) : 0;
        private protected double Number(string key, double other) => TryFindResource(key) is double value ? value : other;
        private protected Brush? Paint(string key) => TryFindResource(key) as Brush;
    }

    public static class LayoutInformation
    {
        public static Rect GetLayoutSlot(FrameworkElement element) => element.LayoutSlot;
    }
}

namespace System.Windows.Controls
{
    public enum ScrollBarVisibility { Disabled, Auto, Hidden, Visible }

    public delegate void ScrollChangedEventHandler(object sender, ScrollChangedEventArgs e);

    public sealed class ScrollChangedEventArgs : RoutedEventArgs
    {
        public double HorizontalOffset { get; init; }
        public double VerticalOffset { get; init; }
        public double HorizontalChange { get; init; }
        public double VerticalChange { get; init; }
        public double ExtentHeight { get; init; }
        public double ExtentHeightChange { get; init; }
        public double ExtentWidth { get; init; }
        public double ViewportHeight { get; init; }
        public double ViewportHeightChange { get; init; }
        public double ViewportWidth { get; init; }
    }

    /// <summary>Shows a part of something larger, with bars that lie over it as they do on Linux and macOS.</summary>
    public class ScrollViewer : ContentControl
    {
        private static DependencyProperty Bar(string name, ScrollBarVisibility value) => DependencyProperty.RegisterAttached(name, typeof(ScrollBarVisibility), typeof(ScrollViewer), new FrameworkPropertyMetadata(value, FrameworkPropertyMetadataOptions.AffectsMeasure));
        public static readonly DependencyProperty HorizontalScrollBarVisibilityProperty = Bar("HorizontalScrollBarVisibility", ScrollBarVisibility.Disabled), VerticalScrollBarVisibilityProperty = Bar("VerticalScrollBarVisibility", ScrollBarVisibility.Visible),
            CanContentScrollProperty = DependencyProperty.RegisterAttached("CanContentScroll", typeof(bool), typeof(ScrollViewer));
        public static readonly RoutedEvent ScrollChangedEvent = EventManager.RegisterRoutedEvent("ScrollChanged", RoutingStrategy.Bubble, typeof(ScrollViewer));

        static ScrollViewer() => FocusableProperty.OverrideMetadata(typeof(ScrollViewer), new PropertyMetadata(false));

        private readonly Clipped _area;
        private readonly Bars _bars;
        private Size _extent, _viewport;
        private Vector _offset, _toldOffset;
        private Size _toldExtent, _toldViewport;

        public ScrollViewer()
        {
            _area = new Clipped(this);
            _bars = new Bars(this);
            AddVisualChild(_area);
            AddVisualChild(_bars);
        }

        public static void SetHorizontalScrollBarVisibility(DependencyObject element, ScrollBarVisibility value) => element.SetValue(HorizontalScrollBarVisibilityProperty, value);
        public static void SetVerticalScrollBarVisibility(DependencyObject element, ScrollBarVisibility value) => element.SetValue(VerticalScrollBarVisibilityProperty, value);
        public ScrollBarVisibility HorizontalScrollBarVisibility { get => (ScrollBarVisibility)GetValue(HorizontalScrollBarVisibilityProperty)!; set => SetValue(HorizontalScrollBarVisibilityProperty, value); }
        public ScrollBarVisibility VerticalScrollBarVisibility { get => (ScrollBarVisibility)GetValue(VerticalScrollBarVisibilityProperty)!; set => SetValue(VerticalScrollBarVisibilityProperty, value); }
        public bool CanContentScroll { get => (bool)GetValue(CanContentScrollProperty)!; set => SetValue(CanContentScrollProperty, value); }
        public event ScrollChangedEventHandler ScrollChanged { add => AddHandler(ScrollChangedEvent, value); remove => RemoveHandler(ScrollChangedEvent, value); }

        public double HorizontalOffset => _offset.X;
        public double VerticalOffset => _offset.Y;
        public double ViewportWidth => _viewport.Width;
        public double ViewportHeight => _viewport.Height;
        public double ExtentWidth => _extent.Width;
        public double ExtentHeight => _extent.Height;
        public double ScrollableWidth => Math.Max(0, _extent.Width - _viewport.Width);
        public double ScrollableHeight => Math.Max(0, _extent.Height - _viewport.Height);

        public void ScrollToVerticalOffset(double offset) => ScrollTo(new Vector(_offset.X, offset));
        public void ScrollToHorizontalOffset(double offset) => ScrollTo(new Vector(offset, _offset.Y));
        public void ScrollToTop() => ScrollToVerticalOffset(0);
        public void ScrollToEnd() => ScrollToVerticalOffset(double.PositiveInfinity);
        public void ScrollToBottom() => ScrollToEnd();

        private void ScrollTo(Vector offset)
        {
            // What was just added counts too, so that it can be scrolled to.
            if (offset.Y > ScrollableHeight || offset.X > ScrollableWidth)
                UpdateLayout();
            Move(offset);
        }

        private void Move(Vector offset)
        {
            offset = new Vector(Math.Clamp(offset.X, 0, ScrollableWidth), Math.Clamp(offset.Y, 0, ScrollableHeight));
            if (offset == _offset)
                return;
            _offset = offset;
            _area.InvalidateArrange();
            _bars.Appear();
            Dispatcher.BeginInvoke(Tell, DispatcherPriority.Render);
        }

        private void Tell()
        {
            if (_offset == _toldOffset && _extent == _toldExtent && _viewport == _toldViewport)
                return;
            var e = new ScrollChangedEventArgs
            {
                RoutedEvent = ScrollChangedEvent,
                HorizontalOffset = _offset.X,
                VerticalOffset = _offset.Y,
                HorizontalChange = _offset.X - _toldOffset.X,
                VerticalChange = _offset.Y - _toldOffset.Y,
                ExtentWidth = _extent.Width,
                ExtentHeight = _extent.Height,
                ExtentHeightChange = _extent.Height - _toldExtent.Height,
                ViewportWidth = _viewport.Width,
                ViewportHeight = _viewport.Height,
                ViewportHeightChange = _viewport.Height - _toldViewport.Height
            };
            (_toldOffset, _toldExtent, _toldViewport) = (_offset, _extent, _viewport);
            RaiseEvent(e);
        }

        internal void MakeVisible(FrameworkElement element, Rect area)
        {
            if (Content is not FrameworkElement content || element != content && !content.IsAncestorOf(element))
                return;
            var place = element == content ? area : element.TransformToAncestor(content).TransformBounds(area);
            static double Shift(double offset, double start, double end, double view) => start < offset || end - start > view ? start : end > offset + view ? end - view : offset;
            Move(new Vector(Shift(_offset.X, place.Left, place.Right, _viewport.Width), Shift(_offset.Y, place.Top, place.Bottom, _viewport.Height)));
        }

        // Its parts: what is scrolled, cut off at the edges, and the bars above it.

        public override bool ApplyTemplate()
        {
            EnsureStyle();
            return false;
        }

        protected override int VisualChildrenCount => 2;
        protected override Visual GetVisualChild(int index) => index == 0 ? _area : _bars;

        protected override void OnContentChanged(object? oldContent, object? newContent)
        {
            base.OnContentChanged(oldContent, newContent);
            _area.Show(newContent as FrameworkElement ?? (newContent is null ? null : new TextBlock { Text = newContent.ToString() ?? "" }));
        }

        protected override void OnPropertyChanged(DependencyPropertyChangedEventArgs e)
        {
            base.OnPropertyChanged(e);
            if (e.Property == HorizontalScrollBarVisibilityProperty || e.Property == VerticalScrollBarVisibilityProperty || e.Property == PaddingProperty)
                _area?.InvalidateMeasure();
        }

        protected override void OnRender(DrawingContext drawingContext)
        {
            if (Background is { } background)
                drawingContext.DrawRectangle(background, null, new Rect(RenderSize));
        }

        private protected override bool HitTestCore(Point point) => Background is not null && new Rect(RenderSize).Contains(point);

        protected override Size MeasureOverride(Size availableSize)
        {
            var padding = Padding;
            double sides = padding.Left + padding.Right, ends = padding.Top + padding.Bottom;
            _area.Measure(new Size(Math.Max(0, availableSize.Width - sides), Math.Max(0, availableSize.Height - ends)));
            _bars.Measure(availableSize);
            return new Size(Math.Min(availableSize.Width, _area.DesiredSize.Width + sides), Math.Min(availableSize.Height, _area.DesiredSize.Height + ends));
        }

        protected override Size ArrangeOverride(Size finalSize)
        {
            var padding = Padding;
            _area.Arrange(new Rect(padding.Left, padding.Top, Math.Max(0, finalSize.Width - padding.Left - padding.Right), Math.Max(0, finalSize.Height - padding.Top - padding.Bottom)));
            _bars.Arrange(new Rect(finalSize));
            return finalSize;
        }

        private sealed class Clipped : FrameworkElement
        {
            private readonly ScrollViewer _owner;
            private FrameworkElement? _content;

            public Clipped(ScrollViewer owner) => (_owner, ClipToBounds) = (owner, true);

            public void Show(FrameworkElement? content)
            {
                RemoveVisualChild(_content);
                _content = content;
                AddVisualChild(content);
                InvalidateMeasure();
            }

            protected override int VisualChildrenCount => _content is null ? 0 : 1;
            protected override Visual GetVisualChild(int index) => _content!;

            // The wheel works between the things in it as well.
            private protected override bool HitTestCore(Point point) => new Rect(RenderSize).Contains(point);

            protected override Size MeasureOverride(Size availableSize)
            {
                if (_content is null)
                    return default;
                _content.Measure(new Size(_owner.HorizontalScrollBarVisibility == ScrollBarVisibility.Disabled ? availableSize.Width : double.PositiveInfinity,
                    _owner.VerticalScrollBarVisibility == ScrollBarVisibility.Disabled ? availableSize.Height : double.PositiveInfinity));
                // Never more than there is: it would be given all of that, and there would be nothing to scroll.
                return new Size(Math.Min(availableSize.Width, _content.DesiredSize.Width), Math.Min(availableSize.Height, _content.DesiredSize.Height));
            }

            protected override Size ArrangeOverride(Size finalSize)
            {
                var content = _content?.DesiredSize ?? default;
                _owner._extent = new Size(_owner.HorizontalScrollBarVisibility == ScrollBarVisibility.Disabled ? finalSize.Width : content.Width, _owner.VerticalScrollBarVisibility == ScrollBarVisibility.Disabled ? finalSize.Height : content.Height);
                _owner._viewport = finalSize;
                _owner._offset = new Vector(Math.Clamp(_owner._offset.X, 0, _owner.ScrollableWidth), Math.Clamp(_owner._offset.Y, 0, _owner.ScrollableHeight));
                _content?.Arrange(new Rect(-_owner._offset.X, -_owner._offset.Y, Math.Max(finalSize.Width, _owner._extent.Width), Math.Max(finalSize.Height, _owner._extent.Height)));
                _owner._bars.InvalidateVisual();
                if (_owner._extent != _owner._toldExtent || _owner._viewport != _owner._toldViewport)
                    Dispatcher.BeginInvoke(_owner.Tell, DispatcherPriority.Render);
                return finalSize;
            }
        }

        /// <summary>Thin while scrolling, wider under the mouse, and gone after a moment.</summary>
        private sealed class Bars : FrameworkElement
        {
            private static readonly DependencyProperty ShownProperty = DependencyProperty.Register("Shown", typeof(double), typeof(Bars), new FrameworkPropertyMetadata(0.0, FrameworkPropertyMetadataOptions.AffectsRender)),
                WideProperty = DependencyProperty.Register("Wide", typeof(double), typeof(Bars), new FrameworkPropertyMetadata(0.0, FrameworkPropertyMetadataOptions.AffectsRender));

            private const double Reach = 14, Shortest = 32;
            private readonly ScrollViewer _owner;
            private readonly DispatcherTimer _hide = new() { Interval = TimeSpan.FromMilliseconds(900) };
            private Orientation? _over;
            private double _grabbedAt, _grabbedOffset;
            private bool _isShown;

            public Bars(ScrollViewer owner)
            {
                _owner = owner;
                _hide.Tick += (_, _) =>
                {
                    if (IsMouseCaptured || IsMouseOver)
                        return;
                    _hide.Stop();
                    _isShown = false;
                    Fade(ShownProperty, 0, 250);
                };
            }

            private void Fade(DependencyProperty property, double to, int milliseconds)
            {
                if (SystemParameters.ClientAreaAnimation)
                    BeginAnimation(property, new DoubleAnimation(to, new Duration(TimeSpan.FromMilliseconds(milliseconds))));
                else
                    SetValue(property, to);
            }

            public void Appear()
            {
                if (!_isShown)
                    Fade(ShownProperty, 1, 80);
                _isShown = true;
                _hide.Stop();
                _hide.Start();
            }

            private bool Has(Orientation orientation) => orientation == Orientation.Vertical
                ? _owner.VerticalScrollBarVisibility is ScrollBarVisibility.Auto or ScrollBarVisibility.Visible && _owner.ScrollableHeight > 0.5
                : _owner.HorizontalScrollBarVisibility is ScrollBarVisibility.Auto or ScrollBarVisibility.Visible && _owner.ScrollableWidth > 0.5;

            private (double Start, double Length, double Track) Thumb(Orientation orientation)
            {
                bool down = orientation == Orientation.Vertical;
                double track = (down ? RenderSize.Height : RenderSize.Width) - 4 - (down && Has(Orientation.Horizontal) || !down && Has(Orientation.Vertical) ? 10 : 0);
                double view = down ? _owner._viewport.Height : _owner._viewport.Width, extent = down ? _owner._extent.Height : _owner._extent.Width, offset = down ? _owner._offset.Y : _owner._offset.X;
                double length = Math.Min(track, Math.Max(Shortest, track * view / Math.Max(1, extent)));
                return (2 + (track - length) * offset / Math.Max(0.001, extent - view), length, track);
            }

            protected override void OnRender(DrawingContext drawingContext)
            {
                double shown = (double)GetValue(ShownProperty)!, wide = (double)GetValue(WideProperty)!;
                if (shown <= 0 || _owner.TryFindResource("ScrollBarThumbBrush") is not Brush brush)
                    return;
                drawingContext.PushOpacity(shown);
                foreach (var orientation in new[] { Orientation.Vertical, Orientation.Horizontal })
                {
                    if (!Has(orientation))
                        continue;
                    bool down = orientation == Orientation.Vertical;
                    double at = _over == orientation ? wide : 0, thickness = 4 + 4 * at;
                    if (at > 0 && _owner.TryFindResource("ScrollBarTrackBrush") is Brush track)
                    {
                        drawingContext.PushOpacity(at);
                        drawingContext.DrawRectangle(track, null, down ? new Rect(RenderSize.Width - Reach + 2, 0, Reach - 2, RenderSize.Height) : new Rect(0, RenderSize.Height - Reach + 2, RenderSize.Width, Reach - 2));
                        drawingContext.Pop();
                    }

                    var (start, length, _) = Thumb(orientation);
                    drawingContext.DrawRoundedRectangle(brush, null, down ? new Rect(RenderSize.Width - 2 - thickness, start, thickness, length) : new Rect(start, RenderSize.Height - 2 - thickness, length, thickness), thickness / 2, thickness / 2);
                }

                drawingContext.Pop();
            }

            private Orientation? At(Point point) =>
                Has(Orientation.Vertical) && point.X >= RenderSize.Width - Reach ? Orientation.Vertical : Has(Orientation.Horizontal) && point.Y >= RenderSize.Height - Reach ? Orientation.Horizontal : null;

            // Only while they can be seen: otherwise the mouse is for what is below.
            private protected override bool HitTestCore(Point point) => (_isShown || IsMouseCaptured) && new Rect(RenderSize).Contains(point) && At(point) is not null;

            protected override void OnMouseMove(MouseEventArgs e)
            {
                var point = e.GetPosition(this);
                if (!IsMouseCaptured)
                {
                    if (_over is null)
                        Fade(WideProperty, 1, 120);
                    _over = At(point) ?? _over;
                    Appear();
                    return;
                }

                bool down = _over == Orientation.Vertical;
                var (_, length, track) = Thumb(_over!.Value);
                double moved = (down ? point.Y : point.X) - _grabbedAt, scrollable = down ? _owner.ScrollableHeight : _owner.ScrollableWidth;
                double to = _grabbedOffset + moved * scrollable / Math.Max(1, track - length);
                _owner.Move(down ? new Vector(_owner._offset.X, to) : new Vector(to, _owner._offset.Y));
            }

            protected override void OnMouseLeave(MouseEventArgs e)
            {
                Fade(WideProperty, 0, 160);
                _over = null;
                Appear();
            }

            protected override void OnMouseLeftButtonDown(MouseButtonEventArgs e)
            {
                var point = e.GetPosition(this);
                if ((_over = At(point)) is not { } over)
                    return;
                bool down = over == Orientation.Vertical;
                double at = down ? point.Y : point.X;
                var (start, length, track) = Thumb(over);
                if (at < start || at > start + length)
                {
                    // Beside the thumb: goes right there.
                    double to = (at - 2 - length / 2) * (down ? _owner.ScrollableHeight : _owner.ScrollableWidth) / Math.Max(1, track - length);
                    _owner.Move(down ? new Vector(_owner._offset.X, to) : new Vector(to, _owner._offset.Y));
                }

                (_grabbedAt, _grabbedOffset) = (at, down ? _owner._offset.Y : _owner._offset.X);
                CaptureMouse();
                e.Handled = true;
            }

            protected override void OnMouseLeftButtonUp(MouseButtonEventArgs e)
            {
                e.Handled |= IsMouseCaptured;
                ReleaseMouseCapture();
            }
        }

        // Wheel and keys

        protected override void OnMouseWheel(MouseWheelEventArgs e)
        {
            double step = e.Delta / (double)Mouse.WheelDelta * 16 * SystemParameters.WheelScrollLines;
            bool sideways = (Keyboard.Modifiers & ModifierKeys.Shift) != 0 || ScrollableHeight <= 0 || VerticalScrollBarVisibility == ScrollBarVisibility.Disabled;
            var before = _offset;
            if (!sideways)
                Move(new Vector(_offset.X, _offset.Y - step));
            else if (HorizontalScrollBarVisibility != ScrollBarVisibility.Disabled)
                Move(new Vector(_offset.X - step, _offset.Y));
            // At the end, what is around it goes on.
            e.Handled = before != _offset;
        }

        protected override void OnKeyDown(KeyEventArgs e)
        {
            double? to = e.Key switch
            {
                Key.PageDown => _offset.Y + _viewport.Height * 0.9,
                Key.PageUp => _offset.Y - _viewport.Height * 0.9,
                Key.Home when (Keyboard.Modifiers & ModifierKeys.Control) != 0 => 0,
                Key.End when (Keyboard.Modifiers & ModifierKeys.Control) != 0 => double.MaxValue,
                _ => null
            };
            if (to is not { } offset || ScrollableHeight <= 0)
                return;
            Move(new Vector(_offset.X, offset));
            e.Handled = true;
        }
    }

    public class ProgressBar : RangeBase
    {
        public static readonly DependencyProperty IsIndeterminateProperty = DependencyProperty.Register("IsIndeterminate", typeof(bool), typeof(ProgressBar), new FrameworkPropertyMetadata(false, FrameworkPropertyMetadataOptions.AffectsRender, (d, _) => ((ProgressBar)d).Run()));
        private static readonly DependencyProperty PhaseProperty = DependencyProperty.Register("Phase", typeof(double), typeof(ProgressBar), new FrameworkPropertyMetadata(0.0, FrameworkPropertyMetadataOptions.AffectsRender));

        static ProgressBar()
        {
            FocusableProperty.OverrideMetadata(typeof(ProgressBar), new PropertyMetadata(false));
            MaximumProperty.OverrideMetadata(typeof(ProgressBar), new PropertyMetadata(100.0));
        }

        public ProgressBar() => IsVisibleChanged += (_, _) => Run();

        /// <summary>Works on something, and doesn't know for how long.</summary>
        public bool IsIndeterminate { get => (bool)GetValue(IsIndeterminateProperty)!; set => SetValue(IsIndeterminateProperty, value); }

        private EventHandler? _tick;
        private TimeSpan _started;

        private void Run()
        {
            bool runs = IsIndeterminate && IsVisible;
            if (runs == _tick is not null)
                return;
            if (!runs)
            {
                CompositionTarget.Rendering -= _tick;
                _tick = null;
                return;
            }

            _started = TimeSpan.MinValue;
            _tick = (_, e) =>
            {
                var now = ((RenderingEventArgs)e).RenderingTime;
                if (_started == TimeSpan.MinValue)
                    _started = now;
                SetValue(PhaseProperty, (now - _started).TotalSeconds / 1.6 % 1);
            };
            CompositionTarget.Rendering += _tick;
        }

        protected override Size MeasureOverride(Size availableSize) => new(0, Number("ProgressBarHeight", 4));

        protected override void OnRender(DrawingContext drawingContext)
        {
            double height = Math.Min(RenderSize.Height, Number("ProgressBarHeight", 4)), top = (RenderSize.Height - height) / 2, width = RenderSize.Width;
            var track = new Rect(0, top, width, height);
            var fill = Foreground is SolidColorBrush set && ReadLocalValue(ForegroundProperty) != DependencyProperty.UnsetValue ? set : Paint("AccentFillColorDefaultBrush");
            drawingContext.DrawRoundedRectangle(Paint("ProgressBarTrackBrush"), null, track, height / 2, height / 2);
            if (!IsIndeterminate)
            {
                if (Share > 0)
                    drawingContext.DrawRoundedRectangle(fill, null, new Rect(0, top, Math.Max(height, width * Share), height), height / 2, height / 2);
                return;
            }

            double phase = (double)GetValue(PhaseProperty)!, length = width * 0.3, at = -length + (width + length) * phase;
            drawingContext.PushClip(new RectangleGeometry(track, height / 2, height / 2));
            drawingContext.DrawRoundedRectangle(fill, null, new Rect(at, top, length, height), height / 2, height / 2);
            drawingContext.Pop();
        }
    }

    public class Slider : RangeBase, OddSnap.Toolkit.ISystemControlOwner
    {
        public bool IsMoveToPointEnabled { get; set; }
        public bool IsSnapToTickEnabled { get; set; }
        public double TickFrequency { get; set; } = 1;
        public Orientation Orientation { get; set; }

        static Slider() => MaximumProperty.OverrideMetadata(typeof(Slider), new PropertyMetadata(10.0));

        void OddSnap.Toolkit.ISystemControlOwner.Used(double value) => Set(value);
        internal override OddSnap.Toolkit.SystemControl? ForSystem => OddSnap.Toolkit.SystemControl.Of(this, OddSnap.Toolkit.ControlKind.Slider, new Rect(RenderSize)) with { Value = Value, Minimum = Minimum, Maximum = Maximum };

        private double Thumb => Number("SliderThumbSize", 20);
        private double ThumbWidth => Number("SliderThumbWidth", Thumb);
        internal override double FocusRadius => RenderSize.Height / 2;

        protected override Size MeasureOverride(Size availableSize) => new(0, Math.Max(Thumb, 20));

        protected override void OnRender(DrawingContext drawingContext)
        {
            double size = Thumb - 1, wide = ThumbWidth - 1, line = Number("SliderTrackHeight", 4), middle = RenderSize.Height / 2, at = ThumbWidth / 2 + Share * Math.Max(0, RenderSize.Width - ThumbWidth);
            var thumb = new Rect(at - wide / 2, middle - size / 2, wide, size);
            drawingContext.PushOpacity(IsEnabled ? 1 : 0.5);
            drawingContext.DrawRoundedRectangle(Paint("SliderTrackBrush"), null, new Rect(0, middle - line / 2, RenderSize.Width, line), line / 2, line / 2);
            drawingContext.DrawRoundedRectangle(Paint("AccentFillColorDefaultBrush"), null, new Rect(0, middle - line / 2, at, line), line / 2, line / 2);
            var shadow = new SolidColorBrush(Color.FromArgb(26, 0, 0, 0));
            for (int i = 3; i > 0; i--)
                drawingContext.DrawRoundedRectangle(shadow, null, new Rect(thumb.X - i * 0.5, thumb.Y + 0.6 - i * 0.5, wide + i, size + i), (size + i) / 2, (size + i) / 2);
            drawingContext.DrawRoundedRectangle(Paint("SliderThumbBrush") ?? Brushes.White, null, thumb, size / 2, size / 2);
            drawingContext.Pop();
        }

        private protected override bool HitTestCore(Point point) => new Rect(RenderSize).Contains(point);

        private void Set(double value) => Value = IsSnapToTickEnabled && TickFrequency > 0 ? Minimum + Math.Round((value - Minimum) / TickFrequency) * TickFrequency : value;

        private void Follow(MouseEventArgs e)
        {
            double size = ThumbWidth;
            Set(Minimum + (Maximum - Minimum) * Math.Clamp((e.GetPosition(this).X - size / 2) / Math.Max(1, RenderSize.Width - size), 0, 1));
        }

        protected override void OnMouseLeftButtonDown(MouseButtonEventArgs e)
        {
            Focus();
            CaptureMouse();
            Follow(e);
            e.Handled = true;
        }

        protected override void OnMouseMove(MouseEventArgs e)
        {
            if (IsMouseCaptured)
                Follow(e);
        }

        protected override void OnMouseLeftButtonUp(MouseButtonEventArgs e)
        {
            e.Handled |= IsMouseCaptured;
            ReleaseMouseCapture();
        }

        protected override void OnKeyDown(KeyEventArgs e)
        {
            double? to = AsRead(e.Key) switch
            {
                Key.Left or Key.Down => Value - Step(SmallChange),
                Key.Right or Key.Up => Value + Step(SmallChange),
                Key.PageDown => Value - Step(LargeChange),
                Key.PageUp => Value + Step(LargeChange),
                Key.Home => Minimum,
                Key.End => Maximum,
                _ => null
            };
            if (to is not { } value)
                return;
            Set(value);
            e.Handled = true;

            double Step(double change) => IsSnapToTickEnabled ? Math.Max(TickFrequency, change) : change;
        }
    }

    public class Expander : HeaderedContentControl
    {
        public static readonly DependencyProperty IsExpandedProperty = DependencyProperty.Register("IsExpanded", typeof(bool), typeof(Expander), new FrameworkPropertyMetadata(false, FrameworkPropertyMetadataOptions.BindsTwoWayByDefault));
        public bool IsExpanded { get => (bool)GetValue(IsExpandedProperty)!; set => SetValue(IsExpandedProperty, value); }
    }

    public class Separator : Control
    {
        static Separator() => FocusableProperty.OverrideMetadata(typeof(Separator), new PropertyMetadata(false));
    }
}
