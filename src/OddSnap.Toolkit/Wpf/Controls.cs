using System.Windows.Data;
using System.Windows.Documents;
using System.Windows.Input;
using System.Windows.Markup;
using System.Windows.Media;
using SkiaSharp;

namespace System.Windows.Controls
{
    public enum StretchDirection { UpOnly, DownOnly, Both }

    [ContentProperty(nameof(Child))]
    public class Decorator : FrameworkElement
    {
        private UIElement? _child;

        public virtual UIElement? Child
        {
            get => _child;
            set
            {
                if (_child == value)
                    return;
                RemoveLogicalChild(_child);
                RemoveVisualChild(_child);
                _child = value;
                AddLogicalChild(value);
                AddVisualChild(value);
                InvalidateMeasure();
            }
        }

        protected override int VisualChildrenCount => _child is null ? 0 : 1;
        protected override Visual GetVisualChild(int index) => _child!;

        protected override Size MeasureOverride(Size availableSize)
        {
            _child?.Measure(availableSize);
            return _child?.DesiredSize ?? default;
        }

        protected override Size ArrangeOverride(Size finalSize)
        {
            _child?.Arrange(new Rect(finalSize));
            return finalSize;
        }
    }

    public class Border : Decorator
    {
        private static DependencyProperty Property<T>(string name, T value, FrameworkPropertyMetadataOptions options) => DependencyProperty.Register(name, typeof(T), typeof(Border), new FrameworkPropertyMetadata(value, options));

        public static readonly DependencyProperty BackgroundProperty = Property<Brush?>("Background", null, FrameworkPropertyMetadataOptions.AffectsRender), BorderBrushProperty = Property<Brush?>("BorderBrush", null, FrameworkPropertyMetadataOptions.AffectsRender),
            BorderThicknessProperty = Property("BorderThickness", default(Thickness), FrameworkPropertyMetadataOptions.AffectsMeasure | FrameworkPropertyMetadataOptions.AffectsRender),
            CornerRadiusProperty = Property("CornerRadius", default(CornerRadius), FrameworkPropertyMetadataOptions.AffectsRender), PaddingProperty = Property("Padding", default(Thickness), FrameworkPropertyMetadataOptions.AffectsMeasure);

        public Brush? Background { get => (Brush?)GetValue(BackgroundProperty); set => SetValue(BackgroundProperty, value); }
        public Brush? BorderBrush { get => (Brush?)GetValue(BorderBrushProperty); set => SetValue(BorderBrushProperty, value); }
        public Thickness BorderThickness { get => (Thickness)GetValue(BorderThicknessProperty)!; set => SetValue(BorderThicknessProperty, value); }
        public CornerRadius CornerRadius { get => (CornerRadius)GetValue(CornerRadiusProperty)!; set => SetValue(CornerRadiusProperty, value); }
        public Thickness Padding { get => (Thickness)GetValue(PaddingProperty)!; set => SetValue(PaddingProperty, value); }
        internal override double FocusRadius => CornerRadius.TopLeft;

        private Thickness Inside
        {
            get
            {
                Thickness border = BorderThickness, padding = Padding;
                return new(border.Left + padding.Left, border.Top + padding.Top, border.Right + padding.Right, border.Bottom + padding.Bottom);
            }
        }

        protected override Size MeasureOverride(Size availableSize)
        {
            var inside = Inside;
            double width = inside.Left + inside.Right, height = inside.Top + inside.Bottom;
            Child?.Measure(new Size(Math.Max(0, availableSize.Width - width), Math.Max(0, availableSize.Height - height)));
            var child = Child?.DesiredSize ?? default;
            return new Size(child.Width + width, child.Height + height);
        }

        protected override Size ArrangeOverride(Size finalSize)
        {
            var inside = Inside;
            Child?.Arrange(new Rect(inside.Left, inside.Top, Math.Max(0, finalSize.Width - inside.Left - inside.Right), Math.Max(0, finalSize.Height - inside.Top - inside.Bottom)));
            return finalSize;
        }

        /// <summary>The outline, this much further in on every side.</summary>
        private SKRoundRect Shape(double left, double top, double right, double bottom)
        {
            var shape = new SKRoundRect();
            var radius = CornerRadius;
            // Corners that are larger than the element share what there is.
            double fit = Math.Min(1, Math.Min(RenderSize.Width, RenderSize.Height) / Math.Max(0.001, Math.Max(Math.Max(radius.TopLeft + radius.TopRight, radius.BottomLeft + radius.BottomRight), Math.Max(radius.TopLeft + radius.BottomLeft, radius.TopRight + radius.BottomRight))));
            static SKPoint Corner(double radius, double x, double y) => new((float)Math.Max(0, radius - x), (float)Math.Max(0, radius - y));
            shape.SetRectRadii(new SKRect((float)left, (float)top, (float)Math.Max(left, RenderSize.Width - right), (float)Math.Max(top, RenderSize.Height - bottom)),
                [Corner(radius.TopLeft * fit, left, top), Corner(radius.TopRight * fit, right, top), Corner(radius.BottomRight * fit, right, bottom), Corner(radius.BottomLeft * fit, left, bottom)]);
            return shape;
        }

        private protected override void DrawGlass(SKCanvas canvas)
        {
            if (Background is not GlassBrush glass)
                return;
            using var shape = Shape(0, 0, 0, 0);
            Glass.Draw(canvas, glass, shape, CornerRadius.TopLeft);
        }

        protected override void OnRender(DrawingContext drawingContext)
        {
            var area = new Rect(RenderSize);
            var border = BorderThickness;
            using var outer = Shape(0, 0, 0, 0);
            bool glass = Background is GlassBrush;
            // Liquid Glass has an edge of its own.
            bool hasBorder = border != default && BorderBrush is not null && !(glass && OddSnap.Toolkit.Desktop.Current.Glass == OddSnap.Toolkit.GlassKind.Liquid);
            using var fill = glass ? null : Background?.ToPaint(area);
            using var line = hasBorder ? BorderBrush!.ToPaint(area) : null;
            if (fill is not null)
            {
                // Under a see-through border the background can be seen, under a solid one it would shine through at the corners.
                bool solid = line is { Shader: null, Color.Alpha: 255 };
                using var shape = solid ? Shape(border.Left / 2, border.Top / 2, border.Right / 2, border.Bottom / 2) : null;
                drawingContext.Canvas.DrawRoundRect(shape ?? outer, fill);
            }

            Rows.DrawLine(this, drawingContext);
            if (line is null)
                return;
            using var inner = Shape(border.Left, border.Top, border.Right, border.Bottom);
            drawingContext.Canvas.DrawRoundRectDifference(outer, inner, line);
        }

        private protected override bool HitTestCore(Point point) => (Background is not null || BorderBrush is not null && BorderThickness != default) && new Rect(RenderSize).Contains(point);
    }

    public sealed class Viewbox : Decorator
    {
        public Stretch Stretch { get; set; } = Stretch.Uniform;
        public StretchDirection StretchDirection { get; set; } = StretchDirection.Both;

        /// <summary>Between this element and what is in it, for making that larger or smaller.</summary>
        private readonly Scaler _scaler = new();

        private sealed class Scaler : Decorator
        {
            public void Put(Size size, double x, double y)
            {
                RenderTransform = new ScaleTransform(x, y);
                Arrange(new Rect(size));
            }
        }

        public Viewbox() => AddVisualChild(_scaler);
        public override UIElement? Child { get => _scaler.Child; set => _scaler.Child = value; }
        protected override int VisualChildrenCount => 1;
        protected override Visual GetVisualChild(int index) => _scaler;

        internal static (double X, double Y) Scale(Size available, Size content, Stretch stretch, StretchDirection direction)
        {
            if (stretch == Stretch.None || content.Width <= 0 || content.Height <= 0)
                return (1, 1);
            double x = available.Width / content.Width, y = available.Height / content.Height;
            bool endlessX = double.IsInfinity(available.Width), endlessY = double.IsInfinity(available.Height);
            if (endlessX && endlessY)
                return (1, 1);
            if (endlessX)
                x = stretch == Stretch.Fill ? 1 : y;
            else if (endlessY)
                y = stretch == Stretch.Fill ? 1 : x;
            else if (stretch != Stretch.Fill)
                x = y = stretch == Stretch.Uniform ? Math.Min(x, y) : Math.Max(x, y);
            return direction switch
            {
                StretchDirection.DownOnly => (Math.Min(1, x), Math.Min(1, y)),
                StretchDirection.UpOnly => (Math.Max(1, x), Math.Max(1, y)),
                _ => (x, y)
            };
        }

        protected override Size MeasureOverride(Size availableSize)
        {
            _scaler.Measure(new Size(double.PositiveInfinity, double.PositiveInfinity));
            var size = _scaler.DesiredSize;
            var (x, y) = Scale(availableSize, size, Stretch, StretchDirection);
            return new Size(size.Width * x, size.Height * y);
        }

        protected override Size ArrangeOverride(Size finalSize)
        {
            var size = _scaler.DesiredSize;
            var (x, y) = Scale(finalSize, size, Stretch, StretchDirection);
            _scaler.Put(size, x, y);
            return new Size(size.Width * x, size.Height * y);
        }
    }

    public class Image : FrameworkElement
    {
        private const FrameworkPropertyMetadataOptions Both = FrameworkPropertyMetadataOptions.AffectsMeasure | FrameworkPropertyMetadataOptions.AffectsRender;
        public static readonly DependencyProperty SourceProperty = DependencyProperty.Register("Source", typeof(ImageSource), typeof(Image), new FrameworkPropertyMetadata(null, Both)),
            StretchProperty = DependencyProperty.Register("Stretch", typeof(Stretch), typeof(Image), new FrameworkPropertyMetadata(Stretch.Uniform, Both));

        public ImageSource? Source { get => (ImageSource?)GetValue(SourceProperty); set => SetValue(SourceProperty, value); }
        public Stretch Stretch { get => (Stretch)GetValue(StretchProperty)!; set => SetValue(StretchProperty, value); }
        public StretchDirection StretchDirection { get; set; } = StretchDirection.Both;

        private Size Fit(Size available)
        {
            if (Source is null)
                return default;
            var size = new Size(Source.Width, Source.Height);
            var (x, y) = Viewbox.Scale(available, size, Stretch, StretchDirection);
            return new Size(size.Width * x, size.Height * y);
        }

        protected override Size MeasureOverride(Size availableSize) => Fit(availableSize);
        protected override Size ArrangeOverride(Size finalSize) => Fit(finalSize);
        protected override void OnRender(DrawingContext drawingContext) => drawingContext.DrawImage(Source, new Rect(RenderSize));
        private protected override bool HitTestCore(Point point) => Source is not null && new Rect(RenderSize).Contains(point);
    }

    /// <summary>Anything with a template: the look comes from its style, and what it does from its type.</summary>
    public class Control : FrameworkElement
    {
        private static DependencyProperty Property<T>(string name, T value, FrameworkPropertyMetadataOptions options = 0, PropertyChangedCallback? changed = null) =>
            DependencyProperty.Register(name, typeof(T), typeof(Control), new FrameworkPropertyMetadata(value, options, changed));

        public static readonly DependencyProperty ForegroundProperty = TextElement.ForegroundProperty.AddOwner(typeof(Control)), FontFamilyProperty = TextElement.FontFamilyProperty.AddOwner(typeof(Control)),
            FontSizeProperty = TextElement.FontSizeProperty.AddOwner(typeof(Control)), FontWeightProperty = TextElement.FontWeightProperty.AddOwner(typeof(Control)), FontStyleProperty = TextElement.FontStyleProperty.AddOwner(typeof(Control)),
            BackgroundProperty = Property<Brush?>("Background", null, FrameworkPropertyMetadataOptions.AffectsRender), BorderBrushProperty = Property<Brush?>("BorderBrush", null), BorderThicknessProperty = Property("BorderThickness", default(Thickness)),
            PaddingProperty = Property("Padding", default(Thickness), FrameworkPropertyMetadataOptions.AffectsMeasure), CornerRadiusProperty = Property("CornerRadius", default(CornerRadius)),
            HorizontalContentAlignmentProperty = Property("HorizontalContentAlignment", HorizontalAlignment.Left, FrameworkPropertyMetadataOptions.AffectsArrange), VerticalContentAlignmentProperty = Property("VerticalContentAlignment", VerticalAlignment.Top, FrameworkPropertyMetadataOptions.AffectsArrange),
            TemplateProperty = Property<ControlTemplate?>("Template", null, FrameworkPropertyMetadataOptions.AffectsMeasure, (d, _) => ((Control)d).DropTemplate()), IsTabStopProperty = KeyboardNavigation.IsTabStopProperty;

        public static readonly RoutedEvent MouseDoubleClickEvent = EventManager.RegisterRoutedEvent("MouseDoubleClick", RoutingStrategy.Direct, typeof(Control));

        static Control() => FocusableProperty.OverrideMetadata(typeof(Control), new PropertyMetadata(true));

        /// <summary>The same as one of the system, which is in this area of the part that its template has for it.</summary>
        internal virtual OddSnap.Toolkit.SystemControl? ForSystemAs(Rect area) => null;

        /// <summary>It is in the color of all others, or in that of the one that does what the window is for.</summary>
        private protected bool HasUsualColor => ReferenceEquals(Background, TryFindResource("ControlFillColorDefaultBrush")) || ReferenceEquals(Background, TryFindResource("AccentFillColorDefaultBrush"));

        private FrameworkElement? _root;
        private TemplateContent? _content;
        private ControlTemplate? _applied;
        private AppliedSetters? _triggers;

        public event MouseButtonEventHandler MouseDoubleClick { add => AddHandler(MouseDoubleClickEvent, value); remove => RemoveHandler(MouseDoubleClickEvent, value); }
        public Brush? Foreground { get => (Brush?)GetValue(ForegroundProperty); set => SetValue(ForegroundProperty, value); }
        public Brush? Background { get => (Brush?)GetValue(BackgroundProperty); set => SetValue(BackgroundProperty, value); }
        public Brush? BorderBrush { get => (Brush?)GetValue(BorderBrushProperty); set => SetValue(BorderBrushProperty, value); }
        public Thickness BorderThickness { get => (Thickness)GetValue(BorderThicknessProperty)!; set => SetValue(BorderThicknessProperty, value); }
        public CornerRadius CornerRadius { get => (CornerRadius)GetValue(CornerRadiusProperty)!; set => SetValue(CornerRadiusProperty, value); }
        public Thickness Padding { get => (Thickness)GetValue(PaddingProperty)!; set => SetValue(PaddingProperty, value); }
        public FontFamily FontFamily { get => (FontFamily)GetValue(FontFamilyProperty)!; set => SetValue(FontFamilyProperty, value); }
        public double FontSize { get => (double)GetValue(FontSizeProperty)!; set => SetValue(FontSizeProperty, value); }
        public FontWeight FontWeight { get => (FontWeight)GetValue(FontWeightProperty)!; set => SetValue(FontWeightProperty, value); }
        public HorizontalAlignment HorizontalContentAlignment { get => (HorizontalAlignment)GetValue(HorizontalContentAlignmentProperty)!; set => SetValue(HorizontalContentAlignmentProperty, value); }
        public VerticalAlignment VerticalContentAlignment { get => (VerticalAlignment)GetValue(VerticalContentAlignmentProperty)!; set => SetValue(VerticalContentAlignmentProperty, value); }
        public ControlTemplate? Template { get => (ControlTemplate?)GetValue(TemplateProperty); set => SetValue(TemplateProperty, value); }
        public bool IsTabStop { get => (bool)GetValue(IsTabStopProperty)!; set => SetValue(IsTabStopProperty, value); }
        internal override double FocusRadius => CornerRadius.TopLeft;
        internal override ResourceDictionary? TemplateResources => _applied?.Resources;

        protected override int VisualChildrenCount => _root is null ? 0 : 1;
        protected override Visual GetVisualChild(int index) => _root!;
        internal override TemplateContent? TemplateContentOf(FrameworkTemplate template) => template == _applied ? _content : null;
        protected DependencyObject? GetTemplateChild(string name) => _content?.Names.GetValueOrDefault(name) as DependencyObject;

        private void DropTemplate()
        {
            _triggers?.Remove();
            _triggers = null;
            RemoveVisualChild(_root);
            (_root, _content, _applied) = (null, null, null);
        }

        public override bool ApplyTemplate()
        {
            EnsureStyle();
            if (Template is not { } template || template == _applied)
                return false;
            DropTemplate();
            _applied = template;
            _content = template.Build(this);
            _root = _content.Root;
            AddVisualChild(_root);
            if (template.Triggers.Count > 0)
                _triggers = new AppliedSetters(this, [], template.Triggers, ValueLayer.OwnTemplateTrigger, ValueLayer.OwnTemplateTrigger, ValueLayer.TemplateTrigger, name => GetTemplateChild(name));
            OnApplyTemplate();
            return true;
        }

        protected override Size MeasureOverride(Size availableSize)
        {
            _root?.Measure(availableSize);
            return _root?.DesiredSize ?? default;
        }

        protected override Size ArrangeOverride(Size finalSize)
        {
            _root?.Arrange(new Rect(finalSize));
            return finalSize;
        }

        protected override void OnMouseDown(MouseButtonEventArgs e)
        {
            if (e.ClickCount == 2)
                RaiseEvent(new MouseButtonEventArgs(e.MouseDevice, e.Timestamp, e.ChangedButton) { RoutedEvent = MouseDoubleClickEvent, ClickCount = 2 });
        }
    }

    public sealed class ControlTemplate : FrameworkTemplate
    {
        public ControlTemplate() { }
        public ControlTemplate(Type targetType) => TargetType = targetType;
        public Type? TargetType { get; set; }
        public Collections.ObjectModel.Collection<TriggerBase> Triggers { get; } = [];
    }

    [ContentProperty(nameof(Content))]
    public class ContentPresenter : FrameworkElement
    {
        public static readonly DependencyProperty ContentProperty = DependencyProperty.Register("Content", typeof(object), typeof(ContentPresenter), new FrameworkPropertyMetadata(null, FrameworkPropertyMetadataOptions.AffectsMeasure, Changed)),
            ContentTemplateProperty = DependencyProperty.Register("ContentTemplate", typeof(DataTemplate), typeof(ContentPresenter), new FrameworkPropertyMetadata(null, FrameworkPropertyMetadataOptions.AffectsMeasure, Changed)),
            ContentSourceProperty = DependencyProperty.Register("ContentSource", typeof(string), typeof(ContentPresenter), new PropertyMetadata("Content"));

        private FrameworkElement? _shown;
        private TemplateContent? _made;
        private bool _isCurrent;

#nullable disable annotations // as in WPF
        public object Content { get => GetValue(ContentProperty); set => SetValue(ContentProperty, value); }
#nullable restore annotations
        public DataTemplate? ContentTemplate { get => (DataTemplate?)GetValue(ContentTemplateProperty); set => SetValue(ContentTemplateProperty, value); }

        /// <summary>Which property of the control it shows, when it isn't told what to show.</summary>
        public string ContentSource { get => (string)GetValue(ContentSourceProperty)!; set => SetValue(ContentSourceProperty, value); }

        protected override int VisualChildrenCount => _shown is null ? 0 : 1;
        protected override Visual GetVisualChild(int index) => _shown!;
        internal override TemplateContent? TemplateContentOf(FrameworkTemplate template) => template == ContentTemplate ? _made : null;
        private static void Changed(DependencyObject d, DependencyPropertyChangedEventArgs e) => ((ContentPresenter)d)._isCurrent = false;

        private bool _linked;

        private void Link()
        {
            if (_linked || TemplatedParent is null)
                return;
            _linked = true;
            // What the control has set wins over nothing at all.
            if (!IsSet(ContentProperty) && DependencyProperty.Find(TemplatedParent.GetType(), ContentSource) is { } source)
            {
                SetLayer(ContentProperty, ValueLayer.Template, new TemplateBinding(source));
                if (DependencyProperty.Find(TemplatedParent.GetType(), ContentSource + "Template") is { } template && !IsSet(ContentTemplateProperty))
                    SetLayer(ContentTemplateProperty, ValueLayer.Template, new TemplateBinding(template));
            }
        }

        public override bool ApplyTemplate()
        {
            Link();
            if (_isCurrent)
                return false;
            _isCurrent = true;
            var before = _shown;
            RemoveVisualChild(before);
            (_shown, _made) = (null, null);
            var content = Content;
            var template = ContentTemplate ?? (content is null or string or UIElement ? null : TryFindResource(content.GetType()) as DataTemplate);
            if (template is not null)
            {
                // Told again when it could not be made, instead of staying empty.
                _isCurrent = false;
                _made = template.Build(this);
                _isCurrent = true;
                _shown = _made.Root;
                if (_shown is not null)
                    _shown.DataContext = content;
            }
            else if (content is FrameworkElement element)
            {
                (element.VisualParent as ContentPresenter)?.Release(element);
                _shown = element;
            }
            else if (content is not null)
                _shown = new TextBlock { Text = content.ToString() ?? "", TextWrapping = (TextWrapping)GetValue(TextBlock.TextWrappingProperty)!, TemplatedParent = this };

            AddVisualChild(_shown);
            return true;
        }

        /// <summary>A control that gets a new template shows the same content in another place.</summary>
        private void Release(FrameworkElement element)
        {
            RemoveVisualChild(element);
            (_shown, _isCurrent) = (null, false);
        }

        protected override Size MeasureOverride(Size availableSize)
        {
            _shown?.Measure(availableSize);
            return _shown?.DesiredSize ?? default;
        }

        protected override Size ArrangeOverride(Size finalSize)
        {
            _shown?.Arrange(new Rect(finalSize));
            return finalSize;
        }
    }

    [ContentProperty(nameof(Content))]
    public class ContentControl : Control
    {
        public static readonly DependencyProperty ContentProperty = DependencyProperty.Register("Content", typeof(object), typeof(ContentControl), new FrameworkPropertyMetadata(null, FrameworkPropertyMetadataOptions.AffectsMeasure, (d, e) => ((ContentControl)d).OnContentChanged(e.OldValue, e.NewValue))),
            ContentTemplateProperty = DependencyProperty.Register("ContentTemplate", typeof(DataTemplate), typeof(ContentControl), new FrameworkPropertyMetadata(null, FrameworkPropertyMetadataOptions.AffectsMeasure));

        /// <summary>For one without a style of its own: just what is in it.</summary>
        internal static readonly ControlTemplate Plain = new(typeof(ContentControl)) { Factory = () => new TemplateContent(new ContentPresenter { TemplatedParent = FrameworkTemplate.TemplateParents.Peek() }, []) };

        static ContentControl() => TemplateProperty.OverrideMetadata(typeof(ContentControl), new PropertyMetadata(Plain));

#nullable disable annotations // as in WPF
        public object Content { get => GetValue(ContentProperty); set => SetValue(ContentProperty, value); }
#nullable restore annotations
        public DataTemplate? ContentTemplate { get => (DataTemplate?)GetValue(ContentTemplateProperty); set => SetValue(ContentTemplateProperty, value); }

        protected virtual void OnContentChanged(object? oldContent, object? newContent)
        {
            RemoveLogicalChild(oldContent);
            AddLogicalChild(newContent);
        }
    }

    public class UserControl : ContentControl
    {
        static UserControl() => FocusableProperty.OverrideMetadata(typeof(UserControl), new PropertyMetadata(false));
    }

    public class HeaderedContentControl : ContentControl
    {
        public static readonly DependencyProperty HeaderProperty = DependencyProperty.Register("Header", typeof(object), typeof(HeaderedContentControl), new FrameworkPropertyMetadata(null, FrameworkPropertyMetadataOptions.AffectsMeasure, (d, e) =>
        {
            ((HeaderedContentControl)d).RemoveLogicalChild(e.OldValue);
            ((HeaderedContentControl)d).AddLogicalChild(e.NewValue);
        }));

        static HeaderedContentControl() => FocusableProperty.OverrideMetadata(typeof(HeaderedContentControl), new PropertyMetadata(false));
        public object? Header { get => GetValue(HeaderProperty); set => SetValue(HeaderProperty, value); }
    }

    public class Label : ContentControl;
}

namespace System.Windows.Documents
{
    /// <summary>Something drawn over an element, above everything around it.</summary>
    public abstract class Adorner(UIElement element) : FrameworkElement
    {
        public UIElement AdornedElement { get; } = element;
    }

    public sealed class AdornerLayer : FrameworkElement
    {
        private readonly List<Adorner> _adorners = [];

        internal AdornerLayer() => IsHitTestVisible = false;

        public static AdornerLayer? GetAdornerLayer(Visual visual)
        {
            for (Visual? parent = visual; parent is not null; parent = parent.VisualParent)
                if (parent is AdornerDecorator decorator)
                    return decorator.AdornerLayer;
            return null;
        }

        public void Add(Adorner adorner)
        {
            _adorners.Add(adorner);
            AddVisualChild(adorner);
            InvalidateMeasure();
        }

        public void Remove(Adorner adorner)
        {
            _adorners.Remove(adorner);
            RemoveVisualChild(adorner);
        }

        protected override int VisualChildrenCount => _adorners.Count;
        protected override Visual GetVisualChild(int index) => _adorners[index];

        protected override Size MeasureOverride(Size availableSize)
        {
            foreach (var adorner in _adorners)
                adorner.Measure(new Size(double.PositiveInfinity, double.PositiveInfinity));
            return default;
        }

        protected override Size ArrangeOverride(Size finalSize)
        {
            foreach (var adorner in _adorners)
            {
                var at = adorner.AdornedElement.TranslatePoint(default, this);
                adorner.Arrange(new Rect(at, adorner.DesiredSize));
            }

            return finalSize;
        }
    }

    public sealed class AdornerDecorator : Controls.Decorator
    {
        public AdornerDecorator() => AddVisualChild(AdornerLayer);
        public AdornerLayer AdornerLayer { get; } = new();
        protected override int VisualChildrenCount => base.VisualChildrenCount + 1;
        protected override Visual GetVisualChild(int index) => index < base.VisualChildrenCount ? base.GetVisualChild(index) : AdornerLayer;

        protected override Size MeasureOverride(Size availableSize)
        {
            AdornerLayer.Measure(availableSize);
            return base.MeasureOverride(availableSize);
        }

        protected override Size ArrangeOverride(Size finalSize)
        {
            base.ArrangeOverride(finalSize);
            AdornerLayer.Arrange(new Rect(finalSize));
            return finalSize;
        }
    }
}

namespace System.Windows.Shapes
{
    public abstract class Shape : FrameworkElement
    {
        private const FrameworkPropertyMetadataOptions Both = FrameworkPropertyMetadataOptions.AffectsMeasure | FrameworkPropertyMetadataOptions.AffectsRender;
        public static readonly DependencyProperty FillProperty = DependencyProperty.Register("Fill", typeof(Brush), typeof(Shape), new FrameworkPropertyMetadata(null, FrameworkPropertyMetadataOptions.AffectsRender)),
            StrokeProperty = DependencyProperty.Register("Stroke", typeof(Brush), typeof(Shape), new FrameworkPropertyMetadata(null, FrameworkPropertyMetadataOptions.AffectsRender)),
            StrokeThicknessProperty = DependencyProperty.Register("StrokeThickness", typeof(double), typeof(Shape), new FrameworkPropertyMetadata(1.0, Both)),
            StretchProperty = DependencyProperty.Register("Stretch", typeof(Stretch), typeof(Shape), new FrameworkPropertyMetadata(Stretch.None, Both));

        public Brush? Fill { get => (Brush?)GetValue(FillProperty); set => SetValue(FillProperty, value); }
        public Brush? Stroke { get => (Brush?)GetValue(StrokeProperty); set => SetValue(StrokeProperty, value); }
        public double StrokeThickness { get => (double)GetValue(StrokeThicknessProperty)!; set => SetValue(StrokeThicknessProperty, value); }
        public Stretch Stretch { get => (Stretch)GetValue(StretchProperty)!; set => SetValue(StretchProperty, value); }
        public PenLineCap StrokeStartLineCap { get; set; }
        public PenLineCap StrokeEndLineCap { get; set; }
        public PenLineJoin StrokeLineJoin { get; set; }
        private protected Pen? Pen => Stroke is null ? null : new Pen(Stroke, StrokeThickness) { StartLineCap = StrokeStartLineCap, EndLineCap = StrokeEndLineCap, LineJoin = StrokeLineJoin };
        private protected override bool HitTestCore(Point point) => (Fill ?? Stroke) is not null && new Rect(RenderSize).Contains(point);
    }

    public sealed class Path : Shape
    {
        public static readonly DependencyProperty DataProperty = DependencyProperty.Register("Data", typeof(Geometry), typeof(Path), new FrameworkPropertyMetadata(null, FrameworkPropertyMetadataOptions.AffectsMeasure | FrameworkPropertyMetadataOptions.AffectsRender));
        public Geometry? Data { get => (Geometry?)GetValue(DataProperty); set => SetValue(DataProperty, value); }

        protected override Size MeasureOverride(Size availableSize)
        {
            if (Data?.Bounds is not { IsEmpty: false } bounds)
                return default;
            if (Stretch == Stretch.None)
                return new Size(Math.Max(0, bounds.Right), Math.Max(0, bounds.Bottom));
            var (x, y) = Controls.Viewbox.Scale(availableSize, bounds.Size, Stretch, Controls.StretchDirection.Both);
            return new Size(bounds.Width * x, bounds.Height * y);
        }

        protected override void OnRender(DrawingContext drawingContext)
        {
            if (Data is not { } data)
                return;
            if (Stretch == Stretch.None || data.Bounds is not { Width: > 0, Height: > 0 } bounds)
            {
                drawingContext.DrawGeometry(Fill, Pen, data);
                return;
            }

            var area = TileBrush.Fit(bounds.Size, new Rect(RenderSize), Stretch);
            double x = area.Width / bounds.Width, y = area.Height / bounds.Height;
            drawingContext.PushTransform(new MatrixTransform(x, 0, 0, y, area.X - bounds.X * x, area.Y - bounds.Y * y));
            drawingContext.DrawGeometry(Fill, null, data);
            drawingContext.Pop();
        }
    }

    public sealed class Rectangle : Shape
    {
        public double RadiusX { get; set; }
        public double RadiusY { get; set; }

        protected override void OnRender(DrawingContext drawingContext)
        {
            var area = new Rect(RenderSize);
            if (Stroke is not null)
                area = Rect.Inflate(area, -StrokeThickness / 2, -StrokeThickness / 2);
            drawingContext.DrawRoundedRectangle(Fill, Pen, area, RadiusX, RadiusY);
        }
    }

    public sealed class Ellipse : Shape
    {
        protected override void OnRender(DrawingContext drawingContext)
        {
            double line = Stroke is null ? 0 : StrokeThickness / 2;
            drawingContext.DrawEllipse(Fill, Pen, new Point(RenderSize.Width / 2, RenderSize.Height / 2), Math.Max(0, RenderSize.Width / 2 - line), Math.Max(0, RenderSize.Height / 2 - line));
        }
    }
}
