using System.Collections;
using System.Collections.Concurrent;
using System.Globalization;
using System.Reflection;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Data;
using System.Windows.Documents;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Media.Imaging;
using System.Xml;
using System.Xml.Linq;

namespace System.Windows.Markup;

public abstract class MarkupExtension
{
    public abstract object? ProvideValue(IServiceProvider? services);
}

public sealed class XmlLanguage
{
    private XmlLanguage(string tag) => IetfLanguageTag = tag;
    public string IetfLanguageTag { get; }
    public static XmlLanguage GetLanguage(string tag) => new(tag);
    public override string ToString() => IetfLanguageTag;
}

/// <summary>Makes values out of the text in XAML.</summary>
internal static class XamlValues
{
    private static readonly BrushSet Named = new();

    private sealed class BrushSet
    {
        private readonly ConcurrentDictionary<string, SolidColorBrush> _brushes = new(StringComparer.OrdinalIgnoreCase);
        public SolidColorBrush this[string text] => _brushes.GetOrAdd(text, static text =>
        {
            var brush = new SolidColorBrush(ToColor(text));
            brush.Freeze();
            return brush;
        });
    }

    private static double[] Numbers(string text) => text.Split([',', ' '], StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries).Select(ToDouble).ToArray();
    private static double ToDouble(string text) => text.Equals("Auto", StringComparison.OrdinalIgnoreCase) ? double.NaN : double.Parse(text, CultureInfo.InvariantCulture);

    internal static Color ToColor(string text)
    {
        text = text.Trim();
        if (!text.StartsWith('#'))
            return typeof(Colors).GetProperty(text, BindingFlags.Public | BindingFlags.Static | BindingFlags.IgnoreCase)?.GetValue(null) is Color named ? named : throw new FormatException($"'{text}' is not a color.");
        string hex = text[1..];
        if (hex.Length is 3 or 4)
            hex = string.Concat(hex.Select(c => new string(c, 2)));
        uint value = uint.Parse(hex, NumberStyles.HexNumber, CultureInfo.InvariantCulture);
        if (hex.Length == 6)
            value |= 0xFF000000;
        return Color.FromArgb((byte)(value >> 24), (byte)(value >> 16), (byte)(value >> 8), (byte)value);
    }

    private static Thickness ToThickness(string text) => Numbers(text) switch
    {
        [var all] => new Thickness(all),
        [var x, var y] => new Thickness(x, y, x, y),
        [var left, var top, var right, var bottom] => new Thickness(left, top, right, bottom),
        _ => throw new FormatException($"'{text}' is not a thickness.")
    };

    private static GridLength ToGridLength(string text)
    {
        text = text.Trim();
        if (text.Equals("Auto", StringComparison.OrdinalIgnoreCase))
            return GridLength.Auto;
        return text.EndsWith('*') ? new GridLength(text.Length == 1 ? 1 : ToDouble(text[..^1]), GridUnitType.Star) : new GridLength(ToDouble(text));
    }

    private static object Static(Type set, string name) => set.GetProperty(name.Trim(), BindingFlags.Public | BindingFlags.Static | BindingFlags.IgnoreCase)?.GetValue(null) ?? throw new FormatException($"'{name}' is not one of the {set.Name}.");

    public static object? Convert(object? value, Type type)
    {
        if (value is null || type.IsInstanceOfType(value))
            return value;
        type = Nullable.GetUnderlyingType(type) ?? type;
        if (type.IsInstanceOfType(value))
            return value;
        if (value is not string text)
        {
            if (type == typeof(string))
                return System.Convert.ToString(value, CultureInfo.CurrentCulture);
            if (type == typeof(GridLength) && value is double length)
                return new GridLength(length);
            return value is IConvertible && type.IsPrimitive ? System.Convert.ChangeType(value, type, CultureInfo.InvariantCulture) : throw new ArgumentException($"A {value.GetType().Name} can't be used as a {type.Name}.");
        }

        if (type == typeof(double)) return ToDouble(text);
        if (type == typeof(bool)) return bool.Parse(text);
        if (type.IsEnum) return Enum.Parse(type, text, true);
        if (type == typeof(Thickness)) return ToThickness(text);
        if (type == typeof(CornerRadius)) return Numbers(text) is [var a, var b, var c, var d] ? new CornerRadius(a, b, c, d) : new CornerRadius(ToDouble(text));
        if (type == typeof(GridLength)) return ToGridLength(text);
        if (type == typeof(Brush) || type == typeof(SolidColorBrush)) return Named[text];
        if (type == typeof(Color)) return ToColor(text);
        if (type == typeof(FontFamily)) return new FontFamily(text);
        if (type == typeof(FontWeight)) return Static(typeof(FontWeights), text);
        if (type == typeof(FontStyle)) return Static(typeof(FontStyles), text);
        if (type == typeof(Cursor)) return Static(typeof(Cursors), text);
        if (type == typeof(Geometry)) return Geometry.Parse(text);
        if (type == typeof(Point)) return Numbers(text) is [var x, var y] ? new Point(x, y) : throw new FormatException($"'{text}' is not a point.");
        if (type == typeof(Size)) return Numbers(text) is [var width, var height] ? new Size(width, height) : throw new FormatException($"'{text}' is not a size.");
        if (type == typeof(Rect)) return Numbers(text) is [var left, var top, var w, var h] ? new Rect(left, top, w, h) : throw new FormatException($"'{text}' is not a rectangle.");
        if (type == typeof(Duration)) return new Duration(TimeSpan.Parse(text, CultureInfo.InvariantCulture));
        if (type == typeof(TimeSpan)) return TimeSpan.Parse(text, CultureInfo.InvariantCulture);
        if (type == typeof(Uri)) return new Uri(text, UriKind.RelativeOrAbsolute);
        if (type == typeof(ImageSource)) return new BitmapImage(new Uri(text, UriKind.RelativeOrAbsolute));
        if (type.IsPrimitive) return System.Convert.ChangeType(text, type, CultureInfo.InvariantCulture);
        return type == typeof(object) ? text : throw new ArgumentException($"'{text}' can't be used as a {type.Name}.");
    }
}

/// <summary>Reads the same XAML that the Windows version is made from.</summary>
public static class XamlReader
{
    private const string Xaml = "http://schemas.microsoft.com/winfx/2006/xaml", Presentation = "http://schemas.microsoft.com/winfx/2006/xaml/presentation", Ui = "http://schemas.lepo.co/wpfui/2022/xaml";
    private static readonly XName Key = XName.Get("Key", Xaml), NameName = XName.Get("Name", Xaml), Class = XName.Get("Class", Xaml);
    private static readonly string[] PresentationNamespaces =
    [
        "System.Windows", "System.Windows.Controls", "System.Windows.Controls.Primitives", "System.Windows.Media", "System.Windows.Shapes", "System.Windows.Documents", "System.Windows.Data", "System.Windows.Input",
        "System.Windows.Media.Imaging", "System.Windows.Media.Animation", "System.Windows.Media.Effects", "System.Windows.Shell", "System.Windows.Automation", "System.Windows.Markup"
    ];

    private static readonly ConcurrentDictionary<(string, string), Type?> Types = new();
    private static readonly ConcurrentDictionary<string, XElement> Documents = new();

    /// <summary>The assembly with the XAML and the types of the app, besides that of the caller.</summary>
    public static Assembly? AppAssembly { get; set; }

    private static object Build(XElement document)
    {
        var loader = new Loader(null, null);
        object made = loader.Build(document)!;
        if (made is FrameworkElement element)
            element.NameScope ??= loader.Names;
        return made;
    }

    public static object Parse(string xaml) => Build(XElement.Parse(xaml, LoadOptions.SetLineInfo));

    public static object Load(Uri uri)
    {
        using var stream = PictureReader.Open(uri);
        return Build(XElement.Load(stream, LoadOptions.SetLineInfo));
    }

    public static object Load(IO.Stream stream) => Build(XElement.Load(stream, LoadOptions.SetLineInfo));

    /// <summary>Fills an object from the XAML it was written in. For the code that is generated for it.</summary>
    /// <param name="connect">Told about everything that has a name, as soon as it is made.</param>
    public static void LoadInto(object root, string path, Action<string, object> connect)
    {
        var assembly = root.GetType().Assembly;
        AppAssembly ??= assembly;
        var document = Documents.GetOrAdd(path, static (path, assembly) =>
        {
            using var stream = assembly.GetManifestResourceStream(path) ?? throw new IO.FileNotFoundException("The app has no such window.", path);
            return XElement.Load(stream, LoadOptions.SetLineInfo);
        }, assembly);
        var loader = new Loader(root, connect);
        if (root is FrameworkElement element)
            element.NameScope = loader.Names;
        loader.Fill(root, document);
    }

    private static Type? FindType(string space, string name) => Types.GetOrAdd((space, name), static key =>
    {
        var (space, name) = key;
        var toolkit = typeof(XamlReader).Assembly;
        if (space == Presentation)
            return PresentationNamespaces.Select(prefix => toolkit.GetType(prefix + "." + name)).FirstOrDefault(type => type is not null);
        if (space == Ui)
            return toolkit.GetType("Wpf.Ui.Controls." + name) ?? toolkit.GetType("Wpf.Ui.Markup." + name);
        if (space == Xaml)
            return typeof(object).Assembly.GetType("System." + name);
        if (!space.StartsWith("clr-namespace:", StringComparison.Ordinal))
            return null;
        string full = space["clr-namespace:".Length..].Split(';')[0] + "." + name;
        return AppAssembly?.GetType(full) ?? toolkit.GetType(full) ?? typeof(object).Assembly.GetType(full);
    });

    /// <summary>"Button" or "ui:Button", with the prefixes that count where it is written.</summary>
    private static Type TypeOf(string name, XElement at)
    {
        int colon = name.IndexOf(':');
        var space = colon < 0 ? at.GetDefaultNamespace() : at.GetNamespaceOfPrefix(name[..colon]);
        string local = name[(colon + 1)..];
        return (space is null ? null : FindType(space.NamespaceName, local)) ?? throw Error(at, $"There is no type '{name}'.");
    }

    private static Exception Error(XObject at, string message, Exception? inner = null)
    {
        var line = (IXmlLineInfo)at;
        return new XamlParseException(line.HasLineInfo() ? $"{message} Line {line.LineNumber}." : message, inner);
    }

    /// <summary>What a style or template is in when it is read, for finding resources from inside of it later.</summary>
    private sealed record Scope(object Item, Scope? Outer);

    private sealed class Loader(object? root, Action<string, object>? connect)
    {
        private Scope? _scope;
        private FrameworkElement? _templatedParent;
        private bool InTemplate => _templatedParent is not null;

        public Dictionary<string, object> Names { get; private init; } = [];

        // Resources

        private static ResourceDictionary? ResourcesOf(object item) => item switch
        {
            ResourceDictionary dictionary => dictionary,
            FrameworkElement element => element.Resources,
            FrameworkTemplate template => template.Resources,
            Style style => style.Resources,
            Application app => app.Resources,
            _ => null
        };

        private object? FindStatic(object key, XObject at)
        {
            for (var scope = _scope; scope is not null; scope = scope.Outer)
                if (ResourcesOf(scope.Item) is { } resources && resources.TryFind(key, out var value))
                    return value;
            // A page that is read later is part of a window by then, or belongs to one.
            if (_templatedParent?.TryFindResource(key) is { } around || (around = (root as FrameworkElement)?.TryFindResource(key)) is not null)
                return around;
            if (Application.FindShared(key) is { } shared)
                return shared;
            return key is Type type ? new Style(type) : throw Error(at, $"There is no resource '{key}'.");
        }

        // Markup like {StaticResource Name}

        private object? Extension(string text, XElement at, XObject where, Type? target)
        {
            int position = 1;
            var value = ReadExtension(text, ref position, at, where, target);
            return value;
        }

        private object? ReadExtension(string text, ref int position, XElement at, XObject where, Type? target)
        {
            string name = ReadWord(text, ref position);
            var positional = new List<object?>();
            var named = new List<(string Name, object? Value)>();
            while (true)
            {
                Skip(text, ref position);
                if (position >= text.Length)
                    throw Error(where, $"'{text}' has no end.");
                if (text[position] == '}')
                {
                    position++;
                    break;
                }

                if (text[position] == ',')
                {
                    position++;
                    continue;
                }

                object? value = ReadArgument(text, ref position, at, where, target);
                Skip(text, ref position);
                if (value is string key && position < text.Length && text[position] == '=')
                {
                    position++;
                    Skip(text, ref position);
                    named.Add((key, ReadArgument(text, ref position, at, where, target)));
                }
                else
                    positional.Add(value);
            }

            object? Named(string wanted) => named.Find(pair => pair.Name == wanted).Value;
            object? first = positional.FirstOrDefault();
            switch (name)
            {
                case "x:Null": return null;
                case "x:Type": return first as Type ?? TypeOf((string)first!, at);
                case "x:Static":
                    {
                        string path = (string)first!;
                        int dot = path.LastIndexOf('.');
                        var type = TypeOf(path[..dot], at);
                        return type.GetProperty(path[(dot + 1)..], BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Static)?.GetValue(null) ?? type.GetField(path[(dot + 1)..], BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Static)?.GetValue(null)
                            ?? throw Error(where, $"There is no '{path}'.");
                    }
                case "StaticResource": return FindStatic(first ?? Named("ResourceKey")!, where);
                case "DynamicResource": return new DynamicResourceExtension(first ?? Named("ResourceKey")!);
                case "TemplateBinding": return new TemplateBindingExtension(PropertyOf((string)first!, target ?? _templatedParent!.GetType(), at, where));
                case "RelativeSource":
                    {
                        var source = new RelativeSource();
                        if (first is string mode)
                            source.Mode = Enum.Parse<RelativeSourceMode>(mode);
                        if (Named("Mode") is string other)
                            source.Mode = Enum.Parse<RelativeSourceMode>(other);
                        if (Named("AncestorType") is { } ancestor)
                            source.AncestorType = ancestor as Type ?? TypeOf((string)ancestor, at);
                        return source;
                    }
                case "Binding":
                    {
                        var binding = new Binding { Path = first as string, Names = Names };
                        foreach (var (key, value) in named)
                        {
                            var property = typeof(Binding).GetProperty(key) ?? throw Error(where, $"A binding has no '{key}'.");
                            property.SetValue(binding, XamlValues.Convert(value, property.PropertyType));
                        }

                        return binding;
                    }
                default:
                    {
                        var made = Activator.CreateInstance(TypeOf(name, at))!;
                        foreach (var (key, value) in named)
                            Set(made, key, value, at, where);
                        return made is MarkupExtension extension ? extension.ProvideValue(null) : made;
                    }
            }
        }

        private object? ReadArgument(string text, ref int position, XElement at, XObject where, Type? target)
        {
            if (text[position] != '{')
                return ReadWord(text, ref position);
            position++;
            return ReadExtension(text, ref position, at, where, target);
        }

        private static void Skip(string text, ref int position)
        {
            while (position < text.Length && char.IsWhiteSpace(text[position]))
                position++;
        }

        private static string ReadWord(string text, ref int position)
        {
            Skip(text, ref position);
            int start = position;
            if (position < text.Length && text[position] == '\'')
            {
                int end = text.IndexOf('\'', start + 1);
                position = end + 1;
                return text[(start + 1)..end];
            }

            // Only the name of the markup ends at a space.
            while (position < text.Length && text[position] is not (',' or '}' or '=') && !char.IsWhiteSpace(text[position]))
                position++;
            return text[start..position].Trim();
        }

        private object? ValueOf(string text, Type type, XElement at, XObject where, Type? target)
        {
            if (text.StartsWith("{}", StringComparison.Ordinal))
                text = text[2..];
            else if (text.StartsWith('{'))
            {
                object? found = Extension(text, at, where, target);
                return found is IExpressionSource or null || type.IsInstanceOfType(found) ? found : XamlValues.Convert(found, type);
            }

            if (type == typeof(Type))
                return TypeOf(text, at);
            try
            {
                return XamlValues.Convert(text, type);
            }
            catch (Exception e) when (e is FormatException or ArgumentException)
            {
                throw Error(where, e.Message, e);
            }
        }

        // Properties

        private static DependencyProperty PropertyOf(string name, Type type, XElement at, XObject where)
        {
            int dot = name.LastIndexOf('.');
            if (dot >= 0)
                (type, name) = (TypeOf(name[..dot], at), name[(dot + 1)..]);
            return DependencyProperty.Find(type, name) ?? throw Error(where, $"{type.Name} has no property '{name}'.");
        }

        private void SetProperty(object item, DependencyProperty property, object? value)
        {
            if (value is Style style && style.TargetType is null)
                style.TargetType = item.GetType();
            ((DependencyObject)item).SetLayer(property, InTemplate ? ValueLayer.Template : ValueLayer.Local, value is IExpressionSource source ? source.Create() : value);
        }

        private void Set(object item, string name, object? value, XElement at, XObject where)
        {
            var type = item.GetType();
            string plain = name;
            int dot = name.LastIndexOf('.');
            var owner = type;
            if (dot >= 0)
                (owner, plain) = (TypeOf(name[..dot], at), name[(dot + 1)..]);

            object? Ready(Type wanted) => value is string text ? ValueOf(text, wanted, at, where, null) : value is IExpressionSource || wanted.IsInstanceOfType(value) ? value : XamlValues.Convert(value, wanted);

            try
            {
                if (item is DependencyObject && DependencyProperty.Find(owner, plain) is { } property)
                {
                    SetProperty(item, property, Ready(property.PropertyType));
                    return;
                }

                if (owner.GetProperty(plain, BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance) is { CanWrite: true } ordinary)
                {
                    ordinary.SetValue(item, Ready(ordinary.PropertyType));
                    return;
                }

                if (owner.GetMethod("Set" + plain, BindingFlags.Public | BindingFlags.Static) is { } setter)
                {
                    setter.Invoke(null, [item, Ready(setter.GetParameters()[1].ParameterType)]);
                    return;
                }
            }
            catch (Exception e) when (e is not XamlParseException)
            {
                throw Error(where, $"{type.Name}.{name}: {(e as TargetInvocationException)?.InnerException?.Message ?? e.Message}", e);
            }

            throw Error(where, $"{owner.Name} has no property '{plain}'.");
        }

        private bool TrySetEvent(object item, string name, string handler, XObject where)
        {
            if (item.GetType().GetEvent(name) is not { } happening)
                return false;
            if (root is null)
                throw Error(where, "There is no code to call.");
            MethodInfo? method = null;
            for (var type = root.GetType(); type is not null && method is null; type = type.BaseType)
                method = type.GetMethod(handler, BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance | BindingFlags.Static | BindingFlags.DeclaredOnly);
            if (method is null)
                throw Error(where, $"There is no method '{handler}'.");
            happening.AddEventHandler(item, Delegate.CreateDelegate(happening.EventHandlerType!, method.IsStatic ? null : root, method));
            return true;
        }

        // Elements

        public object? Build(XElement e)
        {
            var type = FindType(e.Name.NamespaceName, e.Name.LocalName) ?? throw Error(e, $"There is no type '{e.Name.LocalName}'.");
            if (e.Name.NamespaceName == Xaml && e.Name.LocalName == "Null")
                return null;
            if (type.IsPrimitive || type == typeof(string) || type.IsValueType || type == typeof(FontFamily))
                return type == typeof(string) ? e.Value : XamlValues.Convert(e.Value.Trim(), type);
            if (typeof(FrameworkTemplate).IsAssignableFrom(type))
                return BuildTemplate(e, type);
            if (type == typeof(Style))
                return BuildStyle(e);
            object item;
            try
            {
                item = Activator.CreateInstance(type)!;
            }
            catch (TargetInvocationException inner)
            {
                throw Error(e, $"{type.Name}: {inner.InnerException!.Message}", inner.InnerException);
            }

            Fill(item, e);
            return item;
        }

        public void Fill(object item, XElement e)
        {
            var outer = _scope;
            _scope = new Scope(item, outer);
            if (item is FrameworkElement made && InTemplate)
                made.TemplatedParent = _templatedParent;
            // Names first, and events too: setting a property can already call the code. In a template that is too early for
            // it, because nobody can find what is in there until all of it is made.
            foreach (var attribute in e.Attributes())
            {
                if (attribute.IsNamespaceDeclaration)
                    continue;
                if (attribute.Name == NameName || attribute.Name.NamespaceName.Length == 0 && attribute.Name.LocalName == "Name")
                {
                    Names[attribute.Value] = item;
                    if (item is DependencyObject)
                        item.GetType().GetProperty("Name")?.SetValue(item, attribute.Value);
                    if (!InTemplate)
                        connect?.Invoke(attribute.Value, item);
                }
                else if (attribute.Name.NamespaceName.Length == 0 && !InTemplate)
                    TrySetEvent(item, attribute.Name.LocalName, attribute.Value, attribute);
            }

            foreach (var attribute in e.Attributes())
            {
                if (attribute.IsNamespaceDeclaration || attribute.Name.NamespaceName == Xaml || attribute.Name.NamespaceName.Length == 0 && attribute.Name.LocalName == "Name")
                    continue;
                string name = attribute.Name.LocalName;
                if (attribute.Name.NamespaceName.Length > 0)
                    name = e.GetPrefixOfNamespace(attribute.Name.Namespace) + ":" + name;
                else if (item.GetType().GetEvent(name) is not null)
                    continue;
                Set(item, name, attribute.Value, e, attribute);
            }

            foreach (var node in Content(item, e))
                Add(item, node, e);
            if (InTemplate)
                foreach (var attribute in e.Attributes().Where(attribute => !attribute.IsNamespaceDeclaration && attribute.Name.NamespaceName.Length == 0))
                    TrySetEvent(item, attribute.Name.LocalName, attribute.Value, attribute);
            // What the look of the system changes about it.
            if (item is FrameworkElement { Name.Length: > 0 } named && SystemLook.Replacement("#" + named.Name) is { } own)
                foreach (var setter in own.Setters.OfType<Setter>())
                {
                    if (setter.Value is DynamicResourceExtension resource)
                        named.SetResourceReference(setter.Property!, resource.ResourceKey);
                    else
                        named.SetValue(setter.Property!, setter.Value);
                }
            _scope = outer;
        }

        /// <summary>The children, with text only where text means something.</summary>
        private static IEnumerable<object> Content(object item, XElement e)
        {
            bool isText = item is TextBlock or Span;
            foreach (var node in e.Nodes())
            {
                if (node is XElement child)
                    yield return child;
                else if (node is XText { Value: var value })
                {
                    string text = string.Join(' ', value.Split([' ', '\r', '\n', '\t'], StringSplitOptions.RemoveEmptyEntries));
                    if (isText && text.Length == 0 && node.PreviousNode is not null && node.NextNode is not null)
                        yield return " ";
                    if (text.Length == 0)
                        continue;
                    // The space between words and what stands next to them.
                    if (isText && node.PreviousNode is not null && char.IsWhiteSpace(value[0]))
                        text = " " + text;
                    if (isText && node.NextNode is not null && char.IsWhiteSpace(value[^1]))
                        text += " ";
                    yield return text;
                }
            }
        }

        private void Add(object item, object node, XElement e)
        {
            if (node is string text)
            {
                if (item is TextBlock block)
                    block.Inlines.Add(new Run(text));
                else if (item is Span span)
                    span.Inlines.Add(new Run(text));
                else
                    ContentProperties.Add(item, ContentProperties.Of(item.GetType()) is { } content && content.PropertyType != typeof(object) && !typeof(IList).IsAssignableFrom(content.PropertyType) ? XamlValues.Convert(text, content.PropertyType)! : text);
                return;
            }

            var child = (XElement)node;
            int dot = child.Name.LocalName.LastIndexOf('.');
            if (dot >= 0)
            {
                PropertyElement(item, child, dot);
                return;
            }

            if (item is ResourceDictionary dictionary)
            {
                AddResource(dictionary, child);
                return;
            }

            var made = Build(child);
            try
            {
                if (made is not null)
                    ContentProperties.Add(item, made is Inline or not UIElement || item is not (TextBlock or Span) ? made : throw Error(child, "Only text can be put into text."));
            }
            catch (InvalidOperationException problem)
            {
                throw Error(child, problem.Message, problem);
            }
        }

        private void AddResource(ResourceDictionary dictionary, XElement child)
        {
            object? key = child.Attribute(Key)?.Value;
            if (key is not null && dictionary != SystemLook.Resources && SystemLook.Replacement(key) is { } replacement)
            {
                dictionary[key] = replacement;
                return;
            }

            if (key is string text && text.StartsWith('{'))
                key = Extension(text, child, child, null);
            var made = Build(child);
            key ??= made switch { Style { TargetType: { } type } => type, DataTemplate { DataType: { } type } => type, ControlTemplate { TargetType: { } type } => type, _ => throw Error(child, "This resource has no key.") };
            dictionary[key] = made;
        }

        private void PropertyElement(object item, XElement child, int dot)
        {
            string name = child.Name.LocalName[(dot + 1)..], ownerName = child.Name.LocalName[..dot];
            var owner = FindType(child.Name.NamespaceName, ownerName) ?? throw Error(child, $"There is no type '{ownerName}'.");
            var elements = child.Elements().ToList();

            if (name == "Resources" && ResourcesOf(item) is { } resources)
            {
                if (elements is [{ Name.LocalName: "ResourceDictionary" } single])
                {
                    Fill(resources, single);
                    return;
                }

                foreach (var resource in elements)
                    AddResource(resources, resource);
                return;
            }

            var property = owner.GetProperty(name, BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance);
            // Something that is always there and is added to.
            if (property?.GetValue(item) is IList list && !(elements.Count == 1 && FindType(elements[0].Name.NamespaceName, elements[0].Name.LocalName) is { } only && property.PropertyType.IsAssignableFrom(only)))
            {
                foreach (var element in elements)
                    list.Add(Build(element));
                return;
            }

            object? value = elements.Count > 0 ? Build(elements[0]) : child.Value.Trim();
            string prefix = child.GetPrefixOfNamespace(child.Name.Namespace) is { Length: > 0 } known ? known + ":" : "";
            Set(item, prefix + ownerName + "." + name, value, child, child);
        }

        // Styles and templates

        private Style BuildStyle(XElement e)
        {
            var style = new Style();
            var outer = _scope;
            if (e.Attribute("BasedOn") is { } based)
                style.BasedOn = (Style?)ValueOf(based.Value, typeof(Style), e, based, null);
            if (e.Attribute("TargetType") is { } target)
                style.TargetType = (Type?)ValueOf(target.Value, typeof(Type), e, target, null);
            _scope = new Scope(style, outer);
            var type = style.TargetType ?? style.BasedOn?.TargetType ?? typeof(FrameworkElement);
            if (style.TargetType is null && e.Parent?.Name.LocalName is { } inside && inside.EndsWith(".Style", StringComparison.Ordinal))
                type = FindType(e.Parent.Name.NamespaceName, inside[..^6]) ?? type;
            // What other setters use has to be there before them.
            foreach (var child in e.Elements().Where(child => child.Name.LocalName == "Style.Resources"))
                PropertyElement(style, child, 5);
            foreach (var child in e.Elements())
            {
                switch (child.Name.LocalName)
                {
                    case "Setter": style.Setters.Add(BuildSetter(child, type, null)); break;
                    case "Style.Setters":
                        foreach (var setter in child.Elements())
                            style.Setters.Add(BuildSetter(setter, type, null));
                        break;
                    case "Style.Triggers":
                        foreach (var trigger in child.Elements())
                            style.Triggers.Add(BuildTrigger(trigger, type, null));
                        break;
                    case "Style.Resources": break;
                    default: throw Error(child, $"A style can't have a {child.Name.LocalName}.");
                }
            }

            _scope = outer;
            return style;
        }

        private static Type TypeNamed(string name, XElement template, XObject where)
        {
            var found = template.DescendantsAndSelf().FirstOrDefault(element => (element.Attribute(NameName) ?? element.Attribute("Name"))?.Value == name) ?? throw Error(where, $"The template has nothing with the name '{name}'.");
            return FindType(found.Name.NamespaceName, found.Name.LocalName)!;
        }

        private Setter BuildSetter(XElement e, Type type, XElement? template)
        {
            string? targetName = e.Attribute("TargetName")?.Value;
            var target = targetName is null ? type : TypeNamed(targetName, template ?? throw Error(e, "A style has no names."), e);
            var property = PropertyOf(e.Attribute("Property")?.Value ?? throw Error(e, "A setter needs a property."), target, e, e);
            object? value = null;
            if (e.Attribute("Value") is { } text)
                value = ValueOf(text.Value, property.PropertyType, e, text, type);
            else if (e.Elements().FirstOrDefault(child => child.Name.LocalName == "Setter.Value")?.Elements().FirstOrDefault() is { } inside)
                value = Build(inside);
            return targetName is null ? new Setter(property, value) : new Setter(property, value, targetName);
        }

        private Condition BuildCondition(XElement e, Type type, XElement? template)
        {
            var condition = new Condition { SourceName = e.Attribute("SourceName")?.Value };
            var wanted = typeof(object);
            if (e.Attribute("Binding") is { } binding)
                condition.Binding = (Binding?)Extension(binding.Value, e, binding, type);
            else
            {
                var source = condition.SourceName is null ? type : TypeNamed(condition.SourceName, template!, e);
                condition.Property = PropertyOf(e.Attribute("Property")!.Value, source, e, e);
                wanted = condition.Property.PropertyType;
            }

            if (e.Attribute("Value") is { } value)
                condition.Value = ValueOf(value.Value, wanted, e, value, type);
            return condition;
        }

        private TriggerBase BuildTrigger(XElement e, Type type, XElement? template)
        {
            TriggerBase trigger;
            if (e.Name.LocalName is "MultiTrigger" or "MultiDataTrigger")
            {
                var multiple = new MultiTrigger();
                foreach (var condition in e.Elements().Where(child => child.Name.LocalName.EndsWith(".Conditions", StringComparison.Ordinal)).Elements())
                    multiple.Conditions.Add(BuildCondition(condition, type, template));
                trigger = multiple;
            }
            else
            {
                var condition = BuildCondition(e, type, template);
                trigger = condition.Binding is not null ? new DataTrigger { Binding = condition.Binding, Value = condition.Value } : new Trigger { Property = condition.Property, Value = condition.Value, SourceName = condition.SourceName };
            }

            foreach (var setter in e.Elements().Where(child => child.Name.LocalName == "Setter"))
                trigger.Setters.Add(BuildSetter(setter, type, template));
            return trigger;
        }

        private FrameworkTemplate BuildTemplate(XElement e, Type type)
        {
            var template = (FrameworkTemplate)Activator.CreateInstance(type)!;
            var target = typeof(Control);
            if (template is ControlTemplate control)
            {
                if (e.Attribute("TargetType") is { } targetType)
                    control.TargetType = (Type?)ValueOf(targetType.Value, typeof(Type), e, targetType, null);
                target = control.TargetType ?? target;
            }
            else if (template is DataTemplate data)
            {
                target = typeof(ContentPresenter);
                if (e.Attribute("DataType") is { } dataType)
                    data.DataType = ValueOf(dataType.Value, typeof(Type), e, dataType, null);
            }

            var outer = _scope;
            var scope = _scope = new Scope(template, outer);
            foreach (var resource in e.Elements().Where(child => child.Name.LocalName.EndsWith(".Resources", StringComparison.Ordinal)).Elements())
                AddResource(template.Resources, resource);
            var content = e.Elements().FirstOrDefault(child => !child.Name.LocalName.Contains('.'));
            var triggers = template switch { ControlTemplate c => c.Triggers, DataTemplate d => d.Triggers, _ => null };
            foreach (var trigger in e.Elements().Where(child => child.Name.LocalName.EndsWith(".Triggers", StringComparison.Ordinal)).Elements())
                triggers!.Add(BuildTrigger(trigger, target, content));
            _scope = outer;

            template.Factory = () =>
            {
                var loader = new Loader(root, connect) { _scope = scope, _templatedParent = FrameworkTemplate.TemplateParents.Peek() };
                var made = content is null ? null : (FrameworkElement?)loader.Build(content);
                if (made is not null)
                    made.NameScope = loader.Names;
                return new TemplateContent(made, loader.Names);
            };
            return template;
        }
    }
}

public sealed class XamlParseException(string message, Exception? inner = null) : Exception(message, inner);
