using System.Collections.Concurrent;
using System.Reflection;
using System.Windows.Threading;

namespace System.Windows;

public delegate void PropertyChangedCallback(DependencyObject d, DependencyPropertyChangedEventArgs e);
public delegate object? CoerceValueCallback(DependencyObject d, object? value);
public delegate void DependencyPropertyChangedEventHandler(object sender, DependencyPropertyChangedEventArgs e);

public readonly record struct DependencyPropertyChangedEventArgs(DependencyProperty Property, object? OldValue, object? NewValue);

[Flags]
public enum FrameworkPropertyMetadataOptions { None = 0, AffectsMeasure = 1, AffectsArrange = 2, AffectsParentMeasure = 4, AffectsParentArrange = 8, AffectsRender = 16, Inherits = 32, BindsTwoWayByDefault = 256 }

public class PropertyMetadata
{
    private object? _defaultValue;

    public PropertyMetadata() { }
#nullable disable annotations // as in WPF
    public PropertyMetadata(object defaultValue) => DefaultValue = defaultValue;
    public PropertyMetadata(PropertyChangedCallback changed) => PropertyChangedCallback = changed;
    public PropertyMetadata(object defaultValue, PropertyChangedCallback changed) => (DefaultValue, PropertyChangedCallback) = (defaultValue, changed);
#nullable restore annotations

    public object? DefaultValue
    {
        get => _defaultValue;
        set => (_defaultValue, HasDefault) = (value, true);
    }

    internal bool HasDefault { get; private set; }
    public PropertyChangedCallback? PropertyChangedCallback { get; set; }
    public CoerceValueCallback? CoerceValueCallback { get; set; }
    internal FrameworkPropertyMetadataOptions Options { get; init; }
}

public class FrameworkPropertyMetadata : PropertyMetadata
{
    public FrameworkPropertyMetadata(object? defaultValue) : base(defaultValue) { }
    public FrameworkPropertyMetadata(object? defaultValue, PropertyChangedCallback changed) : base(defaultValue, changed) { }
    public FrameworkPropertyMetadata(object? defaultValue, FrameworkPropertyMetadataOptions options, PropertyChangedCallback? changed = null) : base(defaultValue, changed) => Options = options;
}

/// <summary>A property that styles, animations, bindings and parents can give a value too.</summary>
public sealed class DependencyProperty
{
    public static readonly object UnsetValue = new();

    private static readonly ConcurrentDictionary<(Type, string), DependencyProperty> Known = new();
    private static readonly ConcurrentDictionary<(Type, string), DependencyProperty?> Found = new();
    private readonly PropertyMetadata _metadata;
    private readonly List<(Type Type, PropertyMetadata Metadata)> _overrides = [];
    private readonly ConcurrentDictionary<Type, PropertyMetadata> _perType = new();

    private DependencyProperty(string name, Type type, Type owner, PropertyMetadata? metadata)
    {
        (Name, PropertyType, OwnerType, _metadata) = (name, type, owner, metadata ?? new PropertyMetadata());
        if (!_metadata.HasDefault)
            _metadata.DefaultValue = type.IsValueType ? Activator.CreateInstance(type) : null;
        if (!Known.TryAdd((owner, name), this))
            throw new ArgumentException($"{owner.Name}.{name} is registered already.");
    }

    public string Name { get; }
    public Type PropertyType { get; }
    public Type OwnerType { get; }
    internal bool Inherits => (_metadata.Options & FrameworkPropertyMetadataOptions.Inherits) != 0;

    public static DependencyProperty Register(string name, Type type, Type owner, PropertyMetadata? metadata = null) => new(name, type, owner, metadata);
    public static DependencyProperty RegisterAttached(string name, Type type, Type owner, PropertyMetadata? metadata = null) => new(name, type, owner, metadata);

    public DependencyProperty AddOwner(Type owner, PropertyMetadata? metadata = null)
    {
        Known.TryAdd((owner, Name), this);
        if (metadata is not null)
            OverrideMetadata(owner, metadata);
        return this;
    }

    /// <summary>Another default, or something more to do when it changes, for one type and those made from it.</summary>
    public void OverrideMetadata(Type type, PropertyMetadata metadata)
    {
        _overrides.Add((type, metadata));
        _perType.Clear();
    }

    internal PropertyMetadata GetMetadata(Type type) => _overrides.Count == 0 ? _metadata : _perType.GetOrAdd(type, type =>
    {
        PropertyMetadata result = _metadata;
        foreach (var (_, metadata) in _overrides.Where(entry => entry.Type.IsAssignableFrom(type)).OrderBy(entry => Depth(entry.Type)))
        {
            var before = result;
            result = new PropertyMetadata(metadata.HasDefault ? metadata.DefaultValue : before.DefaultValue, before.PropertyChangedCallback + metadata.PropertyChangedCallback)
            {
                CoerceValueCallback = metadata.CoerceValueCallback ?? before.CoerceValueCallback,
                Options = before.Options | metadata.Options
            };
        }

        return result;
    });

    private static int Depth(Type? type)
    {
        int depth = 0;
        for (; type is not null; type = type.BaseType)
            depth++;
        return depth;
    }

    /// <summary>The property a type has under this name, its own or one of what it is made from.</summary>
    internal static DependencyProperty? Find(Type type, string name) => Found.GetOrAdd((type, name), static key =>
    {
        for (var type = key.Item1; type is not null; type = type.BaseType)
        {
            // Registered when the type is first used, which may not have happened yet.
            Runtime.CompilerServices.RuntimeHelpers.RunClassConstructor(type.TypeHandle);
            if (Known.TryGetValue((type, key.Item2), out var property))
                return property;
        }

        return null;
    });

    public override string ToString() => $"{OwnerType.Name}.{Name}";
}

/// <summary>Where a value comes from. A later one wins over an earlier one.</summary>
internal enum ValueLayer : byte { SystemStyle, SystemStyleTrigger, Style, OwnTemplateTrigger, StyleTrigger, Template, TemplateTrigger, Local, Animation }

/// <summary>A value that is found out and kept up to date, like a binding or a resource.</summary>
public abstract class Expression
{
    internal abstract void Attach(DependencyObject target, DependencyProperty property, ValueLayer layer);
    internal abstract void Detach();

    /// <summary>The value was set by its user. True when it went to where it comes from, and the expression stays.</summary>
    internal virtual bool Accept(object? value) => false;
}

public abstract class DependencyObject : DispatcherObject
{
    private struct Entry
    {
        public ValueLayer Layer;
        public object? Value;
        public Expression? Expression;
    }

    private Dictionary<DependencyProperty, List<Entry>>? _values;

    /// <summary>Raised for every property.</summary>
    internal event Action<DependencyObject, DependencyPropertyChangedEventArgs>? AnyPropertyChanged;

    /// <summary>Where the values come from that are handed down, like the font.</summary>
    internal virtual DependencyObject? InheritanceParent => null;
    internal virtual IEnumerable<DependencyObject> InheritanceChildren => [];

#nullable disable annotations // as in WPF
    public object GetValue(DependencyProperty property)
    {
        if (TryGetOwn(property, out var value))
            return value;
        if (property.Inherits)
            for (var parent = InheritanceParent; parent is not null; parent = parent.InheritanceParent)
                if (parent.TryGetOwn(property, out value))
                    return value;
        return property.GetMetadata(GetType()).DefaultValue;
    }
#nullable restore annotations

    private bool TryGetOwn(DependencyProperty property, out object? value)
    {
        if (_values is not null && _values.TryGetValue(property, out var entries))
            for (int i = entries.Count - 1; i >= 0; i--)
                if (!ReferenceEquals(entries[i].Value, DependencyProperty.UnsetValue))
                {
                    value = entries[i].Value;
                    return true;
                }

        value = null;
        return false;
    }

    public void SetValue(DependencyProperty property, object? value)
    {
        if (value is not Expression && _values is not null && _values.TryGetValue(property, out var entries) &&
            entries.Find(entry => entry.Layer == ValueLayer.Local).Expression is { } expression && expression.Accept(value))
            return;
        SetLayer(property, ValueLayer.Local, value);
    }

    /// <summary>Changes the value without forgetting the style or binding it came from.</summary>
    public void SetCurrentValue(DependencyProperty property, object? value) => SetValue(property, value);

    public void ClearValue(DependencyProperty property) => ClearLayer(property, ValueLayer.Local);

    public object ReadLocalValue(DependencyProperty property) =>
        _values is not null && _values.TryGetValue(property, out var entries) && entries.FindIndex(entry => entry.Layer == ValueLayer.Local) is >= 0 and var index
            ? entries[index].Expression ?? entries[index].Value! : DependencyProperty.UnsetValue;

    internal Expression? GetExpression(DependencyProperty property) =>
        _values is not null && _values.TryGetValue(property, out var entries) ? entries.FindLast(entry => entry.Expression is not null).Expression : null;

    /// <summary>Also when it was set to nothing, in code or in a template.</summary>
    internal bool IsSet(DependencyProperty property) => _values is not null && _values.TryGetValue(property, out var entries) && entries.Count > 0;

    internal void SetLayer(DependencyProperty property, ValueLayer layer, object? value)
    {
        if (value is Expression expression)
        {
            Put(property, layer, DependencyProperty.UnsetValue, expression);
            expression.Attach(this, property, layer);
            return;
        }

        Put(property, layer, Convert(property, value), null);
    }

    /// <summary>What an expression found out. Ignored when it was replaced meanwhile.</summary>
    internal void UpdateFrom(Expression expression, DependencyProperty property, ValueLayer layer, object? value)
    {
        if (_values is not null && _values.TryGetValue(property, out var entries) && entries.Exists(entry => entry.Layer == layer && entry.Expression == expression))
            Put(property, layer, ReferenceEquals(value, DependencyProperty.UnsetValue) ? value : Convert(property, value), expression);
    }

    internal void ClearLayer(DependencyProperty property, ValueLayer layer)
    {
        if (_values is null || !_values.TryGetValue(property, out var entries) || entries.FindIndex(entry => entry.Layer == layer) is not (>= 0 and var index))
            return;
        var before = GetValue(property);
        var expression = entries[index].Expression;
        entries.RemoveAt(index);
        if (entries.Count == 0)
            _values.Remove(property);
        expression?.Detach();
        Changed(property, before, GetValue(property));
    }

    private void Put(DependencyProperty property, ValueLayer layer, object? value, Expression? expression)
    {
        var before = GetValue(property);
        if (!ReferenceEquals(value, DependencyProperty.UnsetValue) && property.GetMetadata(GetType()).CoerceValueCallback is { } coerce)
            value = coerce(this, value);
        _values ??= [];
        if (!_values.TryGetValue(property, out var entries))
            _values[property] = entries = new List<Entry>(1);
        int index = entries.FindIndex(entry => entry.Layer >= layer);
        var added = new Entry { Layer = layer, Value = value, Expression = expression };
        if (index >= 0 && entries[index].Layer == layer)
        {
            var replaced = entries[index].Expression;
            entries[index] = added;
            if (replaced != expression)
                replaced?.Detach();
        }
        else
            entries.Insert(index < 0 ? entries.Count : index, added);
        Changed(property, before, GetValue(property));
    }

    /// <summary>Properties are often set to a number or text of another type, from XAML most of all.</summary>
    private static object? Convert(DependencyProperty property, object? value)
    {
        var type = property.PropertyType;
        if (value is null)
            return type.IsValueType && Nullable.GetUnderlyingType(type) is null ? property.GetMetadata(property.OwnerType).DefaultValue : null;
        if (type.IsInstanceOfType(value))
            return value;
        if (Nullable.GetUnderlyingType(type) is { } inner && inner.IsInstanceOfType(value))
            return value;
        return type == typeof(double) && value is IConvertible number and not string ? number.ToDouble(null) : throw new ArgumentException($"'{value}' is not a value for {property}.");
    }

    private void Changed(DependencyProperty property, object? before, object? now)
    {
        if (Equals(before, now))
            return;
        Notify(new DependencyPropertyChangedEventArgs(property, before, now));
        if (property.Inherits)
            HandDown(property, before, now);
    }

    private void Notify(DependencyPropertyChangedEventArgs e)
    {
        OnPropertyChanged(e);
        e.Property.GetMetadata(GetType()).PropertyChangedCallback?.Invoke(this, e);
        AnyPropertyChanged?.Invoke(this, e);
    }

    private void HandDown(DependencyProperty property, object? before, object? now)
    {
        foreach (var child in InheritanceChildren.ToArray())
        {
            if (child.TryGetOwn(property, out _))
                continue;
            child.Notify(new DependencyPropertyChangedEventArgs(property, before, now));
            child.HandDown(property, before, now);
        }
    }

    /// <summary>It got another parent: tells about everything that is now handed down to it.</summary>
    internal void InheritFrom(DependencyObject? before, DependencyObject? now)
    {
        var properties = new HashSet<DependencyProperty>();
        foreach (var start in new[] { before, now })
            for (var parent = start; parent is not null; parent = parent.InheritanceParent)
                if (parent._values is not null)
                    properties.UnionWith(parent._values.Keys.Where(property => property.Inherits));
        foreach (var property in properties)
        {
            if (TryGetOwn(property, out _))
                continue;
            object? old = before?.GetValue(property) ?? property.GetMetadata(GetType()).DefaultValue, value = GetValue(property);
            if (Equals(old, value))
                continue;
            Notify(new DependencyPropertyChangedEventArgs(property, old, value));
            HandDown(property, old, value);
        }
    }

    protected virtual void OnPropertyChanged(DependencyPropertyChangedEventArgs e) { }
}

/// <summary>Something to draw with. It tells whoever uses it when it changes, until it is frozen.</summary>
public abstract class Freezable : DependencyObject
{
    public bool IsFrozen { get; private set; }
    public bool CanFreeze => true;

    /// <summary>Raised when this or something inside it changes.</summary>
    public event EventHandler? Changed;

    public void Freeze() => IsFrozen = true;

    protected override void OnPropertyChanged(DependencyPropertyChangedEventArgs e)
    {
        if (IsFrozen)
            throw new InvalidOperationException($"This {GetType().Name} is frozen.");
        base.OnPropertyChanged(e);
        if (e.OldValue is Freezable before)
            before.Changed -= PartChanged;
        if (e.NewValue is Freezable { IsFrozen: false } now)
            now.Changed += PartChanged;
        RaiseChanged();
    }

    private void PartChanged(object? sender, EventArgs e) => RaiseChanged();
    private protected void RaiseChanged() => Changed?.Invoke(this, EventArgs.Empty);
}
