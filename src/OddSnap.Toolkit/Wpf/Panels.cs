using System.Collections;
using System.Windows.Markup;
using System.Windows.Media;

namespace System.Windows.Controls;

public enum Dock { Left, Top, Right, Bottom }
public enum Orientation { Horizontal, Vertical }

public sealed class UIElementCollection : IList<UIElement>, IList
{
    private readonly List<UIElement> _items = [];
    private readonly Action<UIElement> _added, _removed;

    internal UIElementCollection(Action<UIElement> added, Action<UIElement> removed) => (_added, _removed) = (added, removed);

    public int Count => _items.Count;
    public bool IsReadOnly => false;
    bool IList.IsFixedSize => false;
    bool ICollection.IsSynchronized => false;
    object ICollection.SyncRoot => this;

    public UIElement this[int index]
    {
        get => _items[index];
        set
        {
            RemoveAt(index);
            Insert(index, value);
        }
    }

    object? IList.this[int index] { get => this[index]; set => this[index] = (UIElement)value!; }

    public int Add(UIElement element)
    {
        Insert(Count, element);
        return Count - 1;
    }

    void ICollection<UIElement>.Add(UIElement element) => Add(element);
    int IList.Add(object? value) => Add((UIElement)value!);

    public void Insert(int index, UIElement element)
    {
        if (element.VisualParent is not null)
            throw new InvalidOperationException($"This {element.GetType().Name} is inside something else already.");
        _items.Insert(index, element);
        _added(element);
    }

    void IList.Insert(int index, object? value) => Insert(index, (UIElement)value!);

    public void RemoveAt(int index)
    {
        var element = _items[index];
        _items.RemoveAt(index);
        _removed(element);
    }

    public void RemoveRange(int index, int count)
    {
        for (int i = 0; i < count; i++)
            RemoveAt(index);
    }

    public bool Remove(UIElement element)
    {
        int index = _items.IndexOf(element);
        if (index >= 0)
            RemoveAt(index);
        return index >= 0;
    }

    void IList.Remove(object? value) => Remove((UIElement)value!);
    public void Clear() => RemoveRange(0, Count);
    public bool Contains(UIElement element) => _items.Contains(element);
    bool IList.Contains(object? value) => value is UIElement element && Contains(element);
    public int IndexOf(UIElement element) => _items.IndexOf(element);
    int IList.IndexOf(object? value) => value is UIElement element ? IndexOf(element) : -1;
    public void CopyTo(UIElement[] array, int index) => _items.CopyTo(array, index);
    void ICollection.CopyTo(Array array, int index) => ((ICollection)_items).CopyTo(array, index);
    public IEnumerator<UIElement> GetEnumerator() => _items.GetEnumerator();
    IEnumerator IEnumerable.GetEnumerator() => GetEnumerator();
}

[ContentProperty(nameof(Children))]
public abstract class Panel : FrameworkElement
{
    public static readonly DependencyProperty BackgroundProperty = DependencyProperty.Register("Background", typeof(Brush), typeof(Panel), new FrameworkPropertyMetadata(null, FrameworkPropertyMetadataOptions.AffectsRender)),
        ZIndexProperty = DependencyProperty.RegisterAttached("ZIndex", typeof(int), typeof(Panel), new PropertyMetadata(0, (d, _) => ((d as Visual)?.VisualParent as Panel)?.OrderChanged()));

    private Visual[]? _ordered;

    protected Panel() => Children = new UIElementCollection(
        added =>
        {
            _ordered = null;
            AddVisualChild(added);
            if (!IsItemsHost)
                AddLogicalChild(added);
        },
        removed =>
        {
            _ordered = null;
            RemoveVisualChild(removed);
            RemoveLogicalChild(removed);
        });

    /// <summary>What is in it belongs to a list, and not to this panel.</summary>
    internal bool IsItemsHost { get; set; }

    public UIElementCollection Children { get; }
    public Brush? Background { get => (Brush?)GetValue(BackgroundProperty); set => SetValue(BackgroundProperty, value); }
    public static void SetZIndex(UIElement element, int value) => element.SetValue(ZIndexProperty, value);
    public static int GetZIndex(UIElement element) => (int)element.GetValue(ZIndexProperty)!;

    protected override int VisualChildrenCount => Children.Count;
    protected override Visual GetVisualChild(int index) => Children[index];

    private void OrderChanged()
    {
        _ordered = null;
        Surface?.Redraw();
    }

    internal override IEnumerable<Visual> InDrawingOrder => _ordered ??= Children.Any(child => GetZIndex(child) != 0) ? [.. Children.OrderBy(GetZIndex)] : [.. Children];

    protected override void OnRender(DrawingContext drawingContext)
    {
        if (Background is { } background)
            drawingContext.DrawRectangle(background, null, new Rect(RenderSize));
    }

    private protected override bool HitTestCore(Point point) => Background is not null && new Rect(RenderSize).Contains(point);

    private protected static DependencyProperty Attached<T>(string name, Type owner, T value) =>
        DependencyProperty.RegisterAttached(name, typeof(T), owner, new FrameworkPropertyMetadata(value, FrameworkPropertyMetadataOptions.AffectsParentMeasure));
}

public class StackPanel : Panel
{
    public static readonly DependencyProperty OrientationProperty = DependencyProperty.Register("Orientation", typeof(Orientation), typeof(StackPanel), new FrameworkPropertyMetadata(Orientation.Vertical, FrameworkPropertyMetadataOptions.AffectsMeasure));
    public Orientation Orientation { get => (Orientation)GetValue(OrientationProperty)!; set => SetValue(OrientationProperty, value); }

    protected override Size MeasureOverride(Size availableSize)
    {
        bool across = Orientation == Orientation.Horizontal;
        double along = 0, wide = 0;
        var space = across ? new Size(double.PositiveInfinity, availableSize.Height) : new Size(availableSize.Width, double.PositiveInfinity);
        foreach (var child in Children)
        {
            child.Measure(space);
            var size = child.DesiredSize;
            along += across ? size.Width : size.Height;
            wide = Math.Max(wide, across ? size.Height : size.Width);
        }

        return across ? new Size(along, wide) : new Size(wide, along);
    }

    protected override Size ArrangeOverride(Size finalSize)
    {
        bool across = Orientation == Orientation.Horizontal;
        double at = 0;
        foreach (var child in Children)
        {
            var size = child.DesiredSize;
            child.Arrange(across ? new Rect(at, 0, size.Width, Math.Max(finalSize.Height, size.Height)) : new Rect(0, at, Math.Max(finalSize.Width, size.Width), size.Height));
            at += across ? size.Width : size.Height;
        }

        return finalSize;
    }
}

/// <summary>Lays out only what can be seen in WPF. The lists here are short enough to do all of it.</summary>
public sealed class VirtualizingStackPanel : StackPanel;

public sealed class WrapPanel : Panel
{
    public static readonly DependencyProperty OrientationProperty = DependencyProperty.Register("Orientation", typeof(Orientation), typeof(WrapPanel), new FrameworkPropertyMetadata(Orientation.Horizontal, FrameworkPropertyMetadataOptions.AffectsMeasure));
    public Orientation Orientation { get => (Orientation)GetValue(OrientationProperty)!; set => SetValue(OrientationProperty, value); }
    public double ItemWidth { get; set; } = double.NaN;
    public double ItemHeight { get; set; } = double.NaN;

    private List<(int Start, int End, double Length, double Thickness)> Lines(double limit)
    {
        bool across = Orientation == Orientation.Horizontal;
        var lines = new List<(int, int, double, double)>();
        int start = 0;
        double length = 0, thickness = 0;
        for (int i = 0; i < Children.Count; i++)
        {
            var size = Children[i].DesiredSize;
            double along = across ? double.IsNaN(ItemWidth) ? size.Width : ItemWidth : double.IsNaN(ItemHeight) ? size.Height : ItemHeight, wide = across ? size.Height : size.Width;
            if (i > start && length + along > limit + 0.01)
            {
                lines.Add((start, i, length, thickness));
                (start, length, thickness) = (i, 0, 0);
            }

            length += along;
            thickness = Math.Max(thickness, wide);
        }

        if (Children.Count > start)
            lines.Add((start, Children.Count, length, thickness));
        return lines;
    }

    protected override Size MeasureOverride(Size availableSize)
    {
        foreach (var child in Children)
            child.Measure(new Size(double.IsNaN(ItemWidth) ? availableSize.Width : ItemWidth, double.IsNaN(ItemHeight) ? availableSize.Height : ItemHeight));
        bool across = Orientation == Orientation.Horizontal;
        var lines = Lines(across ? availableSize.Width : availableSize.Height);
        double longest = lines.Select(line => line.Length).DefaultIfEmpty().Max(), all = lines.Sum(line => line.Thickness);
        return across ? new Size(longest, all) : new Size(all, longest);
    }

    protected override Size ArrangeOverride(Size finalSize)
    {
        bool across = Orientation == Orientation.Horizontal;
        double down = 0;
        foreach (var (start, end, _, thickness) in Lines(across ? finalSize.Width : finalSize.Height))
        {
            double at = 0;
            for (int i = start; i < end; i++)
            {
                var size = Children[i].DesiredSize;
                double along = across ? double.IsNaN(ItemWidth) ? size.Width : ItemWidth : double.IsNaN(ItemHeight) ? size.Height : ItemHeight;
                Children[i].Arrange(across ? new Rect(at, down, along, thickness) : new Rect(down, at, thickness, along));
                at += along;
            }

            down += thickness;
        }

        return finalSize;
    }
}

public sealed class DockPanel : Panel
{
    public static readonly DependencyProperty DockProperty = Attached("Dock", typeof(DockPanel), Dock.Left);
    public static void SetDock(UIElement element, Dock dock) => element.SetValue(DockProperty, dock);
    public static Dock GetDock(UIElement element) => (Dock)element.GetValue(DockProperty)!;
    public bool LastChildFill { get; set; } = true;

    protected override Size MeasureOverride(Size availableSize)
    {
        double usedWidth = 0, usedHeight = 0, width = 0, height = 0;
        foreach (var child in Children)
        {
            child.Measure(new Size(Math.Max(0, availableSize.Width - usedWidth), Math.Max(0, availableSize.Height - usedHeight)));
            var size = child.DesiredSize;
            if (GetDock(child) is Dock.Left or Dock.Right)
            {
                height = Math.Max(height, usedHeight + size.Height);
                usedWidth += size.Width;
            }
            else
            {
                width = Math.Max(width, usedWidth + size.Width);
                usedHeight += size.Height;
            }
        }

        return new Size(Math.Max(width, usedWidth), Math.Max(height, usedHeight));
    }

    protected override Size ArrangeOverride(Size finalSize)
    {
        double left = 0, top = 0, right = 0, bottom = 0;
        for (int i = 0; i < Children.Count; i++)
        {
            var child = Children[i];
            var size = child.DesiredSize;
            var rest = new Rect(left, top, Math.Max(0, finalSize.Width - left - right), Math.Max(0, finalSize.Height - top - bottom));
            if (i == Children.Count - 1 && LastChildFill)
            {
                child.Arrange(rest);
                break;
            }

            switch (GetDock(child))
            {
                case Dock.Left:
                    child.Arrange(new Rect(rest.X, rest.Y, size.Width, rest.Height));
                    left += size.Width;
                    break;
                case Dock.Right:
                    right += size.Width;
                    child.Arrange(new Rect(Math.Max(0, finalSize.Width - right), rest.Y, size.Width, rest.Height));
                    break;
                case Dock.Top:
                    child.Arrange(new Rect(rest.X, rest.Y, rest.Width, size.Height));
                    top += size.Height;
                    break;
                default:
                    bottom += size.Height;
                    child.Arrange(new Rect(rest.X, Math.Max(0, finalSize.Height - bottom), rest.Width, size.Height));
                    break;
            }
        }

        return finalSize;
    }
}

public class Canvas : Panel
{
    public static readonly DependencyProperty LeftProperty = Attached("Left", typeof(Canvas), double.NaN), TopProperty = Attached("Top", typeof(Canvas), double.NaN),
        RightProperty = Attached("Right", typeof(Canvas), double.NaN), BottomProperty = Attached("Bottom", typeof(Canvas), double.NaN);

    public static void SetLeft(UIElement element, double value) => element.SetValue(LeftProperty, value);
    public static void SetTop(UIElement element, double value) => element.SetValue(TopProperty, value);
    public static double GetLeft(UIElement element) => (double)element.GetValue(LeftProperty)!;
    public static double GetTop(UIElement element) => (double)element.GetValue(TopProperty)!;

    protected override Size MeasureOverride(Size availableSize)
    {
        foreach (var child in Children)
            child.Measure(new Size(double.PositiveInfinity, double.PositiveInfinity));
        return default;
    }

    protected override Size ArrangeOverride(Size finalSize)
    {
        foreach (var child in Children)
        {
            double left = GetLeft(child), top = GetTop(child), right = (double)child.GetValue(RightProperty)!, bottom = (double)child.GetValue(BottomProperty)!;
            var size = child.DesiredSize;
            child.Arrange(new Rect(new Point(!double.IsNaN(left) ? left : double.IsNaN(right) ? 0 : finalSize.Width - right - size.Width,
                !double.IsNaN(top) ? top : double.IsNaN(bottom) ? 0 : finalSize.Height - bottom - size.Height), size));
        }

        return finalSize;
    }
}

public abstract class DefinitionBase : DependencyObject
{
    internal Grid? Grid { get; set; }
    internal abstract GridLength Length { get; }
    internal abstract double Min { get; }
    internal abstract double Max { get; }

    /// <summary>What the content needs, and what it gets in the end.</summary>
    internal double Wanted, Size, Offset;

    public string Name { get; set; } = "";

    private protected static DependencyProperty Property<T>(string name, Type owner, T value) =>
        DependencyProperty.Register(name, typeof(T), owner, new PropertyMetadata(value, (d, _) => ((DefinitionBase)d).Grid?.InvalidateMeasure()));
}

public sealed class ColumnDefinition : DefinitionBase
{
    public static readonly DependencyProperty WidthProperty = Property("Width", typeof(ColumnDefinition), new GridLength(1, GridUnitType.Star)), MinWidthProperty = Property("MinWidth", typeof(ColumnDefinition), 0.0), MaxWidthProperty = Property("MaxWidth", typeof(ColumnDefinition), double.PositiveInfinity);
    public GridLength Width { get => (GridLength)GetValue(WidthProperty)!; set => SetValue(WidthProperty, value); }
    public double MinWidth { get => (double)GetValue(MinWidthProperty)!; set => SetValue(MinWidthProperty, value); }
    public double MaxWidth { get => (double)GetValue(MaxWidthProperty)!; set => SetValue(MaxWidthProperty, value); }
    public double ActualWidth => Size;
    internal override GridLength Length => Width;
    internal override double Min => MinWidth;
    internal override double Max => Math.Max(MinWidth, MaxWidth);
}

public sealed class RowDefinition : DefinitionBase
{
    public static readonly DependencyProperty HeightProperty = Property("Height", typeof(RowDefinition), new GridLength(1, GridUnitType.Star)), MinHeightProperty = Property("MinHeight", typeof(RowDefinition), 0.0), MaxHeightProperty = Property("MaxHeight", typeof(RowDefinition), double.PositiveInfinity);
    public GridLength Height { get => (GridLength)GetValue(HeightProperty)!; set => SetValue(HeightProperty, value); }
    public double MinHeight { get => (double)GetValue(MinHeightProperty)!; set => SetValue(MinHeightProperty, value); }
    public double MaxHeight { get => (double)GetValue(MaxHeightProperty)!; set => SetValue(MaxHeightProperty, value); }
    public double ActualHeight => Size;
    internal override GridLength Length => Height;
    internal override double Min => MinHeight;
    internal override double Max => Math.Max(MinHeight, MaxHeight);
}

public class DefinitionCollection<T>(Grid grid) : Collections.ObjectModel.Collection<T> where T : DefinitionBase
{
    protected override void InsertItem(int index, T item)
    {
        base.InsertItem(index, item);
        item.Grid = grid;
        grid.InvalidateMeasure();
    }

    protected override void SetItem(int index, T item)
    {
        base.SetItem(index, item);
        item.Grid = grid;
        grid.InvalidateMeasure();
    }

    protected override void RemoveItem(int index)
    {
        base.RemoveItem(index);
        grid.InvalidateMeasure();
    }

    protected override void ClearItems()
    {
        base.ClearItems();
        grid.InvalidateMeasure();
    }
}

public sealed class ColumnDefinitionCollection(Grid grid) : DefinitionCollection<ColumnDefinition>(grid);
public sealed class RowDefinitionCollection(Grid grid) : DefinitionCollection<RowDefinition>(grid);

public class Grid : Panel
{
    public static readonly DependencyProperty RowProperty = Attached("Row", typeof(Grid), 0), ColumnProperty = Attached("Column", typeof(Grid), 0),
        RowSpanProperty = Attached("RowSpan", typeof(Grid), 1), ColumnSpanProperty = Attached("ColumnSpan", typeof(Grid), 1);

    public static void SetRow(UIElement element, int value) => element.SetValue(RowProperty, value);
    public static void SetColumn(UIElement element, int value) => element.SetValue(ColumnProperty, value);
    public static void SetRowSpan(UIElement element, int value) => element.SetValue(RowSpanProperty, value);
    public static void SetColumnSpan(UIElement element, int value) => element.SetValue(ColumnSpanProperty, value);
    public static int GetRow(UIElement element) => (int)element.GetValue(RowProperty)!;
    public static int GetColumn(UIElement element) => (int)element.GetValue(ColumnProperty)!;

    private readonly ColumnDefinition _onlyColumn = new();
    private readonly RowDefinition _onlyRow = new();

    public Grid() => (ColumnDefinitions, RowDefinitions) = (new(this), new(this));
    public ColumnDefinitionCollection ColumnDefinitions { get; }
    public RowDefinitionCollection RowDefinitions { get; }

    private DefinitionBase[] Columns => ColumnDefinitions.Count > 0 ? [.. ColumnDefinitions] : [_onlyColumn];
    private DefinitionBase[] Rows => RowDefinitions.Count > 0 ? [.. RowDefinitions] : [_onlyRow];

    private static (int Start, int End) Place(UIElement child, DependencyProperty at, DependencyProperty span, int count)
    {
        int start = Math.Min((int)child.GetValue(at)!, count - 1);
        return (start, Math.Min(count, start + Math.Max(1, (int)child.GetValue(span)!)));
    }

    /// <summary>With no end of space, a share of it means as much as the content needs.</summary>
    private static bool IsStar(DefinitionBase definition, bool endless) => definition.Length.IsStar && !endless;

    private static void Prepare(DefinitionBase[] definitions)
    {
        foreach (var definition in definitions)
            definition.Wanted = definition.Length.IsAbsolute ? Math.Clamp(definition.Length.Value, definition.Min, definition.Max) : definition.Min;
    }

    /// <summary>Gives the shares what the others leave.</summary>
    private static void Share(DefinitionBase[] definitions, double space, bool endless)
    {
        var open = new List<DefinitionBase>();
        double left = space;
        foreach (var definition in definitions)
        {
            if (IsStar(definition, endless))
                open.Add(definition);
            else
                left -= definition.Size = definition.Wanted;
        }

        // One that is at its limit leaves more, or less, to the rest.
        while (open.Count > 0)
        {
            double weights = open.Sum(definition => definition.Length.Value), rest = Math.Max(0, left);
            double Ideal(DefinitionBase definition) => weights <= 0 ? 0 : rest * definition.Length.Value / weights;
            double over = 0, under = 0;
            foreach (var definition in open)
            {
                double ideal = Ideal(definition);
                over += Math.Max(0, ideal - definition.Max);
                under += Math.Max(0, definition.Min - ideal);
            }

            if (over == 0 && under == 0)
            {
                foreach (var definition in open)
                    definition.Size = Ideal(definition);
                return;
            }

            foreach (var definition in open.ToArray())
            {
                double ideal = Ideal(definition);
                if (over >= under ? ideal <= definition.Max : ideal >= definition.Min)
                    continue;
                definition.Size = over >= under ? definition.Max : definition.Min;
                left -= definition.Size;
                open.Remove(definition);
            }
        }
    }

    private static void Need(DefinitionBase[] definitions, int start, int end, double wanted, bool endless)
    {
        if (end - start == 1)
        {
            if (!definitions[start].Length.IsAbsolute)
                definitions[start].Wanted = Math.Max(definitions[start].Wanted, Math.Min(wanted, definitions[start].Max));
            return;
        }

        // Something over several: those that fit their content grow together until it fits.
        var span = definitions[start..end];
        double missing = wanted - span.Sum(definition => definition.Wanted);
        if (missing <= 0 || span.Any(definition => IsStar(definition, endless)))
        {
            if (missing > 0 && span.FirstOrDefault(definition => IsStar(definition, endless)) is { } star)
                star.Wanted = Math.Max(star.Wanted, star.Wanted + missing);
            return;
        }

        var growing = span.Where(definition => !definition.Length.IsAbsolute && definition.Wanted < definition.Max).ToArray();
        foreach (var definition in growing)
            definition.Wanted = Math.Min(definition.Max, definition.Wanted + missing / growing.Length);
    }

    protected override Size MeasureOverride(Size availableSize)
    {
        DefinitionBase[] columns = Columns, rows = Rows;
        bool endlessWidth = double.IsInfinity(availableSize.Width), endlessHeight = double.IsInfinity(availableSize.Height);
        Prepare(columns);
        Prepare(rows);

        var children = Children.Select(child => (Child: child, Column: Place(child, ColumnProperty, ColumnSpanProperty, columns.Length), Row: Place(child, RowProperty, RowSpanProperty, rows.Length))).ToArray();
        static bool Any(DefinitionBase[] definitions, (int Start, int End) place, Func<DefinitionBase, bool> test) => definitions[place.Start..place.End].Any(test);

        // Widths first, as text gets its height from them. Those that fit their content come before the shares of the rest.
        foreach (bool stars in new[] { false, true })
        {
            if (stars)
                Share(columns, availableSize.Width, endlessWidth);
            foreach (var (child, column, row) in children)
            {
                if (Any(columns, column, definition => IsStar(definition, endlessWidth)) != stars)
                    continue;
                bool fits = Any(columns, column, definition => !definition.Length.IsAbsolute) && !stars;
                double width = fits ? double.PositiveInfinity : columns[column.Start..column.End].Sum(definition => stars ? definition.Size : definition.Wanted);
                // The height isn't known for shares until everything else is.
                double height = Any(rows, row, definition => !definition.Length.IsAbsolute) ? double.PositiveInfinity : rows[row.Start..row.End].Sum(definition => definition.Wanted);
                if (fits && double.IsInfinity(height) && !endlessHeight && row.End - row.Start == rows.Length)
                    height = availableSize.Height;
                child.Measure(new Size(width, height));
                Need(columns, column.Start, column.End, child.DesiredSize.Width, endlessWidth);
                if (!Any(rows, row, definition => IsStar(definition, endlessHeight)))
                    Need(rows, row.Start, row.End, child.DesiredSize.Height, endlessHeight);
            }
        }

        Share(rows, availableSize.Height, endlessHeight);
        foreach (var (child, column, row) in children)
        {
            if (!Any(rows, row, definition => IsStar(definition, endlessHeight)))
                continue;
            bool fits = !Any(columns, column, definition => IsStar(definition, endlessWidth)) && Any(columns, column, definition => !definition.Length.IsAbsolute);
            double width = fits ? double.PositiveInfinity : columns[column.Start..column.End].Sum(definition => IsStar(definition, endlessWidth) ? definition.Size : definition.Wanted);
            child.Measure(new Size(width, rows[row.Start..row.End].Sum(definition => definition.Size)));
            Need(columns, column.Start, column.End, child.DesiredSize.Width, endlessWidth);
            Need(rows, row.Start, row.End, child.DesiredSize.Height, endlessHeight);
        }

        return new Size(columns.Sum(definition => definition.Wanted), rows.Sum(definition => definition.Wanted));
    }

    private void Settle(DefinitionBase[] definitions, double space)
    {
        Share(definitions, space, endless: false);
        double scale = PixelScale, at = 0;
        foreach (var definition in definitions)
        {
            definition.Offset = UseLayoutRounding ? Math.Round(at * scale) / scale : at;
            at += definition.Size;
            definition.Size = (UseLayoutRounding ? Math.Round(at * scale) / scale : at) - definition.Offset;
        }
    }

    protected override Size ArrangeOverride(Size finalSize)
    {
        DefinitionBase[] columns = Columns, rows = Rows;
        Settle(columns, finalSize.Width);
        Settle(rows, finalSize.Height);
        foreach (var child in Children)
        {
            var (left, right) = Place(child, ColumnProperty, ColumnSpanProperty, columns.Length);
            var (top, bottom) = Place(child, RowProperty, RowSpanProperty, rows.Length);
            child.Arrange(new Rect(columns[left].Offset, rows[top].Offset, columns[left..right].Sum(definition => definition.Size), rows[top..bottom].Sum(definition => definition.Size)));
        }

        return finalSize;
    }
}
