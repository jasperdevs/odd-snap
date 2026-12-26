using System.Windows.Media;

namespace System.Windows.Input;

public static class Mouse
{
    internal const int WheelDelta = 120;
    public const int MouseWheelDeltaForOneLine = WheelDelta;

    private static HashSet<UIElement> _over = [];
    private static Surface? _surface;
    private static Point _at;
    private static Cursor? _override;

    /// <summary>Whether this runs on COSMIC, which does not hand a standing pointer back from a click-through tip window. Only tests set it.</summary>
    internal static bool IsCosmic { get; set; } = (Environment.GetEnvironmentVariable("XDG_CURRENT_DESKTOP") ?? "").Contains("COSMIC", StringComparison.OrdinalIgnoreCase);

    public static MouseDevice PrimaryDevice { get; } = new();
    public static MouseButtonState LeftButton { get; private set; }
    public static MouseButtonState RightButton { get; private set; }
    public static MouseButtonState MiddleButton { get; private set; }
    public static UIElement? Captured { get; private set; }
    public static UIElement? DirectlyOver { get; private set; }

    public static Cursor? OverrideCursor
    {
        get => _override;
        set
        {
            _override = value;
            ShowCursor();
        }
    }

    public static bool SetCursor(Cursor cursor)
    {
        _surface?.ShowCursor(cursor);
        return true;
    }

    /// <summary>Show the cursor that belongs under the pointer again, with a freshly loaded picture.</summary>
    internal static void RefreshCursor() => ShowCursor();

    /// <summary>Where the mouse is, seen from this element. Also while it is over another window.</summary>
    public static Point GetPosition(IInputElement? relativeTo)
    {
        if (_surface is null)
            return default;
        if (relativeTo is not Visual visual || visual.Surface is not { } surface)
            return _at;
        var root = surface == _surface ? _at : surface.FromScreen(_surface.ToScreen(_at));
        return surface.Root.TransformToDescendantPoint(visual, root);
    }

    internal static bool Capture(UIElement? element)
    {
        if (element == Captured)
            return true;
        var before = Captured;
        Captured = element;
        before?.RaiseEvent(new MouseEventArgs(PrimaryDevice, Environment.TickCount) { RoutedEvent = UIElement.LostMouseCaptureEvent });
        if (_surface is not null)
            UpdateOver();
        return true;
    }

    private static void SetState(MouseButton button, MouseButtonState state)
    {
        switch (button)
        {
            case MouseButton.Left: LeftButton = state; break;
            case MouseButton.Right: RightButton = state; break;
            case MouseButton.Middle: MiddleButton = state; break;
        }
    }

    private static void UpdateOver()
    {
        var hit = _surface!.Root.IsVisible ? _surface.Root.HitTest(_at) : null;
        if (Captured is not null && (hit is null || !Captured.IsAncestorOf(hit) && hit != Captured))
            hit = Captured;
        SetOver(hit);
    }

    private static void SetOver(UIElement? element)
    {
        if (element != DirectlyOver)
            Controls.ToolTipService.Over(element);
        DirectlyOver = element;
        var now = new HashSet<UIElement>();
        for (var part = element; part is not null; part = part.RouteParent)
            now.Add(part);
        var before = _over;
        _over = now;
        foreach (var left in before.Where(part => !now.Contains(part)))
        {
            left.SetIsMouseOver(false);
            left.RaiseEvent(new MouseEventArgs(PrimaryDevice, Environment.TickCount) { RoutedEvent = UIElement.MouseLeaveEvent });
        }

        foreach (var entered in now.Where(part => !before.Contains(part)).Reverse())
        {
            entered.SetIsMouseOver(true);
            entered.RaiseEvent(new MouseEventArgs(PrimaryDevice, Environment.TickCount) { RoutedEvent = UIElement.MouseEnterEvent });
        }

        ShowCursor();
    }

    private static void ShowCursor()
    {
        var cursor = _override;
        for (var part = DirectlyOver; part is not null && cursor is null; part = part.RouteParent)
            if (part is FrameworkElement { Cursor: { } wanted })
                cursor = wanted;
        _surface?.ShowCursor(cursor ?? Cursors.Arrow);
    }

    // From the window, in its own units.

    internal static bool Moved(Surface surface, Point at)
    {
        (_surface, _at) = (surface, at);
        UpdateOver();
        return Raise(UIElement.PreviewMouseMoveEvent, UIElement.MouseMoveEvent, () => new MouseEventArgs(PrimaryDevice, Environment.TickCount));
    }

    internal static bool Pressed(Surface surface, Point at, MouseButton button, int clicks)
    {
        (_surface, _at) = (surface, at);
        Keyboard.WasUsed = false;
        SetState(button, MouseButtonState.Pressed);
        UpdateOver();
        Controls.ToolTipService.Close();
        if (surface.PressedOutside(DirectlyOver))
            return true;
        return Raise(UIElement.PreviewMouseDownEvent, UIElement.MouseDownEvent, () => new MouseButtonEventArgs(PrimaryDevice, Environment.TickCount, button) { ButtonState = MouseButtonState.Pressed, ClickCount = clicks });
    }

    internal static bool Released(Surface surface, Point at, MouseButton button)
    {
        (_surface, _at) = (surface, at);
        SetState(button, MouseButtonState.Released);
        UpdateOver();
        var over = DirectlyOver;
        return Raise(UIElement.PreviewMouseUpEvent, UIElement.MouseUpEvent, () => new MouseButtonEventArgs(PrimaryDevice, Environment.TickCount, button)) || button == MouseButton.Right && Controls.ContextMenu.OpenFor(over);
    }

    internal static bool Wheeled(Surface surface, Point at, int delta)
    {
        (_surface, _at) = (surface, at);
        UpdateOver();
        return Raise(UIElement.PreviewMouseWheelEvent, UIElement.MouseWheelEvent, () => new MouseWheelEventArgs(PrimaryDevice, Environment.TickCount, delta));
    }

    /// <summary>The system uses the mouse for something else, and does not say when the button is let go.</summary>
    internal static void WasTaken()
    {
        LeftButton = RightButton = MiddleButton = MouseButtonState.Released;
        Capture(null);
    }

    internal static void Left(Surface surface, Point at)
    {
        if (_surface != surface || Captured is not null)
            return;
        // On COSMIC the pointer also leaves to the window of its own tip, which it
        // only overlaps: click-through is set there, but COSMIC does not hand the
        // standing pointer back without a move, so leaving would close the tip and
        // take the hover with it. Only keep what is under the pointer at the exit
        // while that is still inside this surface; a real exit outside clears.
        if (IsCosmic && Controls.ToolTipService.IsShowing && new Rect(surface.Root.RenderSize).Contains(at)
            && surface.Root.HitTest(at) is { } over)
            SetOver(over);
        else
            SetOver(null);
    }

    /// <summary>What is below the mouse can be another thing after a scroll, or when a window closes.</summary>
    internal static void LayoutChanged(Surface surface)
    {
        if (_surface != surface)
            return;
        if (Captured is not null && Captured.Surface is null)
            Capture(null);
        if (DirectlyOver is not null)
            UpdateOver();
    }

    internal static void Forget(Surface surface)
    {
        if (_surface != surface)
            return;
        if (Captured?.Surface == surface)
            Capture(null);
        SetOver(null);
        _surface = null;
    }

    private static bool Raise(RoutedEvent preview, RoutedEvent main, Func<MouseEventArgs> make)
    {
        if (DirectlyOver is not { } target)
            return false;
        // A disabled element doesn't hear the mouse, but what it lies on does.
        while (!target.IsEnabled)
        {
            if (target.RouteParent is not { } below)
                return false;
            target = below;
        }

        var first = make();
        first.RoutedEvent = preview;
        target.RaiseEvent(first);
        var then = make();
        (then.RoutedEvent, then.Handled) = (main, first.Handled);
        target.RaiseEvent(then);
        return then.Handled;
    }
}

public static class Keyboard
{
    private static readonly HashSet<Key> Held = [];

    public static ModifierKeys Modifiers { get; internal set; }
    public static IInputElement? FocusedElement { get; private set; }

    /// <summary>Whether the last thing used was the keyboard. Only then the focus is shown.</summary>
    internal static bool WasUsed { get; set; }

    public static bool IsKeyDown(Key key) => Held.Contains(key);
    public static void ClearFocus() => Focus(null);

    public static IInputElement? Focus(IInputElement? element)
    {
        if (element == FocusedElement)
            return element;
        if (element is UIElement { Focusable: false } or UIElement { IsEnabled: false } or UIElement { IsVisible: false })
            return FocusedElement;
        var before = FocusedElement as UIElement;
        var now = element as UIElement;
        FocusedElement = element;
        if (now?.Surface is { } surface)
            surface.LastFocused = now;

        var within = Path(now);
        foreach (var left in Path(before).Except(within))
            left.SetIsKeyboardFocusWithin(false);
        foreach (var entered in within)
            entered.SetIsKeyboardFocusWithin(true);
        before?.SetIsKeyboardFocused(false);
        now?.SetIsKeyboardFocused(true);
        before?.Surface?.Redraw();
        now?.Surface?.Redraw();

        before?.RaiseEvent(new KeyboardFocusChangedEventArgs(before, element) { RoutedEvent = UIElement.LostKeyboardFocusEvent });
        before?.RaiseEvent(new RoutedEventArgs(UIElement.LostFocusEvent));
        if (FocusedElement != element)
            return FocusedElement;
        now?.RaiseEvent(new KeyboardFocusChangedEventArgs(before, element) { RoutedEvent = UIElement.GotKeyboardFocusEvent });
        now?.RaiseEvent(new RoutedEventArgs(UIElement.GotFocusEvent));
        return FocusedElement;
    }

    private static List<UIElement> Path(UIElement? element)
    {
        var path = new List<UIElement>();
        for (; element is not null; element = element.RouteParent)
            path.Add(element);
        return path;
    }

    public static void AddPreviewKeyDownHandler(DependencyObject element, KeyEventHandler handler) => ((UIElement)element).PreviewKeyDown += handler;
    public static void RemovePreviewKeyDownHandler(DependencyObject element, KeyEventHandler handler) => ((UIElement)element).PreviewKeyDown -= handler;

    internal static bool Pressed(Surface surface, Key key)
    {
        bool repeats = !Held.Add(key);
        if (key is Key.Tab or Key.Left or Key.Right or Key.Up or Key.Down)
            WasUsed = true;
        var target = Target(surface);
        bool handled = Raise(target, new KeyEventArgs(key, true, repeats) { RoutedEvent = UIElement.PreviewKeyDownEvent }, new KeyEventArgs(key, true, repeats) { RoutedEvent = UIElement.KeyDownEvent });
        if (handled || !OperatingSystem.IsMacOS() && (Modifiers & ModifierKeys.Alt) != 0)
            return handled;
        if (key == Key.Apps || key == Key.F10 && Modifiers == ModifierKeys.Shift)
            return Controls.ContextMenu.OpenFor(target);
        return KeyboardNavigation.Navigate(target, key);
    }

    internal static bool Released(Surface surface, Key key)
    {
        Held.Remove(key);
        return Raise(Target(surface), new KeyEventArgs(key, false) { RoutedEvent = UIElement.PreviewKeyUpEvent }, new KeyEventArgs(key, false) { RoutedEvent = UIElement.KeyUpEvent });
    }

    internal static bool Typed(Surface surface, string text) =>
        Raise(Target(surface), new TextCompositionEventArgs(text) { RoutedEvent = UIElement.PreviewTextInputEvent }, new TextCompositionEventArgs(text) { RoutedEvent = UIElement.TextInputEvent });

    /// <summary>The window isn't used any more, and keys let go of elsewhere are not heard about.</summary>
    internal static void Deactivated(Surface surface)
    {
        Held.Clear();
        Modifiers = ModifierKeys.None;
        if ((FocusedElement as UIElement)?.Surface != surface)
            return;
        var last = surface.LastFocused;
        Focus(null);
        surface.LastFocused = last;
    }

    private static UIElement Target(Surface surface) => FocusedElement is UIElement { Surface: not null } focused ? focused : surface.Root;

    private static bool Raise(UIElement target, RoutedEventArgs preview, RoutedEventArgs main)
    {
        target.RaiseEvent(preview);
        main.Handled = preview.Handled;
        target.RaiseEvent(main);
        return main.Handled;
    }
}

public static class KeyboardNavigation
{
    public static readonly DependencyProperty TabNavigationProperty = DependencyProperty.RegisterAttached("TabNavigation", typeof(KeyboardNavigationMode), typeof(KeyboardNavigation)),
        DirectionalNavigationProperty = DependencyProperty.RegisterAttached("DirectionalNavigation", typeof(KeyboardNavigationMode), typeof(KeyboardNavigation)),
        IsTabStopProperty = DependencyProperty.RegisterAttached("IsTabStop", typeof(bool), typeof(KeyboardNavigation), new PropertyMetadata(true));

    public static void SetTabNavigation(DependencyObject element, KeyboardNavigationMode mode) => element.SetValue(TabNavigationProperty, mode);
    public static void SetDirectionalNavigation(DependencyObject element, KeyboardNavigationMode mode) => element.SetValue(DirectionalNavigationProperty, mode);

    internal static bool Navigate(UIElement from, Key key)
    {
        if (key == Key.Tab)
            return Move(from, (Keyboard.Modifiers & ModifierKeys.Shift) != 0 ? FocusNavigationDirection.Previous : FocusNavigationDirection.Next);
        return key switch
        {
            Key.Left => Move(from, FocusNavigationDirection.Left),
            Key.Right => Move(from, FocusNavigationDirection.Right),
            Key.Up => Move(from, FocusNavigationDirection.Up),
            Key.Down => Move(from, FocusNavigationDirection.Down),
            _ => false
        };
    }

    private static IEnumerable<UIElement> Stops(Visual visual, bool tabs)
    {
        if (visual is UIElement { IsVisible: false } or UIElement { IsEnabled: false })
            yield break;
        if (visual is UIElement { Focusable: true } element && (!tabs || (bool)element.GetValue(IsTabStopProperty)!))
            yield return element;
        if ((KeyboardNavigationMode)visual.GetValue(TabNavigationProperty)! == KeyboardNavigationMode.None && tabs)
            yield break;
        for (int i = 0; i < visual.VisualChildrenCountCore; i++)
            foreach (var stop in Stops(visual.GetVisualChildCore(i), tabs))
                yield return stop;
    }

    internal static bool Move(UIElement from, FocusNavigationDirection direction)
    {
        if (direction is FocusNavigationDirection.First or FocusNavigationDirection.Last)
        {
            var all = Stops(from, true).Where(stop => stop != from);
            return (direction == FocusNavigationDirection.First ? all.FirstOrDefault() : all.LastOrDefault())?.Focus() ?? false;
        }

        bool tabs = direction is FocusNavigationDirection.Next or FocusNavigationDirection.Previous;
        // The keys stay inside something that goes round.
        Visual area = from.Surface?.Root ?? from;
        for (Visual? parent = from; parent is not null; parent = parent.VisualParent)
            if ((KeyboardNavigationMode)parent.GetValue(tabs ? TabNavigationProperty : DirectionalNavigationProperty)! is KeyboardNavigationMode.Cycle or KeyboardNavigationMode.Contained)
            {
                area = parent;
                break;
            }

        var stops = Stops(area, tabs).ToList();
        if (tabs)
        {
            int index = stops.IndexOf(from), step = direction == FocusNavigationDirection.Next ? 1 : -1;
            for (int i = 1; i <= stops.Count; i++)
                if (stops[(((index < 0 && step < 0 ? 0 : index) + step * i) % stops.Count + stops.Count) % stops.Count].Focus())
                    return true;
            return false;
        }

        if (!from.Focusable)
            return false;
        // The nearest one in that direction, and what is straight ahead before what is off to the side.
        Rect Place(UIElement element) => element.TransformToAncestor(element.Surface!.Root).TransformBounds(new Rect(element.RenderSize));
        var here = Place(from);
        double Distance(UIElement element)
        {
            var there = Place(element);
            var (ahead, aside) = direction switch
            {
                FocusNavigationDirection.Left => (here.Left - there.Right, Gap(here.Top, here.Bottom, there.Top, there.Bottom)),
                FocusNavigationDirection.Right => (there.Left - here.Right, Gap(here.Top, here.Bottom, there.Top, there.Bottom)),
                FocusNavigationDirection.Up => (here.Top - there.Bottom, Gap(here.Left, here.Right, there.Left, there.Right)),
                _ => (there.Top - here.Bottom, Gap(here.Left, here.Right, there.Left, there.Right))
            };
            return ahead < -1 ? double.PositiveInfinity : ahead + aside * 4;
        }

        return stops.Where(stop => stop != from).Select(stop => (Stop: stop, Distance: Distance(stop))).Where(stop => !double.IsInfinity(stop.Distance))
            .OrderBy(stop => stop.Distance).Any(stop => stop.Stop.Focus());
    }

    private static double Gap(double a, double b, double c, double d) => Math.Max(0, Math.Max(c - b, a - d));
}
