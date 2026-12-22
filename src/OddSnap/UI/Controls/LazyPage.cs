using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;

namespace OddSnap.UI.Controls;

/// <summary>
/// A page that is only built the first time it is shown or used. Settings has ten pages in one window, and
/// building all of them up front took most of the time it needed to open.
/// </summary>
public sealed class LazyPage : ContentPresenter
{
    public static readonly DependencyProperty PageTemplateProperty =
        DependencyProperty.Register(nameof(PageTemplate), typeof(DataTemplate), typeof(LazyPage));

    private readonly Dictionary<string, object> _found = new(StringComparer.Ordinal);
    private bool _realizing;

    public DataTemplate? PageTemplate
    {
        get => (DataTemplate?)GetValue(PageTemplateProperty);
        set => SetValue(PageTemplateProperty, value);
    }

    /// <summary>The page itself, once it is built.</summary>
    public FrameworkElement? Page { get; private set; }

    /// <summary>True while the page is being built, when the handlers of its controls can already fire.</summary>
    public bool IsBuilding => _realizing;

    /// <summary>Whether the page has been laid out, which makes the inside of its controls and takes longer than building it.</summary>
    public bool IsLaidOut { get; private set; }

    /// <summary>Raised once, right after the page is built, to fill it in.</summary>
    public event EventHandler? Realized;

    /// <summary>Builds the page if it is not built yet, and returns it.</summary>
    public FrameworkElement Realize()
    {
        if (Page is not null || _realizing)
            return Page ?? throw new InvalidOperationException("The page is used while it is being built.");

        _realizing = true;
        try
        {
            ContentTemplate = PageTemplate ?? throw new InvalidOperationException("The page has no template.");
            ApplyTemplate();
            Page = VisualTreeHelper.GetChildrenCount(this) > 0 ? VisualTreeHelper.GetChild(this, 0) as FrameworkElement : null;
            if (Page is null)
                throw new InvalidOperationException("The page template did not build a page.");
        }
        finally
        {
            _realizing = false;
        }

        Realized?.Invoke(this, EventArgs.Empty);
        return Page;
    }

    /// <summary>
    /// Lays out the page while it stays out of sight. Windows skips what is collapsed, so without this
    /// the page would only be laid out when somebody switches to it, and they would wait for it.
    /// </summary>
    public void LayOutAhead()
    {
        if (Visibility == Visibility.Collapsed)
        {
            Visibility = Visibility.Hidden;
            UpdateLayout();
            Visibility = Visibility.Collapsed;
        }

        IsLaidOut = true;
    }

    /// <summary>A named element of the page, which is built first if need be.</summary>
    public T Find<T>(string name) where T : class
    {
        if (_found.TryGetValue(name, out var known))
            return (T)known;

        if (Page is null && !_realizing)
            Realize();
        var element = PageTemplate!.FindName(name, this) as T
            ?? throw new InvalidOperationException($"The page has no {typeof(T).Name} named {name}.");
        _found[name] = element;
        return element;
    }

    protected override System.Windows.Size MeasureOverride(System.Windows.Size constraint)
    {
        // Shown without anyone asking for it first.
        if (Page is null)
            Realize();
        IsLaidOut = true;
        return base.MeasureOverride(constraint);
    }
}
