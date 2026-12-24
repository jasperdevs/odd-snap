using System.Collections;
using System.ComponentModel;
using System.Globalization;
using System.Reflection;
using System.Windows.Controls;
using System.Windows.Data;
using System.Windows.Markup;

namespace System.Windows
{
    /// <summary>In a style or a template, for a value that every element gets one of its own of.</summary>
    internal interface IExpressionSource
    {
        Expression Create();
    }

    public sealed class ResourceDictionary : IDictionary
    {
        private readonly Dictionary<object, object?> _own = [];
        private readonly List<object> _order = [];
        private Uri? _source;

        public ResourceDictionary() => MergedDictionaries.CollectionChanged += (_, e) =>
        {
            foreach (ResourceDictionary added in e.NewItems ?? Array.Empty<object>())
                added.Changed += RaiseChanged;
            foreach (ResourceDictionary removed in e.OldItems ?? Array.Empty<object>())
                removed.Changed -= RaiseChanged;
            RaiseChanged();
        };

        internal event Action? Changed;
        private void RaiseChanged() => Changed?.Invoke();

        public Collections.ObjectModel.ObservableCollection<ResourceDictionary> MergedDictionaries { get; } = [];
        public ICollection Keys => _order.ToArray();
        public ICollection Values => _order.Select(key => _own[key]).ToArray();
        public int Count => _own.Count;
        public bool IsFixedSize => false;
        public bool IsReadOnly => false;
        public bool IsSynchronized => false;
        public object SyncRoot => this;

        public Uri? Source
        {
            get => _source;
            set
            {
                _source = value;
                Clear();
                MergedDictionaries.Clear();
                if (value is not null)
                    MergedDictionaries.Add((ResourceDictionary)XamlReader.Load(value));
            }
        }

        public object? this[object key]
        {
            get => TryFind(key, out var value) ? value : null;
            set
            {
                if (!_own.ContainsKey(key))
                    _order.Add(key);
                else if (Equals(_own[key], value))
                    return;
                _own[key] = value;
                RaiseChanged();
            }
        }

        internal bool TryFind(object key, out object? value)
        {
            if (_own.TryGetValue(key, out value))
                return true;
            // The last one wins.
            for (int i = MergedDictionaries.Count - 1; i >= 0; i--)
                if (MergedDictionaries[i].TryFind(key, out value))
                    return true;
            return false;
        }

        public void Add(object key, object? value)
        {
            _own.Add(key, value);
            _order.Add(key);
            RaiseChanged();
        }

        public void Remove(object key)
        {
            if (!_own.Remove(key))
                return;
            _order.Remove(key);
            RaiseChanged();
        }

        public void Clear()
        {
            _own.Clear();
            _order.Clear();
            RaiseChanged();
        }

        public bool Contains(object key) => TryFind(key, out _);
        public IDictionaryEnumerator GetEnumerator() => ((IDictionary)_own).GetEnumerator();
        IEnumerator IEnumerable.GetEnumerator() => GetEnumerator();
        public void CopyTo(Array array, int index) => ((ICollection)_own).CopyTo(array, index);
    }

    /// <summary>The styles and colors of the system that the app runs on. Below everything the app has itself.</summary>
    public static class SystemLook
    {
        public static ResourceDictionary Resources { get; set; } = [];

        /// <summary>For an element of this type, or of the nearest one it is made from.</summary>
        internal static Style? StyleFor(Type type)
        {
            for (var current = type; current is not null && current != typeof(FrameworkElement); current = current.BaseType)
                if (Resources.TryFind(current, out var style))
                    return (Style?)style;
            return null;
        }
    }

    /// <summary>{DynamicResource}: follows the resource when it is replaced.</summary>
    public sealed class DynamicResourceExtension(object key) : MarkupExtension, IExpressionSource
    {
        public object ResourceKey { get; set; } = key;
        public override object ProvideValue(IServiceProvider? services) => this;
        Expression IExpressionSource.Create() => new ResourceReference(ResourceKey);
    }

    internal sealed class ResourceReference(object key) : Expression
    {
        private FrameworkElement? _element;
        private DependencyObject? _target;
        private DependencyProperty? _property;
        private ValueLayer _layer;

        internal override void Attach(DependencyObject target, DependencyProperty property, ValueLayer layer)
        {
            (_target, _property, _layer) = (target, property, layer);
            _element = target as FrameworkElement ?? (target as Documents.TextElement)?.Host;
            _element?.AddResourceReference(this);
            if (_element is null)
                Application.ResourcesChanged += Update;
            Update();
        }

        internal override void Detach()
        {
            _element?.RemoveResourceReference(this);
            Application.ResourcesChanged -= Update;
            _target = null;
        }

        internal void Update()
        {
            if (_target is null)
                return;
            object? value = _element is not null ? _element.TryFindResource(key) : Application.FindShared(key);
            _target.UpdateFrom(this, _property!, _layer, value ?? DependencyProperty.UnsetValue);
        }
    }

    public abstract class SetterBase;

    public sealed class Setter : SetterBase
    {
        public Setter() { }
        public Setter(DependencyProperty property, object? value) => (Property, Value) = (property, value);
        public Setter(DependencyProperty property, object? value, string targetName) : this(property, value) => TargetName = targetName;
        public DependencyProperty Property { get; set; } = null!;
        public object? Value { get; set; }
        public string? TargetName { get; set; }

        internal void Apply(DependencyObject target, ValueLayer layer) => target.SetLayer(Property, layer, Value is IExpressionSource source ? source.Create() : Value);
    }

    public sealed class SetterBaseCollection : Collections.ObjectModel.Collection<SetterBase>;

    [ContentProperty(nameof(Setters))]
    public abstract class TriggerBase
    {
        public SetterBaseCollection Setters { get; } = [];
        internal abstract IReadOnlyList<Condition> All { get; }
    }

    /// <summary>A property that has a value, of this element or of one with a name in its template, or what a binding finds.</summary>
    public sealed class Condition
    {
        private DependencyProperty? _property;

        // What counts is whether it can be used, and that depends on what it is in as well.
        public DependencyProperty? Property { get => _property; set => _property = value == UIElement.IsEnabledProperty ? UIElement.IsEnabledNowProperty : value; }
        public object? Value { get; set; }
        public string? SourceName { get; set; }
        public Binding? Binding { get; set; }

        internal bool Matches(object? value)
        {
            if (Equals(value, Value))
                return true;
            // XAML has only text for the value of a binding.
            return Binding is not null && value is not null && Value is string text && string.Equals(System.Convert.ToString(value, CultureInfo.InvariantCulture), text, StringComparison.OrdinalIgnoreCase);
        }
    }

    public sealed class Trigger : TriggerBase
    {
        private readonly Condition _condition = new();
        public DependencyProperty? Property { get => _condition.Property; set => _condition.Property = value; }
        public object? Value { get => _condition.Value; set => _condition.Value = value; }
        public string? SourceName { get => _condition.SourceName; set => _condition.SourceName = value; }
        internal override IReadOnlyList<Condition> All => [_condition];
    }

    public sealed class DataTrigger : TriggerBase
    {
        private readonly Condition _condition = new();
        public Binding? Binding { get => _condition.Binding; set => _condition.Binding = value; }
        public object? Value { get => _condition.Value; set => _condition.Value = value; }
        internal override IReadOnlyList<Condition> All => [_condition];
    }

    public sealed class MultiTrigger : TriggerBase
    {
        public Collections.ObjectModel.Collection<Condition> Conditions { get; } = [];
        internal override IReadOnlyList<Condition> All => Conditions;
    }

    [ContentProperty(nameof(Setters))]
    public sealed class Style
    {
        public Style() { }
        public Style(Type targetType) => TargetType = targetType;
        public Style(Type targetType, Style basedOn) : this(targetType) => BasedOn = basedOn;
        public Type? TargetType { get; set; }
        public Style? BasedOn { get; set; }
        public SetterBaseCollection Setters { get; } = [];
        public Collections.ObjectModel.Collection<TriggerBase> Triggers { get; } = [];
        public ResourceDictionary Resources { get; } = [];

        internal IEnumerable<Style> FromTheBase => BasedOn is null ? [this] : BasedOn.FromTheBase.Append(this);
    }

    /// <summary>Puts the values of a style or the triggers of a template on an element, and takes them off again.</summary>
    internal sealed class AppliedSetters
    {
        private sealed record Watched(TriggerBase Trigger, (DependencyObject Source, DependencyProperty Property, Condition Condition)[] Conditions);

        private static readonly DependencyProperty Found = DependencyProperty.RegisterAttached("Found", typeof(object), typeof(AppliedSetters));

        /// <summary>Holds what the binding of a trigger finds.</summary>
        private sealed class Probe : DependencyObject;

        private readonly FrameworkElement _element;
        private readonly Func<string, DependencyObject?> _find;
        private readonly ValueLayer _plain, _triggered, _inside;
        private readonly List<(DependencyObject, DependencyProperty, ValueLayer)> _set = [];
        private readonly List<Watched> _watched = [];
        private readonly HashSet<DependencyObject> _sources = [];
        private Dictionary<(DependencyObject Target, DependencyProperty Property), Setter> _active = [];

        /// <param name="inside">The layer for elements inside the template, which a trigger names.</param>
        public AppliedSetters(FrameworkElement element, IEnumerable<SetterBase> setters, IEnumerable<TriggerBase> triggers, ValueLayer plain, ValueLayer triggered, ValueLayer inside, Func<string, DependencyObject?> find)
        {
            (_element, _find, _plain, _triggered, _inside) = (element, find, plain, triggered, inside);
            var last = new Dictionary<DependencyProperty, Setter>();
            foreach (var setter in setters.OfType<Setter>())
                last[setter.Property] = setter;
            foreach (var setter in last.Values)
            {
                setter.Apply(element, _plain);
                _set.Add((element, setter.Property, _plain));
            }

            foreach (var trigger in triggers)
            {
                var conditions = new List<(DependencyObject, DependencyProperty, Condition)>();
                foreach (var condition in trigger.All)
                {
                    if (condition.Binding is { } binding)
                    {
                        var probe = new Probe();
                        var expression = new BindingExpression(binding, element);
                        probe.SetLayer(Found, ValueLayer.Local, expression);
                        conditions.Add((probe, Found, condition));
                    }
                    else if ((condition.SourceName is null ? element : find(condition.SourceName)) is { } source)
                        conditions.Add((source, condition.Property!, condition));
                }

                _watched.Add(new Watched(trigger, [.. conditions]));
                foreach (var (source, _, _) in conditions)
                    if (_sources.Add(source))
                        source.AnyPropertyChanged += Changed;
            }

            Update();
        }

        private void Changed(DependencyObject source, DependencyPropertyChangedEventArgs e)
        {
            foreach (var watched in _watched)
                foreach (var condition in watched.Conditions)
                    if (condition.Property == e.Property && condition.Source == source)
                    {
                        Update();
                        return;
                    }
        }

        private void Update()
        {
            var now = new Dictionary<(DependencyObject, DependencyProperty), Setter>();
            foreach (var watched in _watched)
            {
                if (!watched.Conditions.All(condition => condition.Condition.Matches(condition.Source.GetValue(condition.Property))))
                    continue;
                foreach (var setter in watched.Trigger.Setters.OfType<Setter>())
                    if ((setter.TargetName is null ? _element : _find(setter.TargetName)) is { } target)
                        now[(target, setter.Property)] = setter;
            }

            var before = _active;
            _active = now;
            foreach (var (place, _) in before)
                if (!now.ContainsKey(place))
                    place.Target.ClearLayer(place.Property, LayerFor(place.Target));
            foreach (var (place, setter) in now)
                if (!before.TryGetValue(place, out var old) || old != setter)
                    setter.Apply(place.Item1, LayerFor(place.Item1));
        }

        private ValueLayer LayerFor(DependencyObject target) => target == _element ? _triggered : _inside;

        public void Remove()
        {
            foreach (var source in _sources)
            {
                source.AnyPropertyChanged -= Changed;
                (source as Probe)?.ClearValue(Found);
            }

            foreach (var (target, property) in _active.Keys)
                target.ClearLayer(property, LayerFor(target));
            foreach (var (target, property, layer) in _set)
                target.ClearLayer(property, layer);
        }
    }

    /// <summary>Makes elements. Everything that uses it gets its own.</summary>
    public abstract class FrameworkTemplate
    {
        internal Func<TemplateContent>? Factory { get; set; }
        public FrameworkElementFactory? VisualTree { get; set; }
        public ResourceDictionary Resources { get; } = [];
        public void Seal() { }

        internal TemplateContent Build(FrameworkElement parent)
        {
            if (VisualTree is not null)
                return new TemplateContent((FrameworkElement)VisualTree.Create(parent), []);
            TemplateParents.Push(parent);
            try
            {
                return Factory?.Invoke() ?? new TemplateContent(null, []);
            }
            finally
            {
                TemplateParents.Pop();
            }
        }

        /// <summary>What the elements that are made right now belong to.</summary>
        internal static readonly Stack<FrameworkElement> TemplateParents = [];

        public object? FindName(string name, FrameworkElement templatedParent) => templatedParent.TemplateContentOf(this)?.Names.GetValueOrDefault(name);
    }

    internal sealed record TemplateContent(FrameworkElement? Root, Dictionary<string, object> Names);

    public class DataTemplate : FrameworkTemplate
    {
        public object? DataType { get; set; }
        public Collections.ObjectModel.Collection<TriggerBase> Triggers { get; } = [];
    }

    public sealed class FrameworkElementFactory(Type type)
    {
        private readonly List<(DependencyProperty Property, object? Value)> _values = [];
        private readonly List<FrameworkElementFactory> _children = [];

        public void SetValue(DependencyProperty property, object? value) => _values.Add((property, value));
        public void SetBinding(DependencyProperty property, BindingBase binding) => _values.Add((property, binding));
        public void SetResourceReference(DependencyProperty property, object key) => _values.Add((property, new DynamicResourceExtension(key)));
        public void AppendChild(FrameworkElementFactory child) => _children.Add(child);

        internal DependencyObject Create(FrameworkElement parent)
        {
            var made = (DependencyObject)Activator.CreateInstance(type)!;
            if (made is FrameworkElement element)
                element.TemplatedParent = parent;
            foreach (var (property, value) in _values)
                made.SetLayer(property, ValueLayer.Template, value is IExpressionSource source ? source.Create() : value);
            foreach (var child in _children)
                ContentProperties.Add(made, child.Create(parent));
            return made;
        }
    }

    /// <summary>Puts something inside something, wherever the type of the outer one keeps it.</summary>
    internal static class ContentProperties
    {
        private static readonly Collections.Concurrent.ConcurrentDictionary<Type, PropertyInfo?> Known = new();

        public static PropertyInfo? Of(Type type) => Known.GetOrAdd(type, static type =>
            type.GetCustomAttribute<ContentPropertyAttribute>(true) is { } attribute ? type.GetProperty(attribute.Name) : null);

        public static void Add(object parent, object child)
        {
            var property = Of(parent.GetType()) ?? throw new InvalidOperationException($"Nothing can be put into {parent.GetType().Name}.");
            if (property.GetValue(parent) is IList list && (!property.CanWrite || property.PropertyType != typeof(object)))
                list.Add(child);
            else
                property.SetValue(parent, child);
        }
    }
}

namespace System.Windows.Data
{
    public enum BindingMode { Default, OneWay, TwoWay, OneTime, OneWayToSource }
    public enum RelativeSourceMode { TemplatedParent, Self, FindAncestor }
    public enum UpdateSourceTrigger { Default, PropertyChanged, LostFocus, Explicit }

    public interface IValueConverter
    {
        object? Convert(object? value, Type targetType, object? parameter, CultureInfo culture);
        object? ConvertBack(object? value, Type targetType, object? parameter, CultureInfo culture);
    }

    public abstract class BindingBase : MarkupExtension, IExpressionSource
    {
        internal abstract Expression Create();
        Expression IExpressionSource.Create() => Create();
        public override object ProvideValue(IServiceProvider? services) => this;
    }

    public sealed class RelativeSource : MarkupExtension
    {
        public RelativeSource() { }
        public RelativeSource(RelativeSourceMode mode) => Mode = mode;
        public RelativeSourceMode Mode { get; set; } = RelativeSourceMode.FindAncestor;
        public Type? AncestorType { get; set; }
        public override object ProvideValue(IServiceProvider? services) => this;
    }

    public sealed class Binding : BindingBase
    {
        public Binding() { }
        public Binding(string path) => Path = path;
        public string? Path { get; set; }
        public object? Source { get; set; }
        public string? ElementName { get; set; }
        public RelativeSource? RelativeSource { get; set; }
        public BindingMode Mode { get; set; }
        public UpdateSourceTrigger UpdateSourceTrigger { get; set; }
        public IValueConverter? Converter { get; set; }
        public object? ConverterParameter { get; set; }
        public string? StringFormat { get; set; }
        public object? FallbackValue { get; set; }

        /// <summary>What <see cref="ElementName"/> is looked up in, from the XAML it is written in.</summary>
        internal Dictionary<string, object>? Names { get; set; }

        internal override Expression Create() => new BindingExpression(this, null);
    }

    public static class BindingOperations
    {
        public static BindingExpression? GetBindingExpression(DependencyObject target, DependencyProperty property) => target.GetExpression(property) as BindingExpression;
        public static void SetBinding(DependencyObject target, DependencyProperty property, BindingBase binding) => target.SetValue(property, binding.Create());
    }

    public sealed class BindingExpression : Expression
    {
        private readonly FrameworkElement? _home;
        private readonly string[] _path;
        private readonly List<(object Object, string Name)> _watched = [];
        private DependencyObject? _target;
        private DependencyProperty? _property;
        private ValueLayer _layer;
        private bool _writes;

        /// <param name="home">The element whose surroundings count, when the target isn't one.</param>
        internal BindingExpression(Binding binding, FrameworkElement? home)
        {
            (ParentBinding, _home) = (binding, home);
            _path = string.IsNullOrEmpty(binding.Path) || binding.Path == "." ? [] : binding.Path.Split('.').Select(part => part.Trim('(', ')')).ToArray();
        }

        public Binding ParentBinding { get; }
        private FrameworkElement? Element => _home ?? _target as FrameworkElement;

        internal override void Attach(DependencyObject target, DependencyProperty property, ValueLayer layer)
        {
            (_target, _property, _layer) = (target, property, layer);
            if (Element is { } element)
                element.SurroundingsChanged += Update;
            Update();
        }

        internal override void Detach()
        {
            Unwatch();
            if (Element is { } element)
                element.SurroundingsChanged -= Update;
            _target = null;
        }

        public void UpdateTarget() => Update();

        private object? FindSource()
        {
            var binding = ParentBinding;
            if (binding.Source is not null)
                return binding.Source;
            if (binding.ElementName is { } name)
                return binding.Names?.GetValueOrDefault(name) ?? Element?.FindName(name);
            switch (binding.RelativeSource?.Mode)
            {
                case RelativeSourceMode.Self: return Element;
                case RelativeSourceMode.TemplatedParent: return Element?.TemplatedParent;
                case RelativeSourceMode.FindAncestor:
                    for (var parent = Element?.VisualParent; parent is not null; parent = parent.VisualParent)
                        if (binding.RelativeSource.AncestorType!.IsInstanceOfType(parent))
                            return parent;
                    return null;
                default: return Element?.DataContext;
            }
        }

        private void Unwatch()
        {
            foreach (var (source, _) in _watched)
            {
                if (source is DependencyObject element)
                    element.AnyPropertyChanged -= ElementChanged;
                if (source is INotifyPropertyChanged notifies)
                    notifies.PropertyChanged -= SourceChanged;
            }

            _watched.Clear();
        }

        private void ElementChanged(DependencyObject source, DependencyPropertyChangedEventArgs e)
        {
            string name = e.Property == UIElement.IsEnabledNowProperty ? "IsEnabled" : e.Property.Name;
            if (!_writes && _watched.Exists(watched => watched.Object == source && watched.Name == name))
                Update();
        }

        private void SourceChanged(object? source, PropertyChangedEventArgs e)
        {
            if (_writes || !string.IsNullOrEmpty(e.PropertyName) && !_watched.Exists(watched => watched.Object == source && watched.Name == e.PropertyName))
                return;
            if (Threading.Dispatcher.CurrentDispatcher.CheckAccess())
                Update();
            else
                Threading.Dispatcher.CurrentDispatcher.BeginInvoke(Update);
        }

        private void Update()
        {
            if (_target is null)
                return;
            Unwatch();
            object? value = FindSource();
            bool found = value is not null;
            foreach (var name in _path)
            {
                if (value is null)
                    break;
                _watched.Add((value, name));
                if (value is DependencyObject element && _watched.Count(watched => watched.Object == value) == 1)
                    element.AnyPropertyChanged += ElementChanged;
                if (value is INotifyPropertyChanged notifies)
                    notifies.PropertyChanged += SourceChanged;
                var property = value.GetType().GetProperty(name);
                found = property is not null;
                value = property?.GetValue(value);
            }

            if (!found)
            {
                _target.UpdateFrom(this, _property!, _layer, ParentBinding.FallbackValue ?? DependencyProperty.UnsetValue);
                return;
            }

            if (ParentBinding.Converter is { } converter)
                value = converter.Convert(value, _property!.PropertyType, ParentBinding.ConverterParameter, CultureInfo.CurrentCulture);
            if (ParentBinding.StringFormat is { } format)
                value = string.Format(CultureInfo.CurrentCulture, format.StartsWith("{}", StringComparison.Ordinal) ? format[2..] : format.Contains('{') ? format : "{0:" + format + "}", value);
            var type = _property!.PropertyType;
            if (value is not null && !type.IsInstanceOfType(value) && type != typeof(object))
                value = type == typeof(string) ? System.Convert.ToString(value, CultureInfo.CurrentCulture) : XamlValues.Convert(value, type);
            _target.UpdateFrom(this, _property, _layer, value);
        }

        internal override bool Accept(object? value)
        {
            var mode = ParentBinding.Mode;
            if (mode is BindingMode.Default && (_property!.GetMetadata(_target!.GetType()).Options & FrameworkPropertyMetadataOptions.BindsTwoWayByDefault) != 0)
                mode = BindingMode.TwoWay;
            if (mode is not (BindingMode.TwoWay or BindingMode.OneWayToSource) || _watched.Count < _path.Length || _path.Length == 0)
                return false;
            var (source, name) = _watched[_path.Length - 1];
            if (source.GetType().GetProperty(name) is not { CanWrite: true } property)
                return false;
            _writes = true;
            try
            {
                _target!.UpdateFrom(this, _property!, _layer, value);
                if (ParentBinding.Converter is { } converter)
                    value = converter.ConvertBack(value, property.PropertyType, ParentBinding.ConverterParameter, CultureInfo.CurrentCulture);
                property.SetValue(source, value is null || property.PropertyType.IsInstanceOfType(value) ? value : XamlValues.Convert(value, property.PropertyType));
            }
            finally
            {
                _writes = false;
            }

            return true;
        }
    }

    /// <summary>{TemplateBinding}: a property of what the template is for.</summary>
    public sealed class TemplateBindingExtension(DependencyProperty property) : MarkupExtension, IExpressionSource
    {
        public DependencyProperty Property { get; set; } = property;
        public override object ProvideValue(IServiceProvider? services) => this;
        Expression IExpressionSource.Create() => new TemplateBinding(Property);
    }

    internal sealed class TemplateBinding(DependencyProperty source) : Expression
    {
        private FrameworkElement? _parent;
        private DependencyObject? _target;
        private DependencyProperty? _property;
        private ValueLayer _layer;

        internal override void Attach(DependencyObject target, DependencyProperty property, ValueLayer layer)
        {
            (_target, _property, _layer) = (target, property, layer);
            _parent = (target as FrameworkElement)?.TemplatedParent ?? FrameworkTemplate.TemplateParents.FirstOrDefault();
            if (_parent is null)
                return;
            _parent.AnyPropertyChanged += Changed;
            Update();
        }

        internal override void Detach()
        {
            if (_parent is not null)
                _parent.AnyPropertyChanged -= Changed;
            _target = null;
        }

        private void Changed(DependencyObject parent, DependencyPropertyChangedEventArgs e)
        {
            if (e.Property == source)
                Update();
        }

        private void Update()
        {
            var value = _parent!.GetValue(source);
            var type = _property!.PropertyType;
            if (value is not null && !type.IsInstanceOfType(value) && type == typeof(string))
                value = value.ToString();
            _target?.UpdateFrom(this, _property, _layer, value);
        }
    }
}
