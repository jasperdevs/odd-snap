using System.Collections;
using System.Windows.Controls.Primitives;
using System.Windows.Input;
using System.Windows.Markup;
using System.Windows.Media;
using System.Windows.Threading;

namespace System.Windows.Controls
{
    public enum SelectionMode { Single, Multiple, Extended }
    public delegate void SelectionChangedEventHandler(object sender, SelectionChangedEventArgs e);

    public sealed class SelectionChangedEventArgs(IList removed, IList added) : RoutedEventArgs(Selector.SelectionChangedEvent)
    {
        public IList RemovedItems { get; } = removed;
        public IList AddedItems { get; } = added;
    }

    public sealed class ItemCollection : Collections.ObjectModel.Collection<object>
    {
        private readonly ItemsControl _owner;
        internal ItemCollection(ItemsControl owner) => _owner = owner;

        public new int Add(object item)
        {
            base.Add(item);
            return Count - 1;
        }

        protected override void InsertItem(int index, object item)
        {
            base.InsertItem(index, item);
            _owner.ItemAdded(index, item);
        }

        protected override void RemoveItem(int index)
        {
            var item = this[index];
            base.RemoveItem(index);
            _owner.ItemRemoved(index, item);
        }

        protected override void SetItem(int index, object item)
        {
            RemoveItem(index);
            InsertItem(index, item);
        }

        protected override void ClearItems()
        {
            while (Count > 0)
                RemoveItem(Count - 1);
        }
    }

    [ContentProperty(nameof(Items))]
    public class ItemsControl : Control
    {
        public static readonly DependencyProperty ItemTemplateProperty = DependencyProperty.Register("ItemTemplate", typeof(DataTemplate), typeof(ItemsControl)), ItemContainerStyleProperty = DependencyProperty.Register("ItemContainerStyle", typeof(Style), typeof(ItemsControl)),
            ItemsSourceProperty = DependencyProperty.Register("ItemsSource", typeof(IEnumerable), typeof(ItemsControl), new PropertyMetadata(null, (d, e) => ((ItemsControl)d).TakeAll((IEnumerable?)e.NewValue)));

        private static readonly ControlTemplate Plain = new(typeof(ItemsControl)) { Factory = () => new TemplateContent(new ItemsPresenter { TemplatedParent = FrameworkTemplate.TemplateParents.Peek() }, []) };

        static ItemsControl() => TemplateProperty.OverrideMetadata(typeof(ItemsControl), new PropertyMetadata(Plain));

        private readonly List<FrameworkElement> _containers = [];

        public ItemsControl() => Items = new ItemCollection(this);
        public ItemCollection Items { get; }
        public DataTemplate? ItemTemplate { get => (DataTemplate?)GetValue(ItemTemplateProperty); set => SetValue(ItemTemplateProperty, value); }
        public Style? ItemContainerStyle { get => (Style?)GetValue(ItemContainerStyleProperty); set => SetValue(ItemContainerStyleProperty, value); }
        public IEnumerable? ItemsSource { get => (IEnumerable?)GetValue(ItemsSourceProperty); set => SetValue(ItemsSourceProperty, value); }
        public bool HasItems => Items.Count > 0;

        /// <summary>What the items are in. The template says where it goes.</summary>
        internal Panel Host { get; } = new StackPanel { IsItemsHost = true };
        internal IReadOnlyList<FrameworkElement> Containers => _containers;

        private void TakeAll(IEnumerable? source)
        {
            Items.Clear();
            foreach (var item in source ?? Array.Empty<object>())
                Items.Add(item);
        }

        protected virtual bool IsItemItsOwnContainerOverride(object item) => item is FrameworkElement;
        protected virtual FrameworkElement GetContainerForItemOverride() => new ContentPresenter();

        private protected virtual void Prepare(FrameworkElement container, object item)
        {
            if (container == item)
                return;
            container.DataContext = item;
            if (container is ContentControl control)
                (control.ContentTemplate, control.Content) = (ItemTemplate, item);
            else if (container is ContentPresenter presenter)
                (presenter.ContentTemplate, presenter.Content) = (ItemTemplate, item);
        }

        internal virtual void ItemAdded(int index, object item)
        {
            var container = IsItemItsOwnContainerOverride(item) ? (FrameworkElement)item : GetContainerForItemOverride();
            Prepare(container, item);
            if (ItemContainerStyle is { } style && container.ReadLocalValue(StyleProperty) == DependencyProperty.UnsetValue)
                container.Style = style;
            _containers.Insert(index, container);
            AddLogicalChild(container);
            Host.Children.Insert(index, container);
        }

        internal virtual void ItemRemoved(int index, object item)
        {
            var container = _containers[index];
            _containers.RemoveAt(index);
            Host.Children.RemoveAt(index);
            RemoveLogicalChild(container);
        }

        internal object ItemOf(FrameworkElement container) => Items[_containers.IndexOf(container)];

        /// <summary>The container that this element is, or is inside of.</summary>
        public static DependencyObject? ContainerFromElement(ItemsControl owner, DependencyObject element)
        {
            for (var visual = element as Visual; visual is not null; visual = visual.VisualParent)
                if (visual is FrameworkElement container && owner._containers.Contains(container))
                    return container;
            return null;
        }

        /// <summary>The next one that can be used, past the end and round again.</summary>
        private protected FrameworkElement? Next(int index, int step, bool round)
        {
            for (int i = 1; i <= _containers.Count; i++)
            {
                int at = index + step * i;
                if (round)
                    at = (at % _containers.Count + _containers.Count) % _containers.Count;
                if (at < 0 || at >= _containers.Count)
                    return null;
                if (_containers[at] is { IsEnabled: true, Visibility: Visibility.Visible } container and not Separator)
                    return container;
            }

            return null;
        }
    }

    public sealed class ItemsPresenter : FrameworkElement
    {
        private Panel? _host;

        public override bool ApplyTemplate()
        {
            if (_host is not null || TemplatedParent is not ItemsControl owner)
                return false;
            (owner.Host.VisualParent as ItemsPresenter)?.Release();
            _host = owner.Host;
            AddVisualChild(_host);
            return true;
        }

        private void Release()
        {
            RemoveVisualChild(_host);
            _host = null;
        }

        protected override int VisualChildrenCount => _host is null ? 0 : 1;
        protected override Visual GetVisualChild(int index) => _host!;

        protected override Size MeasureOverride(Size availableSize)
        {
            _host?.Measure(availableSize);
            return _host?.DesiredSize ?? default;
        }

        protected override Size ArrangeOverride(Size finalSize)
        {
            _host?.Arrange(new Rect(finalSize));
            return finalSize;
        }
    }

    public class HeaderedItemsControl : ItemsControl
    {
        public static readonly DependencyProperty HeaderProperty = DependencyProperty.Register("Header", typeof(object), typeof(HeaderedItemsControl), new FrameworkPropertyMetadata(null, FrameworkPropertyMetadataOptions.AffectsMeasure, (d, e) =>
        {
            ((HeaderedItemsControl)d).RemoveLogicalChild(e.OldValue);
            ((HeaderedItemsControl)d).AddLogicalChild(e.NewValue);
        }));

        public object? Header { get => GetValue(HeaderProperty); set => SetValue(HeaderProperty, value); }
    }

    public class ListBoxItem : ContentControl
    {
        public static readonly DependencyProperty IsSelectedProperty = Selector.IsSelectedProperty.AddOwner(typeof(ListBoxItem));

        /// <summary>The one that the keyboard or the mouse is at in an open list.</summary>
        public static readonly DependencyProperty IsHighlightedProperty = DependencyProperty.Register("IsHighlighted", typeof(bool), typeof(ListBoxItem));

        public bool IsSelected { get => (bool)GetValue(IsSelectedProperty)!; set => SetValue(IsSelectedProperty, value); }
        public bool IsHighlighted { get => (bool)GetValue(IsHighlightedProperty)!; internal set => SetValue(IsHighlightedProperty, value); }
        internal Selector? Owner => Parent as Selector;

        protected override void OnMouseLeftButtonDown(MouseButtonEventArgs e)
        {
            e.Handled = true;
            Owner?.Pressed(this);
        }

        protected override void OnMouseLeftButtonUp(MouseButtonEventArgs e) => e.Handled |= Owner?.Released(this) == true;
        protected override void OnMouseMove(MouseEventArgs e) => Owner?.Pointed(this);
    }

    public class ComboBoxItem : ListBoxItem;

    public class ListBox : Selector
    {
        public SelectionMode SelectionMode { get; set; }
        protected override bool IsItemItsOwnContainerOverride(object item) => item is ListBoxItem;
        protected override FrameworkElement GetContainerForItemOverride() => new ListBoxItem();

        internal override void Pressed(ListBoxItem container)
        {
            container.Focus();
            SelectedIndex = IndexOf(container);
        }

        protected override void OnKeyDown(KeyEventArgs e)
        {
            var next = e.Key switch
            {
                Key.Down => Next(SelectedIndex, 1, false),
                Key.Up => SelectedIndex < 0 ? Next(-1, 1, false) : Next(SelectedIndex, -1, false),
                Key.Home => Next(-1, 1, false),
                Key.End => Next(Items.Count, -1, false),
                _ => null
            };
            if (next is not ListBoxItem container)
                return;
            e.Handled = true;
            SelectedIndex = IndexOf(container);
            container.Focus();
            container.BringIntoView();
        }
    }

    /// <summary>A field that opens a list. The template has a Popup named PART_Popup and, for text, a TextBox named PART_EditableTextBox.</summary>
    public class ComboBox : Selector, OddSnap.Toolkit.ISystemControlOwner
    {
        public static readonly DependencyProperty IsDropDownOpenProperty = DependencyProperty.Register("IsDropDownOpen", typeof(bool), typeof(ComboBox), new FrameworkPropertyMetadata(false, FrameworkPropertyMetadataOptions.BindsTwoWayByDefault, (d, e) => ((ComboBox)d).OpenChanged((bool)e.NewValue!))),
            IsEditableProperty = DependencyProperty.Register("IsEditable", typeof(bool), typeof(ComboBox)), MaxDropDownHeightProperty = DependencyProperty.Register("MaxDropDownHeight", typeof(double), typeof(ComboBox), new PropertyMetadata(420.0)),
            TextProperty = DependencyProperty.Register("Text", typeof(string), typeof(ComboBox), new FrameworkPropertyMetadata("", FrameworkPropertyMetadataOptions.BindsTwoWayByDefault, (d, e) => ((ComboBox)d).TextChanged((string?)e.NewValue ?? ""))),
            SelectionBoxItemProperty = DependencyProperty.Register("SelectionBoxItem", typeof(object), typeof(ComboBox)), SelectionBoxItemTemplateProperty = DependencyProperty.Register("SelectionBoxItemTemplate", typeof(DataTemplate), typeof(ComboBox));

        public event EventHandler? DropDownOpened, DropDownClosed;
        public bool IsDropDownOpen { get => (bool)GetValue(IsDropDownOpenProperty)!; set => SetValue(IsDropDownOpenProperty, value); }
        public bool IsEditable { get => (bool)GetValue(IsEditableProperty)!; set => SetValue(IsEditableProperty, value); }
        public bool IsTextSearchEnabled { get; set; } = true;
        public double MaxDropDownHeight { get => (double)GetValue(MaxDropDownHeightProperty)!; set => SetValue(MaxDropDownHeightProperty, value); }
        public string Text { get => (string)GetValue(TextProperty)!; set => SetValue(TextProperty, value ?? ""); }

        /// <summary>What the closed field shows.</summary>
        public object? SelectionBoxItem => GetValue(SelectionBoxItemProperty);

        private Popup? _popup;
        private TextBox? _text;
        private ListBoxItem? _highlighted;
        private bool _syncing;
        private string _typed = "";
        private DispatcherTimer? _typing;

        protected override bool IsItemItsOwnContainerOverride(object item) => item is ComboBoxItem;
        protected override FrameworkElement GetContainerForItemOverride() => new ComboBoxItem();

        public override void OnApplyTemplate()
        {
            _popup = GetTemplateChild("PART_Popup") as Popup;
            _text = GetTemplateChild("PART_EditableTextBox") as TextBox;
            if (_popup is not null)
                _popup.Closed += (_, _) => IsDropDownOpen = false;
            if (_text is null)
                return;
            _text.Text = Text;
            _text.TextChanged += (_, _) =>
            {
                if (_syncing)
                    return;
                _syncing = true;
                Text = _text.Text;
                int match = Items.ToList().FindIndex(item => string.Equals(TextOf(item), _text.Text, StringComparison.CurrentCultureIgnoreCase));
                if (match != SelectedIndex)
                    SelectedIndex = match;
                _syncing = false;
            };
        }

        public override bool Focus() => IsEditable && _text is not null ? _text.Focus() : base.Focus();

        internal static string TextOf(object? item) => item switch
        {
            ContentControl control => TextOf(control.Content),
            TextBlock block => block.AllText,
            Panel panel => string.Concat(panel.Children.Select(TextOf)),
            FrameworkElement => "",
            _ => item?.ToString() ?? ""
        };

        private void TextChanged(string text)
        {
            if (_syncing)
                return;
            _syncing = true;
            if (_text is not null)
                _text.Text = text;
            if (IsEditable)
                SelectedIndex = Items.ToList().FindIndex(item => string.Equals(TextOf(item), text, StringComparison.CurrentCultureIgnoreCase));
            _syncing = false;
        }

        private protected override void OnSelectionChanged()
        {
            ShowSelection();
            if (_syncing)
                return;
            _syncing = true;
            string text = TextOf(SelectedItem);
            Text = text;
            if (_text is not null)
                _text.Text = text;
            _syncing = false;
        }

        internal void ShowSelection()
        {
            object? content = SelectedItem is ContentControl control ? control.Content : SelectedItem;
            var template = SelectedItem is ContentControl { ContentTemplate: { } own } ? own : content is FrameworkElement ? null : ItemTemplate;
            SetValue(SelectionBoxItemTemplateProperty, template);
            SetValue(SelectionBoxItemProperty, content is FrameworkElement element ? new Likeness(element) : content);
        }

        /// <summary>An element can only be in one place, so the field shows a picture of the one in the list.</summary>
        private sealed class Likeness(FrameworkElement of) : FrameworkElement
        {
            protected override Size MeasureOverride(Size availableSize)
            {
                if (of.Surface is null)
                {
                    of.Measure(new Size(double.PositiveInfinity, double.PositiveInfinity));
                    of.Arrange(new Rect(of.DesiredSize));
                }

                return of.RenderSize;
            }

            protected override void OnRender(DrawingContext drawingContext)
            {
                drawingContext.PushTransform(of.IsRightToLeft != IsRightToLeft ? new MatrixTransform(-1, 0, 0, 1, RenderSize.Width, 0) : null);
                of.RenderTo(drawingContext.Canvas, inPlace: false);
                drawingContext.Pop();
            }
        }

        internal override void ContentChanged(ListBoxItem container)
        {
            if (container == SelectedContainer)
                OnSelectionChanged();
        }

        // The one of the system

        void OddSnap.Toolkit.ISystemControlOwner.Used(double value) => SelectedIndex = (int)value;

        internal override OddSnap.Toolkit.SystemControl? ForSystemAs(Rect area)
        {
            // One to type in only helps to find something in its list, and the lists of a system do that by themselves.
            if (!HasUsualColor)
                return null;
            var items = Enumerable.Range(0, Items.Count).Select(i => (Text: TextOf(Items[i]), On: Items[i] is not UIElement { IsEnabled: false })).ToList();
            return OddSnap.Toolkit.SystemControl.Of(this, OddSnap.Toolkit.ControlKind.List, area) with
            {
                Items = new(items.ConvertAll(item => item.Text), items.ConvertAll(item => item.On)),
                Value = SelectedIndex,
                Look = Rows.GetIsInRow(this) ? OddSnap.Toolkit.ControlLook.InRow : OddSnap.Toolkit.ControlLook.Normal
            };
        }

        /// <summary>In a row there is no box around it, and it is as wide as its text.</summary>
        private protected override (double MinWidth, double MaxWidth, double MinHeight, double MaxHeight) Limits => Rows.GetIsInRow(this) && double.IsNaN(Width) ? base.Limits with { MinWidth = 0 } : base.Limits;

        // Opening

        private void OpenChanged(bool open)
        {
            ApplyTemplate();
            if (open && Surface is { } surface && surface.OpenForSystem(this))
            {
                // The list of the system is there until something in it is chosen.
                IsDropDownOpen = false;
                return;
            }

            if (_popup is not null)
                _popup.IsOpen = open;
            if (open)
            {
                Highlight(SelectedContainer);
                DropDownOpened?.Invoke(this, EventArgs.Empty);
                Dispatcher.BeginInvoke(() => SelectedContainer?.BringIntoView(), DispatcherPriority.Loaded);
            }
            else
            {
                Highlight(null);
                DropDownClosed?.Invoke(this, EventArgs.Empty);
            }
        }

        private void Highlight(ListBoxItem? item)
        {
            if (_highlighted is not null)
                _highlighted.IsHighlighted = false;
            _highlighted = item;
            if (item is not null)
                item.IsHighlighted = true;
        }

        internal override void Pointed(ListBoxItem container) => Highlight(container);
        internal override void Pressed(ListBoxItem container) => Highlight(container);

        internal override bool Released(ListBoxItem container)
        {
            Choose(container);
            return true;
        }

        private void Choose(ListBoxItem? container)
        {
            if (container is not null)
                SelectedIndex = IndexOf(container);
            IsDropDownOpen = false;
        }

        protected override void OnMouseLeftButtonDown(MouseButtonEventArgs e)
        {
            // Not for what is pressed in the open list, which comes here as well.
            if (e.Source is not Visual source || source != this && !IsAncestorOf(source))
                return;
            e.Handled = true;
            Focus();
            IsDropDownOpen = !IsDropDownOpen;
        }

        protected override void OnMouseWheel(MouseWheelEventArgs e) => e.Handled |= IsDropDownOpen;

        protected override void OnPreviewKeyDown(KeyEventArgs e)
        {
            var key = e.Key == Key.System ? e.SystemKey : e.Key;
            if (key == Key.F4 || (Keyboard.Modifiers & ModifierKeys.Alt) != 0 && key is Key.Down or Key.Up)
            {
                IsDropDownOpen = !IsDropDownOpen;
                e.Handled = true;
                return;
            }

            if (IsDropDownOpen)
            {
                switch (key)
                {
                    case Key.Escape: IsDropDownOpen = false; break;
                    case Key.Enter: Choose(_highlighted); break;
                    case Key.Space when !IsEditable: Choose(_highlighted); break;
                    case Key.Tab: Choose(_highlighted); return;
                    case Key.Down or Key.Up or Key.Home or Key.End:
                        int from = _highlighted is null ? -1 : IndexOf(_highlighted);
                        var next = key switch { Key.Down => Next(from, 1, false), Key.Up => Next(from, -1, false), Key.Home => Next(-1, 1, false), _ => Next(Items.Count, -1, false) };
                        if (next is ListBoxItem item)
                        {
                            Highlight(item);
                            item.BringIntoView();
                        }

                        break;
                    default: return;
                }

                e.Handled = true;
                return;
            }

            if (key is Key.Down or Key.Up)
            {
                if (Next(SelectedIndex, key == Key.Down ? 1 : -1, false) is ListBoxItem item)
                    SelectedIndex = IndexOf(item);
                e.Handled = true;
            }
            else if (!IsEditable && key is Key.Space or Key.Enter && !IsEditable)
            {
                IsDropDownOpen = key == Key.Space;
                e.Handled = key == Key.Space;
            }
        }

        /// <summary>Typing goes to the first one that starts with it.</summary>
        protected override void OnTextInput(TextCompositionEventArgs e)
        {
            if (IsEditable || !IsTextSearchEnabled || e.Text.Length == 0 || char.IsControl(e.Text[0]))
                return;
            _typing ??= new DispatcherTimer { Interval = TimeSpan.FromSeconds(1) };
            if (!_typing.IsEnabled)
            {
                _typed = "";
                _typing.Tick += (_, _) => _typing.Stop();
            }

            _typing.Stop();
            _typing.Start();
            _typed += e.Text;
            int found = Items.ToList().FindIndex(item => TextOf(item).StartsWith(_typed, StringComparison.CurrentCultureIgnoreCase));
            if (found < 0)
                return;
            if (IsDropDownOpen)
                Highlight(Containers[found] as ListBoxItem);
            else
                SelectedIndex = found;
            Containers[found].BringIntoView();
            e.Handled = true;
        }
    }
}

namespace System.Windows.Controls.Primitives
{
    /// <summary>A list where one can be chosen.</summary>
    public abstract class Selector : ItemsControl
    {
        public static readonly DependencyProperty IsSelectedProperty = DependencyProperty.RegisterAttached("IsSelected", typeof(bool), typeof(Selector), new PropertyMetadata(false, (d, e) =>
            {
                if (d is ListBoxItem { Owner: { } owner } container && (bool)e.NewValue!)
                    owner.SelectedIndex = owner.IndexOf(container);
            })),
            SelectedIndexProperty = DependencyProperty.Register("SelectedIndex", typeof(int), typeof(Selector), new FrameworkPropertyMetadata(-1, FrameworkPropertyMetadataOptions.BindsTwoWayByDefault, (d, e) => ((Selector)d).IndexChanged((int)e.OldValue!, (int)e.NewValue!))),
            SelectedItemProperty = DependencyProperty.Register("SelectedItem", typeof(object), typeof(Selector), new FrameworkPropertyMetadata(null, FrameworkPropertyMetadataOptions.BindsTwoWayByDefault, (d, e) => ((Selector)d).ItemChanged(e.NewValue)));
        public static readonly RoutedEvent SelectionChangedEvent = EventManager.RegisterRoutedEvent("SelectionChanged", RoutingStrategy.Bubble, typeof(Selector));

        private object? _selected;
        private int _wanted = -1;
        private bool _shifting;

        public event SelectionChangedEventHandler SelectionChanged { add => AddHandler(SelectionChangedEvent, value); remove => RemoveHandler(SelectionChangedEvent, value); }

        public int SelectedIndex
        {
            get => (int)GetValue(SelectedIndexProperty)!;
            set
            {
                // It may be set before the items are there.
                _wanted = value >= Items.Count ? value : -1;
                SetValue(SelectedIndexProperty, value >= Items.Count ? -1 : Math.Max(-1, value));
            }
        }

        public object? SelectedItem { get => GetValue(SelectedItemProperty); set => SetValue(SelectedItemProperty, value); }
        internal ListBoxItem? SelectedContainer => SelectedIndex >= 0 && SelectedIndex < Containers.Count ? Containers[SelectedIndex] as ListBoxItem : null;

        internal int IndexOf(FrameworkElement container)
        {
            for (int i = 0; i < Containers.Count; i++)
                if (Containers[i] == container)
                    return i;
            return -1;
        }

        internal virtual void Pressed(ListBoxItem container) { }
        internal virtual bool Released(ListBoxItem container) => false;
        internal virtual void Pointed(ListBoxItem container) { }
        internal virtual void ContentChanged(ListBoxItem container) { }
        private protected virtual void OnSelectionChanged() { }

        private void ItemChanged(object? item)
        {
            if (Equals(item, _selected))
                return;
            int index = item is null ? -1 : Items.IndexOf(item);
            if (index < 0 && item is not null)
            {
                SetValue(SelectedItemProperty, _selected);
                return;
            }

            SelectedIndex = index;
        }

        private void IndexChanged(int before, int now)
        {
            if (_shifting)
                return;
            var old = _selected;
            _selected = now >= 0 ? Items[now] : null;
            for (int i = 0; i < Containers.Count; i++)
                if (Containers[i] is ListBoxItem container && container.IsSelected != (i == now))
                    container.IsSelected = i == now;
            SetValue(SelectedItemProperty, _selected);
            OnSelectionChanged();
            RaiseEvent(new SelectionChangedEventArgs(old is null ? Array.Empty<object>() : new[] { old }, _selected is null ? Array.Empty<object>() : new[] { _selected }));
        }

        internal override void ItemAdded(int index, object item)
        {
            base.ItemAdded(index, item);
            if (Containers[index] is ListBoxItem container)
                container.AnyPropertyChanged += Watch;
            if (index <= SelectedIndex)
                Shift(SelectedIndex + 1);
            if (_wanted == index || Containers[index] is ListBoxItem { IsSelected: true })
                SelectedIndex = index;
        }

        private void Watch(DependencyObject item, DependencyPropertyChangedEventArgs e)
        {
            if (e.Property == ContentControl.ContentProperty)
                ContentChanged((ListBoxItem)item);
        }

        /// <summary>The same item is selected, at another place.</summary>
        private void Shift(int index)
        {
            _shifting = true;
            SetValue(SelectedIndexProperty, index);
            _shifting = false;
        }

        internal override void ItemRemoved(int index, object item)
        {
            if (Containers[index] is ListBoxItem container)
                container.AnyPropertyChanged -= Watch;
            int selected = SelectedIndex;
            base.ItemRemoved(index, item);
            if (index < selected)
                Shift(selected - 1);
            else if (index == selected)
                SelectedIndex = -1;
        }
    }
}
