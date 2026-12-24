using System.Windows.Controls;
using System.Windows.Data;
using System.Windows.Documents;
using System.Windows.Input;
using System.Windows.Markup;
using System.Windows.Media;

namespace System.Windows;

public delegate void RequestBringIntoViewEventHandler(object sender, RoutedEventArgs e);
public delegate void ContextMenuEventHandler(object sender, ContextMenuEventArgs e);
public sealed class ContextMenuEventArgs : RoutedEventArgs;

public class FrameworkElement : UIElement
{
    private const FrameworkPropertyMetadataOptions Measures = FrameworkPropertyMetadataOptions.AffectsMeasure;

    private static DependencyProperty Property<T>(string name, T value, FrameworkPropertyMetadataOptions options = 0, PropertyChangedCallback? changed = null) =>
        DependencyProperty.Register(name, typeof(T), typeof(FrameworkElement), new FrameworkPropertyMetadata(value, options, changed));

    public static readonly DependencyProperty WidthProperty = Property("Width", double.NaN, Measures), HeightProperty = Property("Height", double.NaN, Measures),
        MinWidthProperty = Property("MinWidth", 0.0, Measures), MinHeightProperty = Property("MinHeight", 0.0, Measures),
        MaxWidthProperty = Property("MaxWidth", double.PositiveInfinity, Measures), MaxHeightProperty = Property("MaxHeight", double.PositiveInfinity, Measures),
        MarginProperty = Property("Margin", default(Thickness), Measures),
        HorizontalAlignmentProperty = Property("HorizontalAlignment", HorizontalAlignment.Stretch, FrameworkPropertyMetadataOptions.AffectsArrange),
        VerticalAlignmentProperty = Property("VerticalAlignment", VerticalAlignment.Stretch, FrameworkPropertyMetadataOptions.AffectsArrange),
        FlowDirectionProperty = Property("FlowDirection", FlowDirection.LeftToRight, FrameworkPropertyMetadataOptions.Inherits | Measures | FrameworkPropertyMetadataOptions.AffectsArrange | FrameworkPropertyMetadataOptions.AffectsRender),
        LanguageProperty = Property("Language", XmlLanguage.GetLanguage("en-US"), FrameworkPropertyMetadataOptions.Inherits),
        UseLayoutRoundingProperty = Property("UseLayoutRounding", true, FrameworkPropertyMetadataOptions.Inherits | Measures),
        LayoutTransformProperty = Property<Transform?>("LayoutTransform", null, Measures),
        DataContextProperty = Property<object?>("DataContext", null, FrameworkPropertyMetadataOptions.Inherits, (d, _) => ((FrameworkElement)d).RaiseSurroundingsChanged()),
        TagProperty = Property<object?>("Tag", null), NameProperty = Property("Name", ""), CursorProperty = Property<Cursor?>("Cursor", null), ForceCursorProperty = Property("ForceCursor", false),
        ToolTipProperty = Property<object?>("ToolTip", null), ContextMenuProperty = Property<ContextMenu?>("ContextMenu", null),
        StyleProperty = Property<Style?>("Style", null, 0, (d, _) => ((FrameworkElement)d).UpdateStyle()),
        FocusVisualStyleProperty = Property<Style?>("FocusVisualStyle", new Style());

    public static readonly RoutedEvent LoadedEvent = EventManager.RegisterRoutedEvent("Loaded", RoutingStrategy.Direct, typeof(FrameworkElement)),
        UnloadedEvent = EventManager.RegisterRoutedEvent("Unloaded", RoutingStrategy.Direct, typeof(FrameworkElement)),
        SizeChangedEvent = EventManager.RegisterRoutedEvent("SizeChanged", RoutingStrategy.Direct, typeof(FrameworkElement)),
        ContextMenuOpeningEvent = EventManager.RegisterRoutedEvent("ContextMenuOpening", RoutingStrategy.Bubble, typeof(FrameworkElement));

    public event RoutedEventHandler Loaded { add => AddHandler(LoadedEvent, value); remove => RemoveHandler(LoadedEvent, value); }
    public event RoutedEventHandler Unloaded { add => AddHandler(UnloadedEvent, value); remove => RemoveHandler(UnloadedEvent, value); }
    public event SizeChangedEventHandler SizeChanged { add => AddHandler(SizeChangedEvent, value); remove => RemoveHandler(SizeChangedEvent, value); }
    public event ContextMenuEventHandler ContextMenuOpening { add => AddHandler(ContextMenuOpeningEvent, value); remove => RemoveHandler(ContextMenuOpeningEvent, value); }

    public double Width { get => (double)GetValue(WidthProperty)!; set => SetValue(WidthProperty, value); }
    public double Height { get => (double)GetValue(HeightProperty)!; set => SetValue(HeightProperty, value); }
    public double MinWidth { get => (double)GetValue(MinWidthProperty)!; set => SetValue(MinWidthProperty, value); }
    public double MinHeight { get => (double)GetValue(MinHeightProperty)!; set => SetValue(MinHeightProperty, value); }
    public double MaxWidth { get => (double)GetValue(MaxWidthProperty)!; set => SetValue(MaxWidthProperty, value); }
    public double MaxHeight { get => (double)GetValue(MaxHeightProperty)!; set => SetValue(MaxHeightProperty, value); }
    public Thickness Margin { get => (Thickness)GetValue(MarginProperty)!; set => SetValue(MarginProperty, value); }
    public HorizontalAlignment HorizontalAlignment { get => (HorizontalAlignment)GetValue(HorizontalAlignmentProperty)!; set => SetValue(HorizontalAlignmentProperty, value); }
    public VerticalAlignment VerticalAlignment { get => (VerticalAlignment)GetValue(VerticalAlignmentProperty)!; set => SetValue(VerticalAlignmentProperty, value); }
    public FlowDirection FlowDirection { get => (FlowDirection)GetValue(FlowDirectionProperty)!; set => SetValue(FlowDirectionProperty, value); }
    public XmlLanguage Language { get => (XmlLanguage)GetValue(LanguageProperty)!; set => SetValue(LanguageProperty, value); }
    public bool UseLayoutRounding { get => (bool)GetValue(UseLayoutRoundingProperty)!; set => SetValue(UseLayoutRoundingProperty, value); }
    public Transform? LayoutTransform { get => (Transform?)GetValue(LayoutTransformProperty); set => SetValue(LayoutTransformProperty, value); }
#nullable disable annotations // as in WPF
    public object DataContext { get => GetValue(DataContextProperty); set => SetValue(DataContextProperty, value); }
    public object Tag { get => GetValue(TagProperty); set => SetValue(TagProperty, value); }
#nullable restore annotations
    public string Name { get => (string)GetValue(NameProperty)!; set => SetValue(NameProperty, value); }
    public Cursor? Cursor { get => (Cursor?)GetValue(CursorProperty); set => SetValue(CursorProperty, value); }
    public bool ForceCursor { get => (bool)GetValue(ForceCursorProperty)!; set => SetValue(ForceCursorProperty, value); }
    public object? ToolTip { get => GetValue(ToolTipProperty); set => SetValue(ToolTipProperty, value); }
    public ContextMenu? ContextMenu { get => (ContextMenu?)GetValue(ContextMenuProperty); set => SetValue(ContextMenuProperty, value); }
    public Style? Style { get => (Style?)GetValue(StyleProperty); set => SetValue(StyleProperty, value); }
    public Style? FocusVisualStyle { get => (Style?)GetValue(FocusVisualStyleProperty); set => SetValue(FocusVisualStyleProperty, value); }

    public double ActualWidth => RenderSize.Width;
    public double ActualHeight => RenderSize.Height;
    public bool IsLoaded { get; private set; }
    public bool IsInitialized { get; internal set; } = true;
    public FrameworkElement? TemplatedParent { get; internal set; }
    internal virtual double FocusRadius => 4;

    // The tree. Something inside a control belongs to the control, not to the parts its template puts around it.

    private readonly List<FrameworkElement> _logicalChildren = [];
    private FrameworkElement? _inheritsFrom;

#nullable disable annotations // as in WPF
    public DependencyObject Parent { get; private set; }
#nullable restore annotations
    internal IReadOnlyList<FrameworkElement> LogicalChildren => _logicalChildren;
    internal override DependencyObject? InheritanceParent => _inheritsFrom;
    internal override UIElement? RouteParent => VisualParent as UIElement ?? Parent as UIElement;

    internal override IEnumerable<DependencyObject> InheritanceChildren
    {
        get
        {
            foreach (var child in _logicalChildren)
                yield return child;
            for (int i = 0; i < VisualChildrenCount; i++)
                if (GetVisualChild(i) is FrameworkElement { Parent: null } child)
                    yield return child;
        }
    }

    protected internal void AddLogicalChild(object? child)
    {
        if (child is not FrameworkElement element)
            return;
        if (element.Parent is not null && element.Parent != this)
            throw new InvalidOperationException($"This {element.GetType().Name} is inside something else already.");
        element.Parent = this;
        _logicalChildren.Add(element);
        element.UpdateInheritance();
    }

    protected internal void RemoveLogicalChild(object? child)
    {
        if (child is not FrameworkElement element || element.Parent != this)
            return;
        element.Parent = null;
        _logicalChildren.Remove(element);
        element.UpdateInheritance();
    }

    private protected override void OnVisualParentChanged(Visual? before)
    {
        UpdateInheritance();
        base.OnVisualParentChanged(before);
        SurfaceChanged();
    }

    private void UpdateInheritance()
    {
        var parent = Parent as FrameworkElement ?? VisualParent as FrameworkElement;
        if (parent == _inheritsFrom)
            return;
        var before = _inheritsFrom;
        _inheritsFrom = parent;
        InheritFrom(before, parent);
        RefreshResources();
    }

    /// <summary>For something that opens over an element without being part of it.</summary>
    internal void InheritFromElement(FrameworkElement? element)
    {
        if (element == _inheritsFrom)
            return;
        var before = _inheritsFrom;
        _inheritsFrom = element;
        InheritFrom(before, element);
        RefreshResources();
    }

    internal virtual ContextMenu? DefaultContextMenu => null;

    /// <summary>Raised when what is around the element, or its data, became another.</summary>
    internal event Action? SurroundingsChanged;
    private void RaiseSurroundingsChanged() => SurroundingsChanged?.Invoke();

    // Loaded and unloaded

    /// <summary>It came into a window that is on the screen, or left it.</summary>
    internal void SurfaceChanged()
    {
        bool shown = Surface?.Root.SurfaceIsShown == true;
        if (shown && !IsLoaded && !_loadIsPosted)
        {
            _loadIsPosted = true;
            Dispatcher.BeginInvoke(() =>
            {
                _loadIsPosted = false;
                if (IsLoaded || Surface?.Root.SurfaceIsShown != true)
                    return;
                IsLoaded = true;
                RaiseEvent(new RoutedEventArgs(LoadedEvent));
            }, Threading.DispatcherPriority.Loaded);
        }
        else if (!shown && IsLoaded)
        {
            IsLoaded = false;
            RaiseEvent(new RoutedEventArgs(UnloadedEvent));
        }

        for (int i = 0; i < VisualChildrenCount; i++)
            (GetVisualChild(i) as FrameworkElement)?.SurfaceChanged();
    }

    private bool _loadIsPosted;

    // Resources and styles

    private ResourceDictionary? _resources;
    private List<ResourceReference>? _references;
    private Style? _style, _systemStyle;
    private AppliedSetters? _applied, _systemApplied;
    private bool _styleWasLooked;

    public ResourceDictionary Resources
    {
        get
        {
            if (_resources is null)
                Resources = [];
            return _resources!;
        }
        set
        {
            if (_resources is not null)
                _resources.Changed -= RefreshResources;
            _resources = value;
            _resources.Changed += RefreshResources;
            RefreshResources();
        }
    }

    internal void AddResourceReference(ResourceReference reference) => (_references ??= []).Add(reference);
    internal void RemoveResourceReference(ResourceReference reference) => _references?.Remove(reference);

    public object? TryFindResource(object key)
    {
        for (var element = this; element is not null; element = element._inheritsFrom)
        {
            if (element._resources is not null && element._resources.TryFind(key, out var value) || element._style is not null && FindIn(element._style, key, out value))
                return value;
            // What a template has is there for the elements it made.
            if (element.TemplatedParent is { } templated && element.VisualParent == templated && templated.TemplateResources is { } resources && resources.TryFind(key, out value))
                return value;
        }

        return Application.FindShared(key);

        static bool FindIn(Style? style, object key, out object? value)
        {
            for (; style is not null; style = style.BasedOn)
                if (style.Resources.TryFind(key, out value))
                    return true;
            value = null;
            return false;
        }
    }

    internal virtual ResourceDictionary? TemplateResources => null;
    public object FindResource(object key) => TryFindResource(key) ?? throw new KeyNotFoundException($"There is no resource '{key}'.");
    public void SetResourceReference(DependencyProperty property, object key) => SetValue(property, new ResourceReference(key));
    public void SetBinding(DependencyProperty property, BindingBase binding) => SetValue(property, binding.Create());

    internal void RefreshResources()
    {
        if (_references is not null)
            foreach (var reference in _references.ToArray())
                reference.Update();
        if (_styleWasLooked)
            UpdateStyle();
        RaiseSurroundingsChanged();
        foreach (var child in InheritanceChildren.ToArray())
            (child as FrameworkElement)?.RefreshResources();
    }

    private Style? FindStyle()
    {
        if (IsSet(StyleProperty))
            return Style;
        // Inside a template, only controls take the styles of the app for their type.
        for (var element = this; element is not null; element = element._inheritsFrom)
        {
            if (element._resources is not null && element._resources.TryFind(GetType(), out var found))
                return found as Style;
            if (element.TemplatedParent is not null && this is not Control)
                return null;
        }

        return Application.FindOwn(GetType()) as Style;
    }

    private void UpdateStyle()
    {
        _styleWasLooked = true;
        var system = SystemLook.StyleFor(GetType());
        if (system != _systemStyle)
        {
            _systemApplied?.Remove();
            _systemApplied = Apply(_systemStyle = system, ValueLayer.SystemStyle, ValueLayer.SystemStyleTrigger);
        }

        var style = FindStyle();
        if (style == _style)
            return;
        _applied?.Remove();
        _applied = Apply(_style = style, ValueLayer.Style, ValueLayer.StyleTrigger);
        OnStyleChanged();
    }

    private protected virtual void OnStyleChanged() { }

    private AppliedSetters? Apply(Style? style, ValueLayer plain, ValueLayer triggered)
    {
        return style is null ? null : AppliedSetters.Of(this, style, plain, triggered);
    }

    internal void EnsureStyle()
    {
        if (!_styleWasLooked)
            UpdateStyle();
    }

    // Templates

    public virtual bool ApplyTemplate() => false;
    public virtual void OnApplyTemplate() { }
    internal virtual TemplateContent? TemplateContentOf(FrameworkTemplate template) => null;

    /// <summary>The names in the XAML that this element is the top of.</summary>
    internal Dictionary<string, object>? NameScope { get; set; }

    public object? FindName(string name)
    {
        for (var element = this; element is not null; element = element._inheritsFrom)
            if (element.NameScope?.GetValueOrDefault(name) is { } found)
                return found;
        return null;
    }

    public void BringIntoView() => BringIntoView(new Rect(RenderSize));

    public void BringIntoView(Rect area)
    {
        for (var parent = VisualParent; parent is not null; parent = parent.VisualParent)
            if (parent is ScrollViewer viewer)
                viewer.MakeVisible(this, area);
    }

    // From right to left. As in WPF, the whole window is turned round then, so that nothing else has to know about it:
    // only what differs from the element around it is turned back. Text turns back what it draws.

    internal bool IsRightToLeft => FlowDirection == FlowDirection.RightToLeft;

    /// <summary>The window itself stays as it is, because the system knows it that way.</summary>
    internal override bool IsTurned => VisualParent is not null && IsRightToLeft != (VisualParent is FrameworkElement { VisualParent: not null, IsRightToLeft: true });

    /// <summary>What is drawn until the next Pop can be read, with 0 at the left of the screen.</summary>
    private protected void PushReadable(DrawingContext context) =>
        context.PushTransform(IsRightToLeft ? new MatrixTransform(-1, 0, 0, 1, RenderSize.Width, 0) : null);

    /// <summary>From the coordinates of the element to those for text, and back.</summary>
    private protected Point Readable(Point point) => IsRightToLeft ? new Point(RenderSize.Width - point.X, point.Y) : point;

    /// <summary>Left means where reading starts, except here.</summary>
    private protected TextAlignment OnScreen(TextAlignment alignment) => !IsRightToLeft ? alignment : alignment switch
    {
        TextAlignment.Left => TextAlignment.Right,
        TextAlignment.Right => TextAlignment.Left,
        _ => alignment
    };

    /// <summary>The arrow key that goes the same way through what is read: on is to the left here.</summary>
    private protected Key AsRead(Key key) => !IsRightToLeft ? key : key switch { Key.Left => Key.Right, Key.Right => Key.Left, _ => key };

    // Layout

    private Size _unclipped;
    private Size _sizeBefore;

    internal override double LayoutScale => LayoutTransform is ScaleTransform scale ? scale.ScaleX : 1;

    private double Round(double value) => double.IsInfinity(value) || double.IsNaN(value) ? value : Math.Round(value * PixelScale) / PixelScale;
    private double RoundUp(double value) => double.IsInfinity(value) ? value : Math.Ceiling(Math.Round(value * PixelScale, 6)) / PixelScale;
    internal double PixelScale => Surface?.Scale ?? 1;

    private protected virtual (double MinWidth, double MaxWidth, double MinHeight, double MaxHeight) Limits
    {
        get
        {
            static (double, double) For(double size, double min, double max)
            {
                double low = double.IsNaN(size) ? 0 : size, high = double.IsNaN(size) ? double.PositiveInfinity : size;
                return (Math.Max(Math.Min(max, low), min), Math.Max(Math.Min(high, max), min));
            }

            var (minWidth, maxWidth) = For(Width, MinWidth, MaxWidth);
            var (minHeight, maxHeight) = For(Height, MinHeight, MaxHeight);
            return (minWidth, maxWidth, minHeight, maxHeight);
        }
    }

    protected sealed override Size MeasureCore(Size available)
    {
        EnsureStyle();
        ApplyTemplate();
        var margin = Margin;
        double scale = LayoutScale, marginWidth = margin.Left + margin.Right, marginHeight = margin.Top + margin.Bottom;
        var limits = Limits;
        var space = new Size(Math.Clamp(Math.Max(0, available.Width - marginWidth) / scale, limits.MinWidth, limits.MaxWidth),
            Math.Clamp(Math.Max(0, available.Height - marginHeight) / scale, limits.MinHeight, limits.MaxHeight));
        var wanted = MeasureOverride(space);
        wanted = new Size(Math.Max(wanted.Width, limits.MinWidth), Math.Max(wanted.Height, limits.MinHeight));
        if (UseLayoutRounding)
            wanted = new Size(RoundUp(wanted.Width), RoundUp(wanted.Height));
        _unclipped = wanted;
        double width = Math.Min(wanted.Width, limits.MaxWidth) * scale + marginWidth, height = Math.Min(wanted.Height, limits.MaxHeight) * scale + marginHeight;
        return new Size(Math.Max(0, Math.Min(width, available.Width)), Math.Max(0, Math.Min(height, available.Height)));
    }

    protected sealed override void ArrangeCore(Rect slot)
    {
        var margin = Margin;
        double scale = LayoutScale;
        var client = new Size(Math.Max(0, slot.Width - margin.Left - margin.Right), Math.Max(0, slot.Height - margin.Top - margin.Bottom));
        double width = client.Width / scale, height = client.Height / scale;
        var limits = Limits;
        if (width < _unclipped.Width || HorizontalAlignment != HorizontalAlignment.Stretch)
            width = _unclipped.Width;
        if (height < _unclipped.Height || VerticalAlignment != VerticalAlignment.Stretch)
            height = _unclipped.Height;
        width = Math.Min(width, Math.Max(_unclipped.Width, limits.MaxWidth));
        height = Math.Min(height, Math.Max(_unclipped.Height, limits.MaxHeight));
        if (UseLayoutRounding)
            (width, height) = (Round(width), Round(height));

        var used = ArrangeOverride(new Size(width, height));
        RenderSize = used;
        var shown = new Size(Math.Min(used.Width, limits.MaxWidth) * scale, Math.Min(used.Height, limits.MaxHeight) * scale);
        double x = slot.X + margin.Left + Align(HorizontalAlignment == HorizontalAlignment.Stretch && shown.Width > client.Width ? HorizontalAlignment.Left : HorizontalAlignment, client.Width - shown.Width),
            y = slot.Y + margin.Top + Align(VerticalAlignment == VerticalAlignment.Stretch && shown.Height > client.Height ? HorizontalAlignment.Left : (HorizontalAlignment)VerticalAlignment, client.Height - shown.Height);
        Offset = UseLayoutRounding ? new Vector(Round(x), Round(y)) : new Vector(x, y);

        // More than there is room for is cut off, where the space ends and not where the element does.
        bool tooWide = shown.Width > client.Width + 0.01 || used.Width > limits.MaxWidth + 0.01, tooHigh = shown.Height > client.Height + 0.01 || used.Height > limits.MaxHeight + 0.01;
        if (!tooWide && !tooHigh)
        {
            LayoutClip = null;
            return;
        }

        double left = Math.Max(0, (slot.X + margin.Left - Offset.X) / scale), top = Math.Max(0, (slot.Y + margin.Top - Offset.Y) / scale);
        LayoutClip = new Rect(tooWide ? left : -100_000, tooHigh ? top : -100_000,
            tooWide ? Math.Min(client.Width / scale, limits.MaxWidth) : 200_000, tooHigh ? Math.Min(client.Height / scale, limits.MaxHeight) : 200_000);
        if (IsTurned && LayoutClip is { } clip)
            LayoutClip = clip with { X = used.Width - clip.Right };
    }

    private static double Align(HorizontalAlignment alignment, double free) => alignment switch
    {
        HorizontalAlignment.Left => 0,
        HorizontalAlignment.Right => free,
        _ => free / 2
    };

    protected virtual Size MeasureOverride(Size availableSize) => default;
    protected virtual Size ArrangeOverride(Size finalSize) => finalSize;

    private protected override void OnRenderSizeChanged(Size before)
    {
        _sizeBefore = before;
        Surface?.WasResized(this);
    }

    internal void RaiseSizeChanged() => RaiseEvent(new SizeChangedEventArgs(_sizeBefore, RenderSize) { RoutedEvent = SizeChangedEvent });

    protected override void OnPropertyChanged(DependencyPropertyChangedEventArgs e)
    {
        base.OnPropertyChanged(e);
        if (e.Property == LayoutTransformProperty && e.NewValue is Freezable { IsFrozen: false } transform)
            transform.Changed += (_, _) => InvalidateMeasure();
    }
}

public static class LogicalTreeHelper
{
    public static DependencyObject? GetParent(DependencyObject element) => element switch
    {
        FrameworkElement framework => framework.Parent,
        TextElement text => text.Parent,
        _ => null
    };

    public static Collections.IEnumerable GetChildren(DependencyObject element) => element switch
    {
        TextBlock text => text.Inlines.Cast<object>().Concat(text.LogicalChildren).ToArray(),
        Span span => span.Inlines.ToArray(),
        FrameworkElement framework => framework.LogicalChildren.ToArray(),
        _ => Array.Empty<object>()
    };
}
