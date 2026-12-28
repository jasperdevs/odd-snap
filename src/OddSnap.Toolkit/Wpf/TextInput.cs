using System.Windows.Controls.Primitives;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Threading;
using OddSnap.Toolkit;

namespace System.Windows.Controls
{
    public delegate void TextChangedEventHandler(object sender, TextChangedEventArgs e);
    public sealed class TextChangedEventArgs : RoutedEventArgs;

    public class TextBox : TextBoxBase
    {
        public static readonly DependencyProperty TextProperty = DependencyProperty.Register("Text", typeof(string), typeof(TextBox), new FrameworkPropertyMetadata("", FrameworkPropertyMetadataOptions.BindsTwoWayByDefault, (d, e) => ((TextBox)d).View.Replace((string?)e.NewValue ?? ""))),
            TextWrappingProperty = DependencyProperty.Register("TextWrapping", typeof(TextWrapping), typeof(TextBox), new FrameworkPropertyMetadata(TextWrapping.NoWrap, FrameworkPropertyMetadataOptions.AffectsMeasure, (d, _) => ((TextBox)d).ApplyBars())),
            TextAlignmentProperty = DependencyProperty.Register("TextAlignment", typeof(TextAlignment), typeof(TextBox), new PropertyMetadata(TextAlignment.Left, (d, _) => ((TextBox)d).View.InvalidateVisual())),
            MaxLengthProperty = DependencyProperty.Register("MaxLength", typeof(int), typeof(TextBox));

        public string Text { get => (string)GetValue(TextProperty)!; set => SetValue(TextProperty, value ?? ""); }
        public TextWrapping TextWrapping { get => (TextWrapping)GetValue(TextWrappingProperty)!; set => SetValue(TextWrappingProperty, value); }
        public TextAlignment TextAlignment { get => (TextAlignment)GetValue(TextAlignmentProperty)!; set => SetValue(TextAlignmentProperty, value); }
        public int MaxLength { get => (int)GetValue(MaxLengthProperty)!; set => SetValue(MaxLengthProperty, value); }
        public int LineCount => View.LineCount;
        public string SelectedText { get => View.Selected; set => View.Insert(value); }
        public int CaretIndex { get => View.Caret; set => View.Select(value, value); }
        public int SelectionStart { get => View.SelectionStart; set => View.Select(value, value + View.SelectionLength); }
        public int SelectionLength { get => View.SelectionLength; set => View.Select(View.SelectionStart, View.SelectionStart + value); }
        public void Select(int start, int length) => View.Select(start, start + length);
        public void Clear() => Text = "";
        public void ScrollToHome() => Host?.ScrollToTop();

        private protected override TextAlignment Alignment => TextAlignment;
        private protected override TextWrapping Wrapping => TextWrapping;
        private protected override int Limit => MaxLength;

        private protected override void TextEdited()
        {
            SetValue(TextProperty, View.Text);
            RaiseTextChanged();
        }
    }

    public class PasswordBox : TextBoxBase
    {
        public static readonly RoutedEvent PasswordChangedEvent = EventManager.RegisterRoutedEvent("PasswordChanged", RoutingStrategy.Bubble, typeof(PasswordBox));
        public event RoutedEventHandler PasswordChanged { add => AddHandler(PasswordChangedEvent, value); remove => RemoveHandler(PasswordChangedEvent, value); }
        public string Password { get => View.Text; set => View.Replace(value ?? ""); }
        public char PasswordChar => '\u2022';
        public void Clear() => Password = "";
        internal override bool IsSecret => true;
        private protected override void TextEdited() => RaiseEvent(new RoutedEventArgs(PasswordChangedEvent));
    }
}

namespace System.Windows.Controls.Primitives
{
    /// <summary>A field for text. The template has a ScrollViewer named PART_ContentHost that the text goes into.</summary>
    public abstract class TextBoxBase : Control
    {
        private static DependencyProperty Property<T>(string name, T value, PropertyChangedCallback? changed = null) => DependencyProperty.Register(name, typeof(T), typeof(TextBoxBase), new PropertyMetadata(value, changed));
        public static readonly DependencyProperty IsReadOnlyProperty = Property("IsReadOnly", false), IsReadOnlyCaretVisibleProperty = Property("IsReadOnlyCaretVisible", false), AcceptsReturnProperty = Property("AcceptsReturn", false),
            AcceptsTabProperty = Property("AcceptsTab", false), HorizontalScrollBarVisibilityProperty = Property("HorizontalScrollBarVisibility", ScrollBarVisibility.Hidden, (d, _) => ((TextBoxBase)d).ApplyBars()),
            VerticalScrollBarVisibilityProperty = Property("VerticalScrollBarVisibility", ScrollBarVisibility.Hidden, (d, _) => ((TextBoxBase)d).ApplyBars()), CaretBrushProperty = Property<Brush?>("CaretBrush", null), SelectionBrushProperty = Property<Brush?>("SelectionBrush", null),
            IsEmptyProperty = Property("IsEmpty", true);
        public static readonly RoutedEvent TextChangedEvent = EventManager.RegisterRoutedEvent("TextChanged", RoutingStrategy.Bubble, typeof(TextBoxBase));

        static TextBoxBase() => CursorProperty.OverrideMetadata(typeof(TextBoxBase), new PropertyMetadata(Cursors.IBeam));
        private protected TextBoxBase() => View = new TextView(this);

        public event Controls.TextChangedEventHandler TextChanged { add => AddHandler(TextChangedEvent, value); remove => RemoveHandler(TextChangedEvent, value); }
        public bool IsReadOnly { get => (bool)GetValue(IsReadOnlyProperty)!; set => SetValue(IsReadOnlyProperty, value); }
        public bool IsReadOnlyCaretVisible { get => (bool)GetValue(IsReadOnlyCaretVisibleProperty)!; set => SetValue(IsReadOnlyCaretVisibleProperty, value); }
        public bool AcceptsReturn { get => (bool)GetValue(AcceptsReturnProperty)!; set => SetValue(AcceptsReturnProperty, value); }
        public bool AcceptsTab { get => (bool)GetValue(AcceptsTabProperty)!; set => SetValue(AcceptsTabProperty, value); }
        public ScrollBarVisibility HorizontalScrollBarVisibility { get => (ScrollBarVisibility)GetValue(HorizontalScrollBarVisibilityProperty)!; set => SetValue(HorizontalScrollBarVisibilityProperty, value); }
        public ScrollBarVisibility VerticalScrollBarVisibility { get => (ScrollBarVisibility)GetValue(VerticalScrollBarVisibilityProperty)!; set => SetValue(VerticalScrollBarVisibilityProperty, value); }
        public Brush? CaretBrush { get => (Brush?)GetValue(CaretBrushProperty); set => SetValue(CaretBrushProperty, value); }
        public Brush? SelectionBrush { get => (Brush?)GetValue(SelectionBrushProperty); set => SetValue(SelectionBrushProperty, value); }

        /// <summary>For the hint that is shown while there is no text.</summary>
        public bool IsEmpty => (bool)GetValue(IsEmptyProperty)!;

        internal TextView View { get; }
        internal ScrollViewer? Host { get; private set; }
        internal virtual bool IsSecret => false;
        private protected virtual TextAlignment Alignment => TextAlignment.Left;
        private protected virtual TextWrapping Wrapping => TextWrapping.NoWrap;
        private protected virtual int Limit => 0;
        private protected abstract void TextEdited();
        private protected void RaiseTextChanged() => RaiseEvent(new Controls.TextChangedEventArgs { RoutedEvent = TextChangedEvent });

        /// <summary>Turning it off forgets what could be undone.</summary>
        public bool IsUndoEnabled { get => View.KeepsUndo; set => View.KeepsUndo = value; }

        public void SelectAll() => View.Select(0, View.Text.Length);
        public void Copy() => View.Copy();
        public void Cut() => View.Cut();
        public void Paste() => View.Paste();
        public bool Undo() => View.Undo();
        public bool Redo() => View.Redo();
        public void ScrollToEnd() => Host?.ScrollToEnd();
        public void AppendText(string text)
        {
            View.Select(View.Text.Length, View.Text.Length);
            View.Insert(text);
        }

        public override void OnApplyTemplate()
        {
            if (Host is not null)
                Host.Content = null;
            Host = GetTemplateChild("PART_ContentHost") as ScrollViewer;
            if (Host is null)
                return;
            Host.Content = View;
            ApplyBars();
        }

        private protected void ApplyBars()
        {
            if (Host is null)
                return;
            Host.HorizontalScrollBarVisibility = Wrapping == TextWrapping.NoWrap ? HorizontalScrollBarVisibility == ScrollBarVisibility.Disabled ? ScrollBarVisibility.Hidden : HorizontalScrollBarVisibility : ScrollBarVisibility.Disabled;
            Host.VerticalScrollBarVisibility = VerticalScrollBarVisibility;
        }

        internal override ContextMenu? DefaultContextMenu => ReadLocalValue(ContextMenuProperty) == DependencyProperty.UnsetValue && Style is null && Host is not null ? TextMenu.For(this) : null;

        // The keyboard and the mouse, which the text itself does not listen to: it belongs to this.

        protected override void OnGotKeyboardFocus(KeyboardFocusChangedEventArgs e)
        {
            // Tab selects what is in a field of one line, so that typing replaces it.
            if (Keyboard.WasUsed && !AcceptsReturn && Mouse.LeftButton == MouseButtonState.Released)
                SelectAll();
            View.FocusChanged(true);
        }

        protected override void OnLostKeyboardFocus(KeyboardFocusChangedEventArgs e) => View.FocusChanged(false);

        protected override void OnTextInput(TextCompositionEventArgs e)
        {
            if (IsReadOnly || e.Text.Length == 0 || char.IsControl(e.Text[0]))
                return;
            View.Insert(e.Text, typed: true);
            e.Handled = true;
        }

        protected override void OnKeyDown(KeyEventArgs e)
        {
            // Without the text in it, it only records keys.
            if (Host is not null)
                e.Handled = View.KeyPressed(e.Key);
        }

        protected override void OnMouseDown(MouseButtonEventArgs e)
        {
            base.OnMouseDown(e);
            if (e.ChangedButton is not (MouseButton.Left or MouseButton.Right))
                return;
            Focus();
            if (Host is null)
                return;
            int at = View.IndexAt(e.GetPosition(View));
            if (e.ChangedButton == MouseButton.Right)
            {
                if (at < View.SelectionStart || at > View.SelectionStart + View.SelectionLength)
                    View.Select(at, at);
                return;
            }

            e.Handled = true;
            CaptureMouse();
            if (e.ClickCount == 2)
                View.SelectWord(at);
            else if (e.ClickCount > 2)
                View.SelectLine(at);
            else
                View.Select((Keyboard.Modifiers & ModifierKeys.Shift) != 0 ? View.Anchor : at, at);
        }

        protected override void OnMouseMove(MouseEventArgs e)
        {
            if (IsMouseCaptured && Host is not null)
                View.Select(View.Anchor, View.IndexAt(e.GetPosition(View)));
        }

        protected override void OnMouseUp(MouseButtonEventArgs e)
        {
            if (e.ChangedButton != MouseButton.Left || !IsMouseCaptured)
                return;
            ReleaseMouseCapture();
            e.Handled = true;
        }

        /// <summary>Cut, copy and paste, for a field that has no menu of its own.</summary>
        private static class TextMenu
        {
            /// <summary>The words, in the language of the app.</summary>
            private static MenuItem Item(string text, string keys, bool enabled, Action action)
            {
                var item = new MenuItem { Header = TextCommands.Translate(text), InputGestureText = OperatingSystem.IsMacOS() ? "\u2318" + keys : "Ctrl+" + keys, IsEnabled = enabled };
                item.Click += (_, _) => action();
                return item;
            }

            public static ContextMenu For(TextBoxBase box)
            {
                bool selected = box.View.SelectionLength > 0, writes = !box.IsReadOnly;
                var menu = new ContextMenu();
                if (writes)
                    menu.Items.Add(Item("Cut", "X", selected && !box.IsSecret, box.Cut));
                menu.Items.Add(Item("Copy", "C", selected && !box.IsSecret, box.Copy));
                if (writes)
                    menu.Items.Add(Item("Paste", "V", true, box.Paste));
                menu.Items.Add(new Separator());
                menu.Items.Add(Item("Select all", "A", box.View.Text.Length > 0, box.SelectAll));
                return menu;
            }
        }

        /// <summary>The text of a field: draws it with the cursor and the selection, and changes it.</summary>
        internal sealed class TextView : FrameworkElement
        {
            private sealed record State(string Text, int Anchor, int Caret);

            private readonly TextBoxBase _box;
            private readonly DispatcherTimer _blink = new() { Interval = TimeSpan.FromMilliseconds(530) };
            private readonly Stack<State> _undo = [], _redo = [];
            private TextLayout? _layout;
            private double _layoutWidth;
            private string _preedit = "";
            private bool _caretShown, _typing;
            private double? _column;

            public TextView(TextBoxBase box)
            {
                _box = box;
                IsHitTestVisible = false;
                _blink.Tick += (_, _) =>
                {
                    _caretShown = !_caretShown;
                    InvalidateVisual();
                };
            }

            public bool KeepsUndo
            {
                get;
                set
                {
                    field = value;
                    _undo.Clear();
                    _redo.Clear();
                }
            } = true;

            public string Text { get; private set; } = "";
            public int Anchor { get; private set; }
            public int Caret { get; private set; }
            public int SelectionStart => Math.Min(Anchor, Caret);
            public int SelectionLength => Math.Abs(Anchor - Caret);
            public string Selected => Text.Substring(SelectionStart, SelectionLength);
            public int LineCount => Layout.Rows.Count;

            // Drawing

            private string Shown(string text) => _box.IsSecret ? new string('\u2022', text.Length) : text;

            private TextLayout Layout
            {
                get
                {
                    double width = _box.Wrapping == TextWrapping.NoWrap ? double.PositiveInfinity : Math.Max(1, _wrapWidth);
                    if (_layout is not null && _layoutWidth == width)
                        return _layout;
                    _layoutWidth = width;
                    var runs = new List<TextRun>();
                    void Add(string text, bool underlined)
                    {
                        if (text.Length > 0 || runs.Count == 0 && !underlined)
                            runs.Add(new TextRun(Shown(text), _box.FontFamily, _box.FontSize, _box.FontWeight, FontStyles.Normal, _box.Foreground, underlined));
                    }

                    // What is being composed, in Chinese for example, stands at the cursor until it is chosen.
                    Add(_preedit.Length == 0 ? Text : Text[..Caret], false);
                    if (_preedit.Length > 0)
                    {
                        Add(_preedit, true);
                        Add(Text[Caret..], false);
                    }

                    return _layout = new TextLayout(runs, width, _box.Wrapping, TextTrimming.None, rightToLeft: IsRightToLeft);
                }
            }

            private double _wrapWidth = double.PositiveInfinity;

            protected override Size MeasureOverride(Size availableSize)
            {
                (_layout, _wrapWidth) = (null, availableSize.Width);
                return new Size(Math.Min(availableSize.Width, Layout.Width + 1.5), Layout.Height);
            }

            protected override Size ArrangeOverride(Size finalSize)
            {
                if (_box.Wrapping != TextWrapping.NoWrap)
                    _wrapWidth = finalSize.Width;
                return finalSize;
            }

            private double Width_ => Math.Max(0, RenderSize.Width - 1.5);
            private TextAlignment Alignment => OnScreen(_box.Alignment);

            /// <summary>The half unit at the end is for the cursor, also when that is on the left.</summary>
            private double Start => IsRightToLeft ? RenderSize.Width - Width_ : 0;
            private Rect ReadableCaret
            {
                get
                {
                    var caret = Layout.CaretAt(Caret + _preedit.Length, Width_, Alignment);
                    caret.Offset(Start, 0);
                    return caret;
                }
            }

            internal Rect CaretArea
            {
                get
                {
                    var caret = ReadableCaret;
                    return new Rect(Readable(caret.TopLeft), caret.Size);
                }
            }

            protected override void OnRender(DrawingContext drawingContext)
            {
                var layout = Layout;
                PushReadable(drawingContext);
                if (SelectionLength > 0 && _preedit.Length == 0)
                {
                    var brush = _box.SelectionBrush ?? _box.TryFindResource("TextSelectionBrush") as Brush ?? Brushes.DodgerBlue;
                    if (!_box.IsKeyboardFocusWithin)
                        drawingContext.PushOpacity(0.5);
                    foreach (var area in layout.AreasOf(SelectionStart, SelectionStart + SelectionLength, Width_, Alignment))
                        drawingContext.DrawRectangle(brush, null, area with { X = area.X + Start });
                    if (!_box.IsKeyboardFocusWithin)
                        drawingContext.Pop();
                }

                layout.Draw(drawingContext, new Point(Start, 0), Width_, Alignment);
                if (_caretShown)
                {
                    var caret = ReadableCaret;
                    double thickness = OperatingSystem.IsMacOS() ? 2 : 1;
                    drawingContext.DrawRectangle(_box.CaretBrush ?? _box.TryFindResource("TextCaretBrush") as Brush ?? _box.Foreground, null, new Rect(Math.Max(0, caret.X - thickness / 2), caret.Y, thickness, caret.Height));
                }

                drawingContext.Pop();
            }

            public int IndexAt(Point point) => Layout.IndexAt(Readable(point) - new Vector(Start, 0), Width_, Alignment);

            private void Refresh()
            {
                _layout = null;
                InvalidateMeasure();
                InvalidateVisual();
            }

            protected override void OnPropertyChanged(DependencyPropertyChangedEventArgs e)
            {
                base.OnPropertyChanged(e);
                if (e.Property.OwnerType == typeof(Documents.TextElement))
                    Refresh();
            }

            public void FocusChanged(bool has)
            {
                Compose("");
                if (has)
                    ShowCaret();
                else
                {
                    _blink.Stop();
                    _caretShown = false;
                }

                InvalidateVisual();
            }

            private void ShowCaret()
            {
                if (!_box.IsKeyboardFocused || _box.IsReadOnly && !_box.IsReadOnlyCaretVisible)
                    return;
                _caretShown = true;
                _blink.Stop();
                _blink.Start();
                InvalidateVisual();
                Dispatcher.BeginInvoke(() =>
                {
                    if (Surface is null)
                        return;
                    var caret = CaretArea;
                    BringIntoView(new Rect(Math.Max(0, caret.X - 1), caret.Y, 2.5, caret.Height));
                    Surface.CaretMoved(this);
                }, DispatcherPriority.Loaded);
            }

            /// <summary>What the input method shows before the text is final.</summary>
            public void Compose(string text)
            {
                if (_preedit == text)
                    return;
                _preedit = text;
                Refresh();
                ShowCaret();
            }

            // Changing

            public void Select(int anchor, int caret)
            {
                Anchor = Math.Clamp(anchor, 0, Text.Length);
                Caret = Math.Clamp(caret, 0, Text.Length);
                (_column, _typing) = (null, false);
                ShowCaret();
                InvalidateVisual();
            }

            /// <summary>Another text from the app itself. It can't be undone.</summary>
            public void Replace(string text)
            {
                if (text == Text)
                    return;
                Text = text;
                Anchor = Caret = Math.Min(Caret, text.Length);
                _undo.Clear();
                _redo.Clear();
                Changed();
            }

            private void Changed()
            {
                _box.SetValue(IsEmptyProperty, Text.Length == 0);
                Refresh();
                ShowCaret();
                _box.TextEdited();
            }

            private void Remember(bool typed)
            {
                // A whole word is undone at once, not letter by letter.
                if (KeepsUndo && (!typed || !_typing))
                    _undo.Push(new State(Text, Anchor, Caret));
                _typing = typed;
                _redo.Clear();
            }

            public void Insert(string text, bool typed = false)
            {
                if (!_box.AcceptsReturn)
                    text = text.ReplaceLineEndings(" ");
                else
                    text = text.ReplaceLineEndings("\n");
                if (_box.Limit > 0)
                    text = text[..Math.Clamp(_box.Limit - Text.Length + SelectionLength, 0, text.Length)];
                if (text.Length == 0 && SelectionLength == 0)
                    return;
                Remember(typed && text != " ");
                bool typing = _typing;
                int start = SelectionStart;
                Text = Text.Remove(start, SelectionLength).Insert(start, text);
                Anchor = Caret = start + text.Length;
                _column = null;
                Changed();
                _typing = typing;
            }

            private void Delete(int to)
            {
                if (SelectionLength == 0)
                    Anchor = Math.Clamp(to, 0, Text.Length);
                if (SelectionLength == 0)
                    return;
                Insert("");
            }

            public bool Undo() => Go(_undo, _redo);
            public bool Redo() => Go(_redo, _undo);

            private bool Go(Stack<State> from, Stack<State> to)
            {
                if (_box.IsReadOnly || !from.TryPop(out var state))
                    return false;
                to.Push(new State(Text, Anchor, Caret));
                (Text, Anchor, Caret, _typing) = (state.Text, state.Anchor, state.Caret, false);
                Changed();
                return true;
            }

            public void Copy()
            {
                if (SelectionLength > 0 && !_box.IsSecret)
                    _ = Clipboards.SetText(Selected);
            }

            public void Cut()
            {
                if (_box.IsReadOnly || SelectionLength == 0 || _box.IsSecret)
                    return;
                Copy();
                Insert("");
            }

            public async void Paste()
            {
                if (!_box.IsReadOnly && await Clipboards.GetText() is { Length: > 0 } text)
                    Insert(text);
            }

            // Moving

            private int Step(int from, int direction)
            {
                int to = from + direction;
                if (to <= 0 || to >= Text.Length)
                    return Math.Clamp(to, 0, Text.Length);
                // An emoji, or a letter with its accents, is one step.
                var starts = Globalization.StringInfo.ParseCombiningCharacters(Text);
                int index = Array.BinarySearch(starts, to);
                return index >= 0 ? to : direction > 0 ? ~index < starts.Length ? starts[~index] : Text.Length : starts[~index - 1];
            }

            private static int Kind(char c) => char.IsWhiteSpace(c) ? 0 : char.IsLetterOrDigit(c) || c == '_' ? 1 : 2;

            private int Word(int from, int direction)
            {
                if (_box.IsSecret)
                    return direction > 0 ? Text.Length : 0;
                int at = from;
                if (direction < 0)
                {
                    while (at > 0 && Kind(Text[at - 1]) == 0) at--;
                    for (int kind = at > 0 ? Kind(Text[at - 1]) : 0; at > 0 && Kind(Text[at - 1]) == kind;) at--;
                    return at;
                }

                if (OperatingSystem.IsMacOS())
                    while (at < Text.Length && Kind(Text[at]) == 0) at++;
                for (int kind = at < Text.Length ? Kind(Text[at]) : 0; at < Text.Length && Kind(Text[at]) == kind;) at++;
                if (!OperatingSystem.IsMacOS())
                    while (at < Text.Length && Kind(Text[at]) == 0) at++;
                return at;
            }

            public void SelectWord(int at)
            {
                if (_box.IsSecret || Text.Length == 0)
                {
                    Select(0, Text.Length);
                    return;
                }

                int start = Math.Min(at, Text.Length - 1), end = start, kind = Kind(Text[start]);
                while (start > 0 && Kind(Text[start - 1]) == kind) start--;
                while (end < Text.Length && Kind(Text[end]) == kind) end++;
                Select(start, end);
            }

            public void SelectLine(int at)
            {
                int start = at > 0 ? Text.LastIndexOf('\n', at - 1) + 1 : 0, end = Text.IndexOf('\n', at);
                Select(start, end < 0 ? Text.Length : end);
            }

            private (int Start, int End) Row(int index)
            {
                var row = Layout.Rows.FindLast(row => row.Start <= index) ?? Layout.Rows[0];
                return (row.Start, row.End);
            }

            private int Vertical(double by)
            {
                var caret = CaretArea;
                double column = _column ?? caret.X, y = caret.Y + caret.Height / 2 + by;
                if (y < 0)
                    return 0;
                if (y > Layout.Height)
                    return Text.Length;
                int to = IndexAt(new Point(column, y));
                _keep = column;
                return to;
            }

            private double? _keep;

            /// <summary>True when the key did something here.</summary>
            public bool KeyPressed(Key key)
            {
                var modifiers = Keyboard.Modifiers;
                bool mac = OperatingSystem.IsMacOS(), shift = (modifiers & ModifierKeys.Shift) != 0, command = (modifiers & ModifierKeys.Control) != 0, alt = (modifiers & ModifierKeys.Alt) != 0;
                bool byWord = mac ? alt : command, toEnd = mac && command, writes = !_box.IsReadOnly;

                if (command && !alt)
                {
                    switch (key)
                    {
                        case Key.A: Select(0, Text.Length); return true;
                        case Key.C or Key.Insert: Copy(); return true;
                        case Key.X: Cut(); return true;
                        case Key.V: Paste(); return true;
                        case Key.Z: _ = shift ? Redo() : Undo(); return true;
                        case Key.Y when !mac: Redo(); return true;
                    }
                }

                switch (key)
                {
                    case Key.Insert when shift && writes: Paste(); return true;
                    case Key.Back when writes: Delete(toEnd ? Row(Caret).Start : byWord ? Word(Caret, -1) : Step(Caret, -1)); return true;
                    case Key.Delete when writes:
                        if (shift && !mac)
                            Cut();
                        else
                            Delete(byWord ? Word(Caret, 1) : Step(Caret, 1));
                        return true;
                    case Key.Enter when _box.AcceptsReturn && writes: Insert("\n"); return true;
                    case Key.Tab when _box.AcceptsTab && writes && modifiers == ModifierKeys.None: Insert("\t"); return true;
                }

                _keep = null;
                // To the left is on in Arabic and Hebrew.
                if (key is Key.Left or Key.Right && Layout.ReadsLeftAt(Caret))
                    key = key == Key.Left ? Key.Right : Key.Left;
                int? to = key switch
                {
                    Key.Left when SelectionLength > 0 && !shift && !byWord && !toEnd => SelectionStart,
                    Key.Right when SelectionLength > 0 && !shift && !byWord && !toEnd => SelectionStart + SelectionLength,
                    Key.Left => toEnd ? Row(Caret).Start : byWord ? Word(Caret, -1) : Step(Caret, -1),
                    Key.Right => toEnd ? Row(Caret).End : byWord ? Word(Caret, 1) : Step(Caret, 1),
                    Key.Up when toEnd => 0,
                    Key.Down when toEnd => Text.Length,
                    Key.Up when _box.AcceptsReturn || Layout.Rows.Count > 1 || mac => Vertical(-CaretArea.Height),
                    Key.Down when _box.AcceptsReturn || Layout.Rows.Count > 1 || mac => Vertical(CaretArea.Height),
                    Key.PageUp when _box.AcceptsReturn => Vertical(-(_box.Host?.ViewportHeight ?? 0)),
                    Key.PageDown when _box.AcceptsReturn => Vertical(_box.Host?.ViewportHeight ?? 0),
                    Key.Home => command && !mac ? 0 : Row(Caret).Start,
                    Key.End => command && !mac ? Text.Length : Row(Caret).End,
                    _ => null
                };
                if (to is not { } caret)
                    return false;
                var column = _keep;
                Select(shift ? Anchor : caret, caret);
                _column = column;
                return true;
            }
        }
    }

    /// <summary>The few words the toolkit shows itself.</summary>
    public static class TextCommands
    {
        public static Func<string, string> Translate { get; set; } = text => text;
    }
}

namespace Wpf.Ui.Controls
{
    using System.Windows;

    /// <summary>With a hint while it is empty, an icon, and a button that empties it.</summary>
    public class TextBox : System.Windows.Controls.TextBox
    {
        public static readonly DependencyProperty PlaceholderTextProperty = DependencyProperty.Register("PlaceholderText", typeof(string), typeof(TextBox), new PropertyMetadata("")), IconProperty = DependencyProperty.Register("Icon", typeof(object), typeof(TextBox), new PropertyMetadata(null, (d, e) =>
            {
                ((TextBox)d).RemoveLogicalChild(e.OldValue);
                ((TextBox)d).AddLogicalChild(e.NewValue);
            })),
            ClearButtonEnabledProperty = DependencyProperty.Register("ClearButtonEnabled", typeof(bool), typeof(TextBox), new PropertyMetadata(true)), ShowClearButtonProperty = DependencyProperty.Register("ShowClearButton", typeof(bool), typeof(TextBox));

        public string PlaceholderText { get => (string)GetValue(PlaceholderTextProperty)!; set => SetValue(PlaceholderTextProperty, value); }
        public object? Icon { get => GetValue(IconProperty); set => SetValue(IconProperty, value); }
        public bool ClearButtonEnabled { get => (bool)GetValue(ClearButtonEnabledProperty)!; set => SetValue(ClearButtonEnabledProperty, value); }

        public override void OnApplyTemplate()
        {
            base.OnApplyTemplate();
            if (GetTemplateChild("PART_Clear") is ButtonBase clear)
                clear.Click += (_, _) =>
                {
                    Clear();
                    Focus();
                };
        }

        protected override void OnPropertyChanged(DependencyPropertyChangedEventArgs e)
        {
            base.OnPropertyChanged(e);
            if (e.Property == IsEmptyProperty || e.Property == ClearButtonEnabledProperty || e.Property == IsKeyboardFocusWithinProperty)
                SetValue(ShowClearButtonProperty, ClearButtonEnabled && !IsEmpty && !IsReadOnly);
        }
    }
}
