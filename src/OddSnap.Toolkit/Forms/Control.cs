using System.Collections;
using System.Drawing;
using Avalonia.Threading;
using OddSnap.Toolkit;

namespace System.Windows.Forms;

using Point = System.Drawing.Point;
using Size = System.Drawing.Size;

/// <summary>
/// A part of a window that paints itself. There is one real window per <see cref="Form"/>; everything in it is painted
/// into the same picture.
/// </summary>
public class Control : IWin32Window, IDisposable
{
    private Rectangle _bounds;
    private bool _visible = true;
    private Color _back = Color.Empty, _fore = Color.Empty;
    private Font? _font;
    private Cursor? _cursor;
    private string _text = "";
    private DockStyle _dock;

    public Control() => Controls = new ControlCollection(this);

    public ControlCollection Controls { get; }
    public Control? Parent { get; internal set; }
    public string Name { get; set; } = "";
    public object? Tag { get; set; }
    public bool Enabled { get; set; } = true;
    public bool TabStop { get; set; } = true;
    public int TabIndex { get; set; }
    public bool AllowDrop { get; set; }
    public Padding Padding { get; set; }
    public Padding Margin { get; set; }
    public Size MinimumSize { get; set; }
    public Size MaximumSize { get; set; }
    public string? AccessibleName { get; set; }
    public AccessibleRole AccessibleRole { get; set; }
    protected bool DoubleBuffered { get; set; }
    protected bool ResizeRedraw { get; set; }
    public bool IsDisposed { get; private set; }
    public bool Disposing { get; private set; }

    public Form? FindForm()
    {
        var control = this;
        while (control is not null and not Form)
            control = control.Parent;
        return control as Form;
    }

    public virtual IntPtr Handle => FindForm() is { } form && form != this ? form.Handle : 0;
    public virtual bool IsHandleCreated => FindForm() is { } form && form != this && form.IsHandleCreated;
    protected virtual CreateParams CreateParams => new();
    protected void SetStyle(ControlStyles styles, bool on) { }
    protected void UpdateStyles() { }
    protected virtual void WndProc(ref Message m) { }
    internal IntPtr Send(int message, Point screen)
    {
        var m = new Message { HWnd = Handle, Msg = message, LParam = (nint)((screen.Y << 16) | (screen.X & 0xFFFF)), Result = 1 };
        WndProc(ref m);
        return m.Result;
    }

    // Size and position

    public Rectangle Bounds
    {
        get => _bounds;
        set
        {
            value.Width = Math.Max(value.Width, MinimumSize.Width);
            value.Height = Math.Max(value.Height, MinimumSize.Height);
            if (value == _bounds)
                return;
            var before = _bounds;
            _bounds = value;
            MoveTo(value);
            Moved(before);
        }
    }

    /// <summary>The system moved or resized it, so it isn't asked to.</summary>
    internal void WasMoved(Rectangle bounds)
    {
        if (bounds == _bounds)
            return;
        var before = _bounds;
        _bounds = bounds;
        Moved(before);
    }

    private void Moved(Rectangle before)
    {
        if (before.Location != _bounds.Location)
            OnLocationChanged(EventArgs.Empty);
        if (before.Size != _bounds.Size)
        {
            PerformLayout();
            OnResize(EventArgs.Empty);
            OnClientSizeChanged(EventArgs.Empty);
            OnSizeChanged(EventArgs.Empty);
        }

        if (Parent is not null)
            Parent.Invalidate(Rectangle.Union(before, _bounds));
        else if (before.Size != _bounds.Size)
            Invalidate();
    }

    private protected virtual void MoveTo(Rectangle bounds) { }

    public void SetBounds(int x, int y, int width, int height) => Bounds = new Rectangle(x, y, width, height);
    public Point Location { get => _bounds.Location; set => Bounds = new Rectangle(value, _bounds.Size); }
    public Size Size { get => _bounds.Size; set => Bounds = new Rectangle(_bounds.Location, value); }
    public Size ClientSize { get => Size; set => Size = value; }
    public int Left { get => _bounds.X; set => Location = new Point(value, Top); }
    public int Top { get => _bounds.Y; set => Location = new Point(Left, value); }
    public int Width { get => _bounds.Width; set => Size = new Size(value, Height); }
    public int Height { get => _bounds.Height; set => Size = new Size(Width, value); }
    public int Right => _bounds.Right;
    public int Bottom => _bounds.Bottom;
    public Rectangle ClientRectangle => new(Point.Empty, Size);
    public virtual Rectangle DisplayRectangle => ClientRectangle;

    public DockStyle Dock
    {
        get => _dock;
        set
        {
            _dock = value;
            Parent?.PerformLayout();
        }
    }

    public void SuspendLayout() { }
    public void ResumeLayout() => PerformLayout();
    public void ResumeLayout(bool now) { if (now) PerformLayout(); }

    public void PerformLayout()
    {
        var room = DisplayRectangle;
        // The last one added gets its place first, as in Windows Forms.
        for (int i = Controls.Count - 1; i >= 0; i--)
        {
            var control = Controls[i];
            if (control.Dock == DockStyle.None || !control._visible)
                continue;
            switch (control.Dock)
            {
                case DockStyle.Top:
                    control.Bounds = new Rectangle(room.X, room.Y, room.Width, control.Height);
                    room = Rectangle.FromLTRB(room.Left, room.Top + control.Height, room.Right, room.Bottom);
                    break;
                case DockStyle.Bottom:
                    control.Bounds = new Rectangle(room.X, room.Bottom - control.Height, room.Width, control.Height);
                    room.Height -= control.Height;
                    break;
                case DockStyle.Left:
                    control.Bounds = new Rectangle(room.X, room.Y, control.Width, room.Height);
                    room = Rectangle.FromLTRB(room.Left + control.Width, room.Top, room.Right, room.Bottom);
                    break;
                case DockStyle.Right:
                    control.Bounds = new Rectangle(room.Right - control.Width, room.Y, control.Width, room.Height);
                    room.Width -= control.Width;
                    break;
                default:
                    control.Bounds = room;
                    break;
            }
        }

        OnLayout(new LayoutEventArgs());
    }

    private Point ScreenOrigin
    {
        get
        {
            var origin = Point.Empty;
            for (var control = this; control is not null; control = control.Parent)
                origin.Offset(control.Location);
            return origin;
        }
    }

    public Point PointToScreen(Point point)
    {
        var origin = ScreenOrigin;
        return new Point(point.X + origin.X, point.Y + origin.Y);
    }

    public Point PointToClient(Point point)
    {
        var origin = ScreenOrigin;
        return new Point(point.X - origin.X, point.Y - origin.Y);
    }

    public Rectangle RectangleToScreen(Rectangle area) => new(PointToScreen(area.Location), area.Size);
    public Rectangle RectangleToClient(Rectangle area) => new(PointToClient(area.Location), area.Size);

    // Looks

    public virtual Color BackColor
    {
        get => _back.IsEmpty ? Parent?.BackColor ?? SystemColors.Control : _back;
        set { _back = value; Invalidate(); }
    }

    public virtual Color ForeColor
    {
        get => _fore.IsEmpty ? Parent?.ForeColor ?? SystemColors.ControlText : _fore;
        set { _fore = value; Invalidate(); }
    }

    public virtual Font Font
    {
        get => _font ?? Parent?.Font ?? SystemFonts.DefaultFont;
        set { _font = value; Invalidate(); }
    }

    public virtual string Text
    {
        get => _text;
        set
        {
            value ??= "";
            if (value == _text)
                return;
            _text = value;
            OnTextChanged(EventArgs.Empty);
            Invalidate();
        }
    }

    public virtual Cursor Cursor
    {
        get => _cursor ?? Parent?.Cursor ?? Cursors.Default;
        set
        {
            if (ReferenceEquals(value, _cursor))
                return;
            _cursor = value;
            FindForm()?.ShowCursor();
        }
    }

    public Region? Region { get; set; }

    public virtual bool Visible
    {
        get => _visible && (Parent?.Visible ?? true);
        set
        {
            if (_visible == value)
                return;
            _visible = value;
            OnVisibleChanged(EventArgs.Empty);
            Parent?.PerformLayout();
            Parent?.Invalidate(_bounds);
        }
    }

    public void Show() => Visible = true;
    public void Hide() => Visible = false;

    // Painting

    public void Invalidate() => Invalidate(ClientRectangle);
    public void Invalidate(bool children) => Invalidate();
    public void Invalidate(Region region)
    {
        var bounds = region.Skia.Bounds;
        Invalidate(Rectangle.FromLTRB(bounds.Left, bounds.Top, bounds.Right, bounds.Bottom));
    }

    public virtual void Invalidate(Rectangle area)
    {
        area.Intersect(ClientRectangle);
        if (area.IsEmpty)
            return;
        area.Offset(Location);
        Parent?.Invalidate(area);
    }

    public virtual void Update() => FindForm()?.Update();
    public void Refresh() { Invalidate(); Update(); }

    internal void PaintTo(Graphics graphics, Rectangle clip)
    {
        var before = graphics.Save();
        var e = new PaintEventArgs(graphics, clip);
        OnPaintBackground(e);
        graphics.Restore(before);
        before = graphics.Save();
        OnPaint(e);
        graphics.Restore(before);

        for (int i = Controls.Count - 1; i >= 0; i--)
        {
            var control = Controls[i];
            var part = Rectangle.Intersect(clip, control.Bounds);
            if (!control._visible || part.IsEmpty)
                continue;
            before = graphics.Save();
            graphics.TranslateTransform(control.Left, control.Top);
            part.Offset(-control.Left, -control.Top);
            graphics.SetClip(part, Drawing.Drawing2D.CombineMode.Intersect);
            control.PaintTo(graphics, part);
            graphics.Restore(before);
        }
    }

    protected virtual void OnPaintBackground(PaintEventArgs e)
    {
        using var brush = new SolidBrush(BackColor);
        e.Graphics.FillRectangle(brush, e.ClipRectangle);
    }

    protected virtual void OnPaint(PaintEventArgs e) => Paint?.Invoke(this, e);

    // Keyboard and mouse

    public static Keys ModifierKeys { get; internal set; }
    public static MouseButtons MouseButtons { get; internal set; }
    public static Point MousePosition => Forms.Cursor.Position;

    public bool Capture
    {
        get => FindForm()?.Captured == this;
        set
        {
            if (FindForm() is not { } form || (form.Captured == this) == value)
                return;
            form.Captured = value ? this : null;
            if (!value)
                OnMouseCaptureChanged(EventArgs.Empty);
        }
    }

    public virtual bool CanFocus => Visible && Enabled;
    public bool Focused => FindForm()?.ActiveControl == this;
    public bool ContainsFocus => Focused || Controls.Any(control => control.ContainsFocus);

    public virtual bool Focus()
    {
        if (FindForm() is not { } form)
            return false;
        form.ActiveControl = this;
        return true;
    }

    public void Select() => Focus();
    public void BringToFront() => Parent?.Controls.MoveTo(this, 0);
    public void SendToBack() => Parent?.Controls.MoveTo(this, Parent.Controls.Count - 1);

    /// <summary>The innermost control there, or this one. A control can answer that the mouse goes through it.</summary>
    internal Control ControlAt(ref Point point)
    {
        const int NcHitTest = 0x84, Transparent = -1;
        foreach (var control in Controls)
        {
            if (!control._visible || !control.Enabled || !control.Bounds.Contains(point))
                continue;
            if (control.Send(NcHitTest, PointToScreen(point)) == Transparent)
                continue;
            point.Offset(-control.Left, -control.Top);
            return control.ControlAt(ref point);
        }

        return this;
    }

    protected virtual bool IsInputKey(Keys keyData) => false;

    /// <summary>Whether to show which control has the keyboard: only after it was used to move around.</summary>
    protected bool ShowFocusCues => _usesKeyboard;
    private static bool _usesKeyboard;

    public event PreviewKeyDownEventHandler? PreviewKeyDown;

    protected virtual bool ProcessCmdKey(ref Message msg, Keys keyData) => Parent?.ProcessCmdKey(ref msg, keyData) ?? false;

    internal bool KeyIsDown(Keys keyData)
    {
        _usesKeyboard |= (keyData & Keys.KeyCode) is Keys.Tab or Keys.Left or Keys.Right or Keys.Up or Keys.Down;
        if (PreviewKeyDown is not null)
        {
            var preview = new PreviewKeyDownEventArgs(keyData);
            PreviewKeyDown(this, preview);
            if (preview.IsInputKey)
                return true;
        }

        var message = new Message { HWnd = Handle, Msg = 0x100, WParam = (nint)(keyData & Keys.KeyCode) };
        if (ProcessCmdKey(ref message, keyData))
            return true;
        var e = new KeyEventArgs(keyData);
        if (FindForm() is { KeyPreview: true } form && form != this)
            form.SendKeyDown(e);
        if (!e.Handled)
            OnKeyDown(e);
        return e.Handled;
    }

    internal void KeyIsUp(Keys keyData)
    {
        var e = new KeyEventArgs(keyData);
        if (FindForm() is { KeyPreview: true } form && form != this)
            form.SendKeyUp(e);
        if (!e.Handled)
            OnKeyUp(e);
    }

    internal virtual void TextIsTyped(string text)
    {
        foreach (char character in text)
            OnKeyPress(new KeyPressEventArgs(character));
    }

    internal void MouseIsDown(MouseEventArgs e) => OnMouseDown(e);
    internal void MouseHasMoved(MouseEventArgs e) => OnMouseMove(e);
    internal void MouseIsUp(MouseEventArgs e, bool inside)
    {
        if (inside)
        {
            if (e.Clicks == 2)
            {
                OnDoubleClick(e);
                OnMouseDoubleClick(e);
            }
            else if (e.Button == MouseButtons.Left)
            {
                OnClick(e);
                OnMouseClick(e);
            }
            else
            {
                OnMouseClick(e);
            }
        }

        if (!IsDisposed)
            OnMouseUp(e);
    }

    internal void MouseWheelTurns(HandledMouseEventArgs e)
    {
        OnMouseWheel(e);
        if (!e.Handled)
            Parent?.MouseWheelTurns(e);
    }

    internal void MouseIsOver(bool over)
    {
        if (over)
            OnMouseEnter(EventArgs.Empty);
        else
            OnMouseLeave(EventArgs.Empty);
    }

    internal void DraggedOver(DragEventArgs e, bool first)
    {
        if (first)
            OnDragEnter(e);
        else
            OnDragOver(e);
    }

    internal void Dropped(DragEventArgs e) => OnDragDrop(e);

    // Events

    public event PaintEventHandler? Paint;
    public event MouseEventHandler? MouseDown, MouseMove, MouseUp, MouseWheel, MouseClick, MouseDoubleClick;
    public event EventHandler? Click, DoubleClick, MouseEnter, MouseLeave, MouseCaptureChanged, TextChanged, VisibleChanged, SizeChanged, Resize,
        LocationChanged, GotFocus, LostFocus, HandleCreated, HandleDestroyed, Disposed, ClientSizeChanged;
    public event KeyEventHandler? KeyDown, KeyUp;
    public event KeyPressEventHandler? KeyPress;

    protected virtual void OnMouseDown(MouseEventArgs e) => MouseDown?.Invoke(this, e);
    protected virtual void OnMouseMove(MouseEventArgs e) => MouseMove?.Invoke(this, e);
    protected virtual void OnMouseUp(MouseEventArgs e) => MouseUp?.Invoke(this, e);
    protected virtual void OnMouseWheel(MouseEventArgs e) => MouseWheel?.Invoke(this, e);
    protected virtual void OnMouseClick(MouseEventArgs e) => MouseClick?.Invoke(this, e);
    protected virtual void OnMouseDoubleClick(MouseEventArgs e) => MouseDoubleClick?.Invoke(this, e);
    protected virtual void OnClick(EventArgs e) => Click?.Invoke(this, e);
    protected virtual void OnDoubleClick(EventArgs e) => DoubleClick?.Invoke(this, e);
    protected virtual void OnMouseEnter(EventArgs e) => MouseEnter?.Invoke(this, e);
    protected virtual void OnMouseLeave(EventArgs e) => MouseLeave?.Invoke(this, e);
    protected virtual void OnMouseCaptureChanged(EventArgs e) => MouseCaptureChanged?.Invoke(this, e);
    internal void SendKeyDown(KeyEventArgs e) => OnKeyDown(e);
    internal void SendKeyUp(KeyEventArgs e) => OnKeyUp(e);
    internal void SendFocus(bool got)
    {
        if (got)
            OnGotFocus(EventArgs.Empty);
        else
            OnLostFocus(EventArgs.Empty);
    }

    protected virtual void OnKeyDown(KeyEventArgs e) => KeyDown?.Invoke(this, e);
    protected virtual void OnKeyUp(KeyEventArgs e) => KeyUp?.Invoke(this, e);
    protected virtual void OnKeyPress(KeyPressEventArgs e) => KeyPress?.Invoke(this, e);
    protected virtual void OnTextChanged(EventArgs e) => TextChanged?.Invoke(this, e);
    protected virtual void OnVisibleChanged(EventArgs e) => VisibleChanged?.Invoke(this, e);
    protected virtual void OnSizeChanged(EventArgs e) => SizeChanged?.Invoke(this, e);
    protected virtual void OnClientSizeChanged(EventArgs e) => ClientSizeChanged?.Invoke(this, e);
    protected virtual void OnResize(EventArgs e) => Resize?.Invoke(this, e);
    protected virtual void OnLocationChanged(EventArgs e) => LocationChanged?.Invoke(this, e);
    protected virtual void OnLayout(LayoutEventArgs e) { }
    protected virtual void OnGotFocus(EventArgs e) => GotFocus?.Invoke(this, e);
    protected virtual void OnLostFocus(EventArgs e) => LostFocus?.Invoke(this, e);
    protected virtual void OnHandleCreated(EventArgs e) => HandleCreated?.Invoke(this, e);
    protected virtual void OnHandleDestroyed(EventArgs e) => HandleDestroyed?.Invoke(this, e);
    protected virtual void OnDragEnter(DragEventArgs e) { }
    protected virtual void OnDragOver(DragEventArgs e) { }
    protected virtual void OnDragDrop(DragEventArgs e) { }

    // Threads

    public bool InvokeRequired => !Dispatcher.UIThread.CheckAccess();
    public void BeginInvoke(Action action) => Dispatcher.UIThread.Post(action, DispatcherPriority.Normal);
    public void BeginInvoke(Delegate method, params object?[] arguments) => BeginInvoke(() => method.DynamicInvoke(arguments));
    public void Invoke(Action action) => Dispatcher.UIThread.Invoke(action);
    public T Invoke<T>(Func<T> function) => Dispatcher.UIThread.Invoke(function);

    // Accessibility

    protected virtual AccessibleObject CreateAccessibilityInstance() => new ControlAccessibleObject(this);

    public class ControlAccessibleObject(Control owner) : AccessibleObject
    {
        public Control Owner { get; } = owner;
        public override Rectangle Bounds => Owner.RectangleToScreen(Owner.ClientRectangle);
    }

    public void Dispose()
    {
        if (IsDisposed || Disposing)
            return;
        Disposing = true;
        Dispose(true);
        Disposing = false;
        IsDisposed = true;
        Disposed?.Invoke(this, EventArgs.Empty);
        GC.SuppressFinalize(this);
    }

    protected virtual void Dispose(bool disposing)
    {
        foreach (var control in Controls.ToArray())
            control.Dispose();
        Parent?.Controls.Remove(this);
    }

    public sealed class ControlCollection(Control owner) : IReadOnlyList<Control>, IEnumerable
    {
        private readonly List<Control> _all = [];

        public int Count => _all.Count;
        public Control this[int index] => _all[index];

        public void Add(Control control)
        {
            control.Parent?.Controls.Remove(control);
            control.Parent = owner;
            _all.Add(control);
            owner.PerformLayout();
            owner.Invalidate(control.Bounds);
        }

        public void AddRange(params Control[] controls)
        {
            foreach (var control in controls)
                Add(control);
        }

        public void Remove(Control control)
        {
            if (!_all.Remove(control))
                return;
            control.Parent = null;
            if (owner.FindForm() is { } form && form.ActiveControl == control)
                form.ActiveControl = null;
            owner.PerformLayout();
            owner.Invalidate(control.Bounds);
        }

        public bool Contains(Control control) => _all.Contains(control);
        public void Clear() { foreach (var control in _all.ToArray()) Remove(control); }

        internal void MoveTo(Control control, int index)
        {
            _all.Remove(control);
            _all.Insert(index, control);
            owner.Invalidate(control.Bounds);
        }

        public IEnumerator<Control> GetEnumerator() => _all.ToList().GetEnumerator();
        IEnumerator IEnumerable.GetEnumerator() => GetEnumerator();
    }
}

public class Panel : Control
{
    public BorderStyle BorderStyle { get; set; }
    public bool AutoScroll { get; set; }
}

public class Label : Control
{
    protected override void OnPaint(PaintEventArgs e)
    {
        TextRenderer.DrawText(e.Graphics, Text, Font, ClientRectangle, ForeColor, TextFormatFlags.VerticalCenter);
        base.OnPaint(e);
    }
}

public class FlatButtonAppearance
{
    public int BorderSize { get; set; }
    public Color BorderColor { get; set; }
    public Color MouseOverBackColor { get; set; }
    public Color MouseDownBackColor { get; set; }
}

public class Button : Control
{
    public FlatStyle FlatStyle { get; set; }
    public FlatButtonAppearance FlatAppearance { get; } = new();
    public bool UseVisualStyleBackColor { get; set; }
    public DialogResult DialogResult { get; set; }

    public void PerformClick() => OnClick(EventArgs.Empty);

    protected override void OnKeyDown(KeyEventArgs e)
    {
        base.OnKeyDown(e);
        if (e.Handled || e.KeyCode is not (Keys.Space or Keys.Enter))
            return;
        e.Handled = true;
        PerformClick();
    }
}

/// <summary>Text input. OddSnap paints the text itself and only needs what is typed, and where the caret is.</summary>
public class TextBox : Control
{
    private int _anchor, _caret;

    public BorderStyle BorderStyle { get; set; }
    public ScrollBars ScrollBars { get; set; }
    public bool Multiline { get; set; }
    public bool ReadOnly { get; set; }
    public int MaxLength { get; set; } = 32767;
    public int TextLength => Text.Length;

    public override string Text
    {
        get => base.Text;
        set
        {
            _anchor = _caret = Math.Min(_caret, (value ?? "").Length);
            base.Text = value!;
        }
    }

    public int SelectionStart
    {
        get => Math.Min(_anchor, _caret);
        set => _anchor = _caret = Math.Clamp(value, 0, Text.Length);
    }

    public int SelectionLength
    {
        get => Math.Abs(_caret - _anchor);
        set
        {
            _anchor = SelectionStart;
            _caret = Math.Clamp(_anchor + value, 0, Text.Length);
        }
    }

    public string SelectedText
    {
        get => Text.Substring(SelectionStart, SelectionLength);
        set => Replace(value);
    }

    public void Select(int start, int length)
    {
        SelectionStart = start;
        SelectionLength = length;
    }

    public void SelectAll() => Select(0, Text.Length);
    public void Clear() => Text = "";

    private void Replace(string with)
    {
        if (ReadOnly)
            return;
        int start = SelectionStart;
        with = Multiline ? with.ReplaceLineEndings("\r\n") : with.ReplaceLineEndings(" ");
        var text = Text.Remove(start, SelectionLength).Insert(start, with);
        if (text.Length > MaxLength)
            return;
        _anchor = _caret = 0;
        int end = start + with.Length;
        // The caret is right before anyone is told about the new text.
        base.Text = SetCaret(text, end);
        _anchor = _caret = Math.Min(end, Text.Length);
    }

    private string SetCaret(string text, int caret)
    {
        _anchor = _caret = caret;
        return text;
    }

    internal override void TextIsTyped(string text)
    {
        var typed = string.Concat(text.Where(character => !char.IsControl(character)));
        if (typed.Length == 0)
            return;
        var e = new KeyPressEventArgs(typed[0]);
        OnKeyPress(e);
        if (!e.Handled)
            Replace(typed);
    }

    protected override void OnKeyDown(KeyEventArgs e)
    {
        base.OnKeyDown(e);
        if (e.Handled)
            return;

        e.Handled = true;
        // Command is Control here: see Form.
        bool word = e.Control;
        switch (e.KeyCode)
        {
            case Keys.Left: Move(SelectionLength > 0 && !e.Shift ? SelectionStart : Step(-1, word), e.Shift); break;
            case Keys.Right: Move(SelectionLength > 0 && !e.Shift ? SelectionStart + SelectionLength : Step(1, word), e.Shift); break;
            case Keys.Home: Move(0, e.Shift); break;
            case Keys.End: Move(Text.Length, e.Shift); break;
            case Keys.Back: Remove(-1, word); break;
            case Keys.Delete: Remove(1, word); break;
            case Keys.A when e.Control: SelectAll(); break;
            case Keys.C when e.Control: Copy(); break;
            case Keys.X when e.Control: Copy(); Replace(""); break;
            case Keys.V when e.Control: _ = Paste(); break;
            case Keys.Enter when Multiline: Replace("\r\n"); break;
            default: e.Handled = false; break;
        }
    }

    private void Move(int to, bool select)
    {
        _caret = to;
        if (!select)
            _anchor = to;
    }

    private void Remove(int direction, bool word)
    {
        if (SelectionLength == 0)
            _caret = Step(direction, word);
        if (SelectionLength > 0)
            Replace("");
    }

    /// <summary>The next place for the caret: whole characters as people see them, never half an emoji.</summary>
    private int Step(int direction, bool word)
    {
        var stops = Globalization.StringInfo.ParseCombiningCharacters(Text).Append(Text.Length);
        if (word)
            stops = stops.Where(at => at == 0 || at == Text.Length || (char.IsWhiteSpace(Text[at - 1]) && !char.IsWhiteSpace(Text[at])));
        return direction < 0 ? stops.Where(at => at < _caret).DefaultIfEmpty(0).Max() : stops.Where(at => at > _caret).DefaultIfEmpty(Text.Length).Min();
    }

    private void Copy()
    {
        if (SelectionLength > 0)
            _ = Clipboards.SetText(SelectedText);
    }

    private async Task Paste()
    {
        if (await Clipboards.GetText() is { Length: > 0 } text && !IsDisposed)
            Replace(text);
    }
}

public sealed class Timer : IDisposable
{
    private readonly DispatcherTimer _timer = new(DispatcherPriority.Input);

    public Timer() => _timer.Tick += (_, e) => Tick?.Invoke(this, e);

    public event EventHandler? Tick;
    public object? Tag { get; set; }
    public int Interval { get => (int)_timer.Interval.TotalMilliseconds; set => _timer.Interval = TimeSpan.FromMilliseconds(Math.Max(1, value)); }
    public bool Enabled { get => _timer.IsEnabled; set => _timer.IsEnabled = value; }
    public void Start() => _timer.Start();
    public void Stop() => _timer.Stop();
    public void Dispose() => _timer.Stop();
}
