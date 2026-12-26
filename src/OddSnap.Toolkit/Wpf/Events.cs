using System.Windows.Input;

namespace System.Windows
{
    public enum RoutingStrategy { Tunnel, Bubble, Direct }

    public sealed class RoutedEvent
    {
        internal RoutedEvent(string name, RoutingStrategy strategy, Type owner) => (Name, RoutingStrategy, OwnerType) = (name, strategy, owner);
        public string Name { get; }
        public RoutingStrategy RoutingStrategy { get; }
        public Type OwnerType { get; }
        public override string ToString() => $"{OwnerType.Name}.{Name}";
    }

    public delegate void RoutedEventHandler(object sender, RoutedEventArgs e);
    public delegate void SizeChangedEventHandler(object sender, SizeChangedEventArgs e);
    public delegate void RoutedPropertyChangedEventHandler<T>(object sender, RoutedPropertyChangedEventArgs<T> e);
    public delegate void DragEventHandler(object sender, DragEventArgs e);
    public delegate void GiveFeedbackEventHandler(object sender, GiveFeedbackEventArgs e);

    public class RoutedEventArgs : EventArgs
    {
        public RoutedEventArgs() { }
        public RoutedEventArgs(RoutedEvent routedEvent) => RoutedEvent = routedEvent;
        public RoutedEventArgs(RoutedEvent routedEvent, object source) : this(routedEvent) => Source = source;
        public RoutedEvent? RoutedEvent { get; set; }
        public bool Handled { get; set; }
        public object? Source { get; set; }
        public object OriginalSource { get; internal set; } = null!;

        internal void Call(Delegate handler, object sender)
        {
            if (handler is RoutedEventHandler plain)
                plain(sender, this);
            else
                CallTyped(handler, sender);
        }

        private protected virtual void CallTyped(Delegate handler, object sender) => handler.DynamicInvoke(sender, this);
    }

    public sealed class SizeChangedEventArgs(Size before, Size now) : RoutedEventArgs
    {
        public Size PreviousSize { get; } = before;
        public Size NewSize { get; } = now;
        public bool WidthChanged => PreviousSize.Width != NewSize.Width;
        public bool HeightChanged => PreviousSize.Height != NewSize.Height;
    }

    public class RoutedPropertyChangedEventArgs<T>(T before, T now) : RoutedEventArgs
    {
        public T OldValue { get; } = before;
        public T NewValue { get; } = now;
    }

    public static class EventManager
    {
        private static readonly Dictionary<RoutedEvent, List<(Type Type, Delegate Handler, bool HandledToo)>> ForTypes = [];

        internal static RoutedEvent RegisterRoutedEvent(string name, RoutingStrategy strategy, Type owner) => new(name, strategy, owner);

        /// <summary>For every element of a type. Called before the handlers of the element itself.</summary>
        public static void RegisterClassHandler(Type type, RoutedEvent routedEvent, Delegate handler) => RegisterClassHandler(type, routedEvent, handler, false);

        public static void RegisterClassHandler(Type type, RoutedEvent routedEvent, Delegate handler, bool handledEventsToo)
        {
            if (!ForTypes.TryGetValue(routedEvent, out var handlers))
                ForTypes[routedEvent] = handlers = [];
            handlers.Add((type, handler, handledEventsToo));
        }

        internal static void CallFor(UIElement element, RoutedEventArgs e)
        {
            if (!ForTypes.TryGetValue(e.RoutedEvent!, out var handlers))
                return;
            for (int i = 0; i < handlers.Count; i++)
                if ((!e.Handled || handlers[i].HandledToo) && handlers[i].Type.IsInstanceOfType(element))
                    e.Call(handlers[i].Handler, element);
        }
    }
}

namespace System.Windows.Input
{
    public enum MouseButton { Left, Middle, Right, XButton1, XButton2 }
    public enum MouseButtonState { Released, Pressed }
    [Flags] public enum ModifierKeys { None = 0, Alt = 1, Control = 2, Shift = 4, Windows = 8 }
    public enum FocusNavigationDirection { Next, Previous, First, Last, Left, Right, Up, Down }
    public enum KeyboardNavigationMode { Continue, Once, Cycle, None, Contained, Local }

    public delegate void MouseEventHandler(object sender, MouseEventArgs e);
    public delegate void MouseButtonEventHandler(object sender, MouseButtonEventArgs e);
    public delegate void MouseWheelEventHandler(object sender, MouseWheelEventArgs e);
    public delegate void KeyEventHandler(object sender, KeyEventArgs e);
    public delegate void KeyboardFocusChangedEventHandler(object sender, KeyboardFocusChangedEventArgs e);
    public delegate void TextCompositionEventHandler(object sender, TextCompositionEventArgs e);
    public delegate void ExecutedRoutedEventHandler(object sender, ExecutedRoutedEventArgs e);

    public interface IInputElement
    {
        bool Focus();
        bool IsKeyboardFocused { get; }
    }

    public sealed class MouseDevice
    {
        internal MouseDevice() { }
        public UIElement? Captured => Mouse.Captured;
        public MouseButtonState LeftButton => Mouse.LeftButton;
        public Point GetPosition(IInputElement? relativeTo) => Mouse.GetPosition(relativeTo);
    }

    public class MouseEventArgs(MouseDevice mouse, int timestamp) : RoutedEventArgs
    {
        public MouseDevice MouseDevice { get; } = mouse;
        public int Timestamp { get; } = timestamp;
        public MouseButtonState LeftButton { get; } = Mouse.LeftButton;
        public MouseButtonState RightButton { get; } = Mouse.RightButton;
        public MouseButtonState MiddleButton { get; } = Mouse.MiddleButton;
        public Point GetPosition(IInputElement? relativeTo) => Mouse.GetPosition(relativeTo);

        private protected override void CallTyped(Delegate handler, object sender)
        {
            if (handler is MouseEventHandler typed)
                typed(sender, this);
            else
                base.CallTyped(handler, sender);
        }
    }

    public sealed class MouseButtonEventArgs(MouseDevice mouse, int timestamp, MouseButton button) : MouseEventArgs(mouse, timestamp)
    {
        public MouseButton ChangedButton { get; } = button;
        public MouseButtonState ButtonState { get; internal init; }
        public int ClickCount { get; internal init; } = 1;

        private protected override void CallTyped(Delegate handler, object sender)
        {
            if (handler is MouseButtonEventHandler typed)
                typed(sender, this);
            else
                base.CallTyped(handler, sender);
        }
    }

    public sealed class MouseWheelEventArgs(MouseDevice mouse, int timestamp, int delta) : MouseEventArgs(mouse, timestamp)
    {
        public int Delta { get; } = delta;

        private protected override void CallTyped(Delegate handler, object sender)
        {
            if (handler is MouseWheelEventHandler typed)
                typed(sender, this);
            else
                base.CallTyped(handler, sender);
        }
    }

    public sealed class KeyEventArgs(Key key, bool isDown, bool isRepeat = false) : RoutedEventArgs
    {
        /// <summary>With Alt held, this is System and the key itself is in <see cref="SystemKey"/>.</summary>
        public Key Key { get; } = isDown && !OperatingSystem.IsMacOS() && (Keyboard.Modifiers & ModifierKeys.Alt) != 0 ? Key.System : key;
        public Key SystemKey { get; } = key;
        public Key ImeProcessedKey => Key.None;
        public Key DeadCharProcessedKey => Key.None;
        public bool IsDown { get; } = isDown;
        public bool IsRepeat { get; } = isRepeat;

        private protected override void CallTyped(Delegate handler, object sender) => ((KeyEventHandler)handler)(sender, this);
    }

    public sealed class KeyboardFocusChangedEventArgs(IInputElement? before, IInputElement? now) : RoutedEventArgs
    {
        public IInputElement? OldFocus { get; } = before;
        public IInputElement? NewFocus { get; } = now;
        private protected override void CallTyped(Delegate handler, object sender) => ((KeyboardFocusChangedEventHandler)handler)(sender, this);
    }

    public sealed class TextCompositionEventArgs(string text) : RoutedEventArgs
    {
        public string Text { get; } = text;
        private protected override void CallTyped(Delegate handler, object sender) => ((TextCompositionEventHandler)handler)(sender, this);
    }

    public sealed class TraversalRequest(FocusNavigationDirection direction)
    {
        public FocusNavigationDirection FocusNavigationDirection { get; } = direction;
    }

    public interface ICommandWithName
    {
        string Name { get; }
    }

    public class RoutedCommand(string name) : ICommand, ICommandWithName
    {
        public string Name { get; } = name;
        public event EventHandler? CanExecuteChanged { add { } remove { } }
        public bool CanExecute(object? parameter) => true;
        public void Execute(object? parameter) => Execute(parameter, Keyboard.FocusedElement as UIElement);

        /// <summary>Looks for who answers to it, from this element up.</summary>
        internal bool Execute(object? parameter, UIElement? target)
        {
            for (var element = target; element is not null; element = element.RouteParent)
                foreach (var binding in element.CommandBindings)
                    if (binding.Command == this)
                    {
                        binding.Executed(element, new ExecutedRoutedEventArgs(this, parameter));
                        return true;
                    }

            return false;
        }
    }

    public sealed class ExecutedRoutedEventArgs(ICommand command, object? parameter) : RoutedEventArgs
    {
        public ICommand Command { get; } = command;
        public object? Parameter { get; } = parameter;
    }

    public sealed class CommandBinding(ICommand command, ExecutedRoutedEventHandler executed)
    {
        public ICommand Command { get; } = command;
        internal ExecutedRoutedEventHandler Executed { get; } = executed;
    }

    public sealed class CommandBindingCollection : List<CommandBinding>;

    public static class ApplicationCommands
    {
        public static RoutedCommand Copy { get; } = new("Copy");
        public static RoutedCommand Paste { get; } = new("Paste");
        public static RoutedCommand Undo { get; } = new("Undo");
        public static RoutedCommand Redo { get; } = new("Redo");
        public static RoutedCommand Save { get; } = new("Save");
        public static RoutedCommand Close { get; } = new("Close");
    }

    public sealed class Cursor(Avalonia.Input.StandardCursorType type)
    {
        private Avalonia.Input.Cursor? _cursor;
        internal Avalonia.Input.Cursor Avalonia => _cursor ??= new Avalonia.Input.Cursor(type);

        /// <summary>Forget the picture the system had for this cursor, so the next use loads it again.</summary>
        internal void Forget() => _cursor = null;
    }

    public static class Cursors
    {
        public static Cursor Arrow { get; } = new(Avalonia.Input.StandardCursorType.Arrow);
        public static Cursor None { get; } = new(Avalonia.Input.StandardCursorType.None);
        public static Cursor Hand { get; } = new(Avalonia.Input.StandardCursorType.Hand);
        public static Cursor IBeam { get; } = new(Avalonia.Input.StandardCursorType.Ibeam);
        public static Cursor Cross { get; } = new(Avalonia.Input.StandardCursorType.Cross);
        public static Cursor Wait { get; } = new(Avalonia.Input.StandardCursorType.Wait);
        public static Cursor No { get; } = new(Avalonia.Input.StandardCursorType.No);
        public static Cursor SizeAll { get; } = new(Avalonia.Input.StandardCursorType.SizeAll);
        public static Cursor SizeWE { get; } = new(Avalonia.Input.StandardCursorType.SizeWestEast);
        public static Cursor SizeNS { get; } = new(Avalonia.Input.StandardCursorType.SizeNorthSouth);
        public static Cursor SizeNWSE { get; } = new(Avalonia.Input.StandardCursorType.TopLeftCorner);
        public static Cursor SizeNESW { get; } = new(Avalonia.Input.StandardCursorType.TopRightCorner);

        /// <summary>Forget the pictures the system had for all of these, so the next use loads them again.</summary>
        internal static void ForgetAll()
        {
            Arrow.Forget(); None.Forget(); Hand.Forget(); IBeam.Forget(); Cross.Forget(); Wait.Forget();
            No.Forget(); SizeAll.Forget(); SizeWE.Forget(); SizeNS.Forget(); SizeNWSE.Forget(); SizeNESW.Forget();
        }
    }

    public static class KeyInterop
    {
        private static readonly Dictionary<int, Key> Keys = Enum.GetValues<Key>().Distinct().Select(key => (Key: key, Number: VirtualKeyFromKey(key))).Where(pair => pair.Number != 0)
            .GroupBy(pair => pair.Number).ToDictionary(group => group.Key, group => group.First().Key);

        /// <summary>The number Windows has for the key, which settings are saved with.</summary>
        public static int VirtualKeyFromKey(Key key) => key switch
        {
            Key.LeftShift => 0xA0,
            Key.RightShift => 0xA1,
            Key.LeftCtrl => 0xA2,
            Key.RightCtrl => 0xA3,
            Key.LeftAlt => 0xA4,
            Key.RightAlt => 0xA5,
            Key.Cancel => 0x03,
            _ => (int)OddSnap.Toolkit.KeyNames.ToKeys((Avalonia.Input.Key)key)
        };

        public static Key KeyFromVirtualKey(int number) => Keys.GetValueOrDefault(number);
    }
}
