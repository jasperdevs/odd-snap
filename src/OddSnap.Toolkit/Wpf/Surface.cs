using System.Windows.Input;
using System.Windows.Media;
using SkiaSharp;

namespace System.Windows;

/// <summary>What a tree of elements is shown on: a window, or a list that opens over one.</summary>
internal abstract class Surface
{
    private readonly List<UIElement> _measure = [], _arrange = [];
    private readonly List<FrameworkElement> _resized = [];
    private bool _layoutIsPosted, _inLayout;
    private int _depth;

    protected Surface(UIElement root)
    {
        Root = root;
        root.OwnSurface = this;
    }

    public UIElement Root { get; }
    public UIElement? LastFocused { get; set; }

    /// <summary>Pixels per unit.</summary>
    public abstract double Scale { get; }
    public abstract void Redraw();
    public abstract void ShowCursor(Cursor cursor);

    /// <summary>In pixels of the whole desktop.</summary>
    public abstract Point ToScreen(Point point);
    public abstract Point FromScreen(Point point);

    /// <summary>The space the root gets, and what to do with the space it wants.</summary>
    protected abstract void LayOutRoot();

    /// <summary>For the input method, which opens its list there.</summary>
    public virtual void CaretMoved(FrameworkElement text) { }

    /// <summary>Opens the list that the system shows for this one. False when it shows none.</summary>
    public virtual bool OpenForSystem(OddSnap.Toolkit.ISystemControlOwner list) => false;

    /// <summary>True when the press only closed something that was open.</summary>
    public virtual bool PressedOutside(UIElement? target) => false;

    public void QueueMeasure(UIElement element)
    {
        _measure.Add(element);
        Post();
    }

    public void QueueArrange(UIElement element)
    {
        _arrange.Add(element);
        Post();
    }

    public void WasResized(FrameworkElement element) => _resized.Add(element);

    private void Post()
    {
        if (_layoutIsPosted || _inLayout)
            return;
        _layoutIsPosted = true;
        Root.Dispatcher.BeginInvoke(() =>
        {
            if (_layoutIsPosted)
                UpdateLayout();
        }, Threading.DispatcherPriority.Render);
    }

    private static UIElement? TakeTopmost(List<UIElement> queue, Func<UIElement, bool> isDirty, Surface surface)
    {
        queue.RemoveAll(element => !isDirty(element) || element.Surface != surface || element.IsInsideCollapsed);
        if (queue.Count == 0)
            return null;
        var best = queue.MinBy(element => element.Depth)!;
        queue.Remove(best);
        return best;
    }

    public void UpdateLayout()
    {
        if (_inLayout)
            return;
        _inLayout = true;
        _layoutIsPosted = false;
        bool any = false;
        try
        {
            // What is told about a new size can change something again. Two that keep undoing each other have to end some time.
            for (int round = 0; round < 250; round++)
            {
                if (TakeTopmost(_measure, element => element.IsMeasureDirty, this) is { } measured)
                {
                    any = true;
                    if (measured == Root)
                        LayOutRoot();
                    else
                        measured.MeasureAgain();
                }
                else if (TakeTopmost(_arrange, element => element.IsArrangeDirty, this) is { } arranged)
                {
                    any = true;
                    if (arranged == Root)
                        LayOutRoot();
                    else
                        arranged.ArrangeAgain();
                }
                else if (_resized.Count > 0)
                {
                    var resized = _resized.ToArray();
                    _resized.Clear();
                    foreach (var element in resized)
                        element.RaiseSizeChanged();
                }
                else
                    break;
            }
        }
        finally
        {
            _inLayout = false;
        }

        if (!any)
            return;
        Redraw();
        if (_depth++ == 0)
            Mouse.LayoutChanged(this);
        _depth--;
        if (_measure.Count > 0 || _arrange.Count > 0)
            Post();
    }

    public void Draw(SKCanvas canvas)
    {
        canvas.Save();
        canvas.Scale((float)Scale);
        Root.RenderTo(canvas);
        if (Keyboard.WasUsed && Keyboard.FocusedElement is FrameworkElement { FocusVisualStyle: not null } focused && focused.Surface == this)
            FocusRing.Draw(canvas, focused);
        canvas.Restore();
    }
}

/// <summary>The outline of what has the keyboard, the way the system draws it.</summary>
internal static class FocusRing
{
    /// <summary>The space around the element, the width of the line, and the color of the theme it has.</summary>
    public static (double Gap, double Width, string Brush, double Opacity) Look =>
        SystemLook.IsMac ? (0, 3.5, "AccentFillColorDefaultBrush", 0.5) : (1, 2, "AccentFillColorDefaultBrush", 0.6);

    public static void Draw(SKCanvas canvas, FrameworkElement element)
    {
        if (element.TryFindResource(Look.Brush) is not Brush brush)
            return;
        var area = element.TransformToAncestor(element.Surface!.Root).TransformBounds(new Rect(element.RenderSize));
        double out_ = Look.Gap + Look.Width / 2, radius = element.FocusRadius + out_;
        area.Inflate(out_, out_);
        var context = new DrawingContext(canvas);
        context.PushOpacity(Look.Opacity);
        context.DrawRoundedRectangle(null, new Pen(brush, Look.Width), area, radius, radius);
        context.Pop();
    }
}
