using System.Drawing;
using System.Drawing.Imaging;
using Avalonia.Input;
using Avalonia.Input.Platform;
using Avalonia.Media;
using Avalonia.Media.Imaging;
using Avalonia.Platform;
using Avalonia.Threading;
using OddSnap.Toolkit;
using AvaloniaWindow = Avalonia.Controls.Window;
using AvaloniaDrag = Avalonia.Input.DragDrop;
using Bitmap = System.Drawing.Bitmap;
using Brushes = Avalonia.Media.Brushes;
using Color = System.Drawing.Color;
using PixelFormat = System.Drawing.Imaging.PixelFormat;

namespace System.Windows.Forms;

using Point = System.Drawing.Point;
using Size = System.Drawing.Size;

/// <summary>A window. It paints into a picture of its own on the UI thread, and Avalonia only shows that picture.</summary>
public class Form : Control
{
    private static readonly List<Form> Open = [];

    private Host? _host;
    private Rectangle _dirty;
    private bool _paintIsPosted, _loaded, _closing, _positioned;
    private Control? _active, _over, _pressed;
    private FormWindowState _state;
    private bool _topMost, _showInTaskbar = true;
    private double _opacity = 1;
    private Cursor? _shownCursor;

    public Form()
    {
        Bounds = new Rectangle(0, 0, 300, 300);
        base.Visible = false;
    }

    internal Control? Captured { get; set; }
    internal AvaloniaWindow? Window => _host;

    /// <summary>What it shows, for tests.</summary>
    internal void SavePixels(Stream to) => _host?.SavePixels(to);

    public FormBorderStyle FormBorderStyle { get; set; } = FormBorderStyle.Sizable;
    public FormStartPosition StartPosition { get; set; } = FormStartPosition.WindowsDefaultLocation;
    public AutoScaleMode AutoScaleMode { get; set; }
    public bool KeyPreview { get; set; }
    public bool ControlBox { get; set; } = true;
    public bool MaximizeBox { get; set; } = true;
    public bool MinimizeBox { get; set; } = true;
    public Color TransparencyKey { get; set; } = Color.Empty;
    public DialogResult DialogResult { get; set; }
    public Form? Owner { get; set; }
    public Icon? Icon { get; set; }
    public Rectangle RestoreBounds { get; private set; }
    protected virtual bool ShowWithoutActivation => false;

    public static Form? ActiveForm => Open.Find(form => form._host is { IsActive: true });
    public static Form? FromHandle(IntPtr handle) => Open.Find(form => form._host is not null && form.Handle == handle);
    public static IReadOnlyList<Form> OpenForms => Open.ToArray();

    public bool TopMost
    {
        get => _topMost;
        set
        {
            _topMost = value;
            if (_host is null)
                return;
            _host.Topmost = value;
            if (value)
                Desktop.Current.SetAboveEverything(Handle, Bounds);
        }
    }

    public bool ShowInTaskbar
    {
        get => _showInTaskbar;
        set
        {
            _showInTaskbar = value;
            if (_host is not null)
                _host.ShowInTaskbar = value;
        }
    }

    public double Opacity
    {
        get => _opacity;
        set
        {
            bool wasThere = _opacity >= 0.5;
            _opacity = Math.Clamp(value, 0, 1);
            if (_host is null)
                return;
            _host.Opacity = _opacity;
            if (wasThere != _opacity >= 0.5 && !Desktop.Current.BlendsWindows)
                Invalidate(); // its shape goes with it
        }
    }

    public FormWindowState WindowState
    {
        get => _state;
        set
        {
            _state = value;
            if (_host is not null)
                _host.WindowState = (Avalonia.Controls.WindowState)value;
        }
    }

    public Control? ActiveControl
    {
        get => _active;
        set
        {
            if (value == this)
                value = null;
            if (value == _active)
                return;
            var before = _active;
            _active = value;
            before?.SendFocus(false);
            value?.SendFocus(true);
        }
    }

    public override string Text
    {
        get => base.Text;
        set
        {
            base.Text = value;
            if (_host is not null)
                _host.Title = value;
        }
    }

    /// <summary>For the title bar where we draw it.</summary>
    public void ColorTitleBar(Color color) => _host?.ColorFrame(color);

    // The real window

    public override bool IsHandleCreated => _host is not null;

    public override IntPtr Handle
    {
        get
        {
            Create();
            // Windows that are only in memory have none, but still have to be told apart.
            return _host!.TryGetPlatformHandle() is { Handle: not 0 } handle ? handle.Handle : _number;
        }
    }

    private static int _lastNumber;
    private readonly IntPtr _number = -Interlocked.Increment(ref _lastNumber);

    protected void CreateHandle() => Create();

    private void Create()
    {
        if (_host is not null)
            return;
        ObjectDisposedException.ThrowIf(IsDisposed, this);
        const int ToolWindow = 0x80, TopMostStyle = 8;
        int style = CreateParams.ExStyle;
        _topMost |= (style & TopMostStyle) != 0;
        _host = new Host(this)
        {
            Title = Text,
            WindowDecorations = FormBorderStyle == FormBorderStyle.None ? Avalonia.Controls.WindowDecorations.None : Avalonia.Controls.WindowDecorations.Full,
            // Only such a window can cover the whole screen on GNOME. Without a border there is nothing to drag anyway.
            CanResize = FormBorderStyle is FormBorderStyle.Sizable or FormBorderStyle.SizableToolWindow || (OperatingSystem.IsLinux() && FormBorderStyle == FormBorderStyle.None),
            Topmost = _topMost,
            ShowInTaskbar = _showInTaskbar && (style & ToolWindow) == 0,
            Opacity = _opacity
        };
        _host.DrawFrame();
        if (Icon is not null)
        {
            _host.Icon = Icon.ToAvalonia();
        }

        Open.Add(this);
        ShowCursor();
        OnHandleCreated(EventArgs.Empty);
    }

    private void ApplyStyles()
    {
        const int Transparent = 0x20;
        if ((CreateParams.ExStyle & Transparent) != 0)
            Desktop.Current.SetClickThrough(Handle, true);
        if (_topMost)
            Desktop.Current.SetAboveEverything(Handle, Bounds);
    }

    private protected override void MoveTo(Rectangle bounds)
    {
        if (_host is null || _state != FormWindowState.Normal)
            return;
        _host.Place(bounds);
        _positioned = true;
    }

    // Showing and closing

    public override bool Visible
    {
        get => _host is { IsVisible: true } && !_isLeaving;
        set
        {
            if (value)
                Show();
            else
                Hide();
        }
    }

    public new void Show() => Show(null);

    public void Show(IWin32Window? owner)
    {
        if (Visible)
            return;
        _isLeaving = false;
        PrepareToShow(owner);
        _host!.Show();
        AfterShow();
    }

    /// <summary>Out of sight, and hidden as soon as the mouse button is up.</summary>
    private bool _isLeaving;

    private void PrepareToShow(IWin32Window? owner)
    {
        if (owner is not null)
            Owner = owner as Form ?? (owner as Control)?.FindForm();
        Create();
        if (!_loaded)
        {
            _loaded = true;
            if (StartPosition is FormStartPosition.CenterScreen or FormStartPosition.CenterParent)
            {
                var area = StartPosition == FormStartPosition.CenterParent && Owner is not null ? Owner.Bounds : Screen.FromPoint(Forms.Cursor.Position).WorkingArea;
                Location = new Point(area.X + (area.Width - Width) / 2, area.Y + (area.Height - Height) / 2);
            }

            OnLoad(EventArgs.Empty);
        }

        _host!.ShowActivated = !ShowWithoutActivation && (CreateParams.ExStyle & 0x08000000) == 0;
        if (StartPosition != FormStartPosition.WindowsDefaultLocation || _positioned)
            _host.Place(Bounds);
        // Linux wants to know before it is there, or it goes below the panels.
        const int NoActivate = 0x08000000;
        if (_topMost && (CreateParams.ExStyle & NoActivate) != 0)
            Desktop.Current.SetFree(Handle);
        if (_topMost)
            Desktop.Current.SetAboveEverything(Handle, Bounds);
        StayWithOwner();
        // Painted before it is on the screen, so that it never shows up empty.
        _dirty = ClientRectangle;
        PaintNow();
    }

    /// <summary>In front of its owner, also when that one is clicked.</summary>
    private void StayWithOwner()
    {
        if (Owner is { IsHandleCreated: true } owner && owner._topMost == _topMost)
            Desktop.Current.SetOwner(Handle, owner.Handle);
    }

    private void AfterShow()
    {
        ApplyStyles();
        StayWithOwner();
        if (_state != FormWindowState.Normal)
            _host!.WindowState = (Avalonia.Controls.WindowState)_state;
        else if (StartPosition != FormStartPosition.WindowsDefaultLocation)
            _host!.Place(Bounds); // some window managers choose their own place first
        OnVisibleChanged(EventArgs.Empty);
        if (!_shown)
        {
            _shown = true;
            OnShown(EventArgs.Empty);
        }
    }

    private bool _shown;

    public new void Hide()
    {
        if (!Visible)
            return;
        if (Desktop.Current.KeepsWindowsForMouse)
        {
            _isLeaving = true;
            const int far = 30000;
            _host!.Position = new Avalonia.PixelPoint(far, far);
            DispatcherTimer.Run(() =>
            {
                if (!_isLeaving || Desktop.Current.KeepsWindowsForMouse)
                    return _isLeaving;
                _isLeaving = false;
                _host?.Hide();
                return false;
            }, TimeSpan.FromSeconds(0.05));
        }
        else
        {
            _host!.Hide();
        }

        OnVisibleChanged(EventArgs.Empty);
    }

    public DialogResult ShowDialog() => ShowDialog(null);

    public DialogResult ShowDialog(IWin32Window? owner)
    {
        DialogResult = DialogResult.None;
        var frame = new DispatcherFrame();
        FormClosed += (_, _) => frame.Continue = false;
        Show(owner);
        Activate();
        Dispatcher.UIThread.PushFrame(frame);
        return DialogResult;
    }

    public void Close() => Close(CloseReason.UserClosing);

    private bool Close(CloseReason reason)
    {
        if (_closing || IsDisposed)
            return true;
        _closing = true;
        var e = new FormClosingEventArgs(reason, false);
        OnFormClosing(e);
        if (e.Cancel)
        {
            _closing = false;
            return false;
        }

        // What belongs to it hears of it now, but goes away after it: the owner still uses it while it cleans up.
        var owned = Open.Where(form => form.Owner == this && !form._closing).ToArray();
        foreach (var form in owned)
        {
            form._closing = true;
            form.OnFormClosing(new FormClosingEventArgs(CloseReason.FormOwnerClosing, false));
            form.OnFormClosed(new FormClosedEventArgs(CloseReason.FormOwnerClosing));
        }

        OnFormClosed(new FormClosedEventArgs(reason));
        Dispose();
        foreach (var form in owned)
            form.Dispose();
        return true;
    }

    public void Activate()
    {
        if (_host is null)
            return;
        _host.Activate();
        if (_topMost)
            Desktop.Current.Activate(Handle);
    }

    public override bool Focus()
    {
        ActiveControl = null;
        Activate();
        return true;
    }

    public new void BringToFront() => Activate();

    protected virtual void OnLoad(EventArgs e) => Load?.Invoke(this, e);
    protected virtual void OnShown(EventArgs e) => Shown?.Invoke(this, e);
    protected virtual void OnActivated(EventArgs e) => Activated?.Invoke(this, e);
    protected virtual void OnDeactivate(EventArgs e) => Deactivate?.Invoke(this, e);
    protected virtual void OnFormClosing(FormClosingEventArgs e) => FormClosing?.Invoke(this, e);
    protected virtual void OnFormClosed(FormClosedEventArgs e) => FormClosed?.Invoke(this, e);

    public event EventHandler? Load, Shown, Activated, Deactivate;
    public event FormClosingEventHandler? FormClosing;
    public event FormClosedEventHandler? FormClosed;

    // Painting

    public override void Invalidate(Rectangle area)
    {
        area.Intersect(ClientRectangle);
        if (area.IsEmpty)
            return;
        if (InvokeRequired)
        {
            BeginInvoke(() => Invalidate(area));
            return;
        }

        _dirty = _dirty.IsEmpty ? area : Rectangle.Union(_dirty, area);
        if (_paintIsPosted || _host is null)
            return;
        _paintIsPosted = true;
        Dispatcher.UIThread.Post(() =>
        {
            _paintIsPosted = false;
            if (Visible)
                PaintNow();
        }, DispatcherPriority.Render);
    }

    public override void Update()
    {
        if (Visible)
            PaintNow();
    }

    private bool _painting;

    private void PaintNow()
    {
        if (_host is null || _painting || _dirty.IsEmpty || Width <= 0 || Height <= 0)
            return;
        _painting = true;
        var area = Rectangle.Intersect(_dirty, ClientRectangle);
        _dirty = Rectangle.Empty;
        try
        {
            _host.Paint(Size, bitmap =>
            {
                using var graphics = Graphics.FromImage(bitmap);
                graphics.SetClip(area);
                PaintTo(graphics, area);
                if (!TransparencyKey.IsEmpty)
                    MakeTransparent(bitmap, area, TransparencyKey);
            });
        }
        finally
        {
            _painting = false;
        }
    }

    private static unsafe void MakeTransparent(Bitmap bitmap, Rectangle area, Color key)
    {
        uint wanted = (uint)Color.FromArgb(255, key).ToArgb();
        var data = bitmap.LockBits(area, ImageLockMode.ReadWrite, bitmap.PixelFormat);
        for (int y = 0; y < area.Height; y++)
            new Span<uint>((byte*)data.Scan0 + (long)y * data.Stride, area.Width).Replace(wanted, 0u);
        bitmap.UnlockBits(data);
    }

    /// <summary>Shows this picture instead of what the window paints, with its transparency.</summary>
    public void ShowPicture(Bitmap picture, Rectangle bounds)
    {
        Create();
        Bounds = bounds;
        _dirty = Rectangle.Empty;
        _painting = true; // it doesn't paint itself any more
        _host!.Paint(bounds.Size, bitmap =>
        {
            using var graphics = Graphics.FromImage(bitmap);
            graphics.CompositingMode = Drawing.Drawing2D.CompositingMode.SourceCopy;
            graphics.DrawImageUnscaled(picture, 0, 0);
        });
    }

    internal void ShowCursor()
    {
        if (_host is null)
            return;
        var cursor = (Captured ?? _over ?? this).Cursor;
        if (ReferenceEquals(cursor, _shownCursor))
            return;
        _shownCursor = cursor;
        _host.Cursor = cursor.Avalonia;
    }

    /// <summary>Show the cursor the control under the pointer wants again, with a freshly loaded picture.</summary>
    internal void RefreshCursor()
    {
        _shownCursor = null;
        ShowCursor();
    }

    protected override void Dispose(bool disposing)
    {
        base.Dispose(disposing);
        if (_host is null)
            return;
        Open.Remove(this);
        OnHandleDestroyed(EventArgs.Empty);
        var host = _host;
        _host = null;
        host.CloseForGood();
    }

    // Input

    private (Control Control, Point Point) Target(Point point)
    {
        if (Captured is { IsDisposed: false } captured)
            return (captured, captured.PointToClient(PointToScreen(point)));
        var at = point;
        var control = ControlAt(ref at);
        return (control, at);
    }

    private void MouseMoved(Point point)
    {
        var (control, at) = Target(point);
        if (control != _over)
        {
            _over?.MouseIsOver(false);
            _over = control;
            control.MouseIsOver(true);
        }

        control.MouseHasMoved(new MouseEventArgs(MouseButtons, 0, at.X, at.Y, 0));
        ShowCursor();
    }

    private void MousePressed(Point point, MouseButtons button, int clicks)
    {
        var (control, at) = Target(point);
        _pressed = control;
        Captured ??= control;
        if (control.CanFocus && control is not Form && control.TabStop)
            ActiveControl = control;
        control.MouseIsDown(new MouseEventArgs(button, clicks, at.X, at.Y, 0));
    }

    private void MouseReleased(Point point, MouseButtons button, int clicks)
    {
        var (control, at) = Target(point);
        if (MouseButtons == MouseButtons.None)
            Captured = null;
        control.MouseIsUp(new MouseEventArgs(button, clicks, at.X, at.Y, 0), control == _pressed && control.ClientRectangle.Contains(at));
        if (_host is not null)
            MouseMoved(point);
    }

    private sealed class Host : AvaloniaWindow
    {
        private readonly Form _form;
        private readonly Picture _picture;
        private WriteableBitmap? _pixels;
        private bool _closeForGood;
        private double _wheel;

        public Host(Form form)
        {
            _form = form;
            WindowStartupLocation = Avalonia.Controls.WindowStartupLocation.Manual;
            TransparencyLevelHint = [Avalonia.Controls.WindowTransparencyLevel.Transparent];
            Background = Brushes.Transparent;
            Content = _picture = new Picture(this);
            Activated += (_, _) => _form.OnActivated(EventArgs.Empty);
            Deactivated += (_, _) => _form.OnDeactivate(EventArgs.Empty);
            PositionChanged += (_, e) => Follow(e.Point);
            Resized += (_, _) => Follow(Position);
            Closing += (_, e) =>
            {
                if (_closeForGood)
                    return;
                e.Cancel = true;
                _form.Close(CloseReason.UserClosing);
            };
            AvaloniaDrag.SetAllowDrop(this, true);
            AvaloniaDrag.AddDragEnterHandler(this, (_, e) => Drag(e, first: true));
            AvaloniaDrag.AddDragOverHandler(this, (_, e) => Drag(e, first: false));
            AvaloniaDrag.AddDropHandler(this, (_, e) =>
            {
                if (_form.AllowDrop)
                    _form.Dropped(ToArgs(e));
            });
        }

        protected override Type StyleKeyOverride => typeof(AvaloniaWindow);

        public void CloseForGood()
        {
            _closeForGood = true;
            Close();
            _pixels?.Dispose();
        }

        /// <summary>Pixels of ours per unit of Avalonia's.</summary>
        private double Scale => ScreenSpace.PerUnit(RenderScaling);

        private WindowFrame? _frame;

        /// <summary>On Linux a window with a title bar draws that by itself.</summary>
        public void DrawFrame()
        {
            if (HostApp.PopupsStayInside || WindowDecorations == Avalonia.Controls.WindowDecorations.None)
                return;
            if (!OperatingSystem.IsLinux())
            {
                // Otherwise the title bar of a Mac shows what is behind the window.
                TransparencyLevelHint = [Avalonia.Controls.WindowTransparencyLevel.None];
                Opened += (_, _) => Follow(Position);
                return;
            }

            _frame = new WindowFrame(this, hasBar: true);
            Activated += (_, _) => _frame.Update();
            Deactivated += (_, _) => _frame.Update();
            Resized += (_, _) => _frame.Update();
            Opened += (_, _) => FrameChanged();
        }

        private void FrameChanged()
        {
            _frame?.Update();
            if (_frame is not null && TryGetPlatformHandle()?.Handle is { } handle)
                Desktop.Current.SetShadow(handle, Around);
        }

        public void ColorFrame(Color color)
        {
            if (WindowDecorations == Avalonia.Controls.WindowDecorations.None)
                return;
            Background = new SolidColorBrush(Avalonia.Media.Color.FromRgb(color.R, color.G, color.B));
            _frame?.Update();
        }

        private int Around => (int)Math.Round((_frame?.Around ?? 0) * Scale);

        /// <summary>From the corner of the window to what is in it: the shadow and the title bar.</summary>
        private Size Inset
        {
            get
            {
                if (_frame is not null)
                    return new Size(Around, Around + (int)Math.Round(WindowFrame.BarHeight * Scale));
                if (WindowDecorations == Avalonia.Controls.WindowDecorations.None || !IsVisible || !Avalonia.VisualTree.VisualExtensions.IsAttachedToVisualTree(_picture))
                    return Size.Empty;
                var (corner, inside) = (ScreenSpace.FromSystem(Position), ScreenSpace.FromSystem(Avalonia.VisualExtensions.PointToScreen(_picture, default)));
                return new Size(inside.X - corner.X, inside.Y - corner.Y);
            }
        }

        protected override void OnPropertyChanged(Avalonia.AvaloniaPropertyChangedEventArgs change)
        {
            base.OnPropertyChanged(change);
            if (change.Property == WindowStateProperty)
                FrameChanged();
        }

        public void Place(Rectangle bounds)
        {
            Position = ScreenSpace.ToSystem(bounds.Location - Inset);
            double scale = Screen.FromRectangle(bounds).Monitor.Scale;
            (Width, Height) = (bounds.Width / scale, bounds.Height / scale);
        }

        private void Follow(Avalonia.PixelPoint position)
        {
            if (!IsVisible || _form.IsDisposed)
                return;
            _form._state = (FormWindowState)Math.Min((int)WindowState, 2);
            // A window without a frame is exactly where it was put. The system may still be on its way there.
            if (_form.FormBorderStyle == FormBorderStyle.None)
                return;
            var size = new Size((int)Math.Round(ClientSize.Width * Scale), (int)Math.Round(ClientSize.Height * Scale));
            _form.WasMoved(new Rectangle(ScreenSpace.FromSystem(position) + Inset, size));
            if (_form._state == FormWindowState.Normal)
                _form.RestoreBounds = _form.Bounds;
        }

        public void Paint(Size size, Action<Bitmap> paint)
        {
            if (_pixels is null || _pixels.PixelSize.Width != size.Width || _pixels.PixelSize.Height != size.Height)
            {
                _pixels?.Dispose();
                _pixels = new WriteableBitmap(new Avalonia.PixelSize(size.Width, size.Height), new Avalonia.Vector(96, 96), PixelFormats.Bgra8888, AlphaFormat.Premul);
            }

            using (var locked = _pixels.Lock())
            using (var bitmap = new Bitmap(size.Width, size.Height, locked.RowBytes, PixelFormat.Format32bppPArgb, locked.Address))
            {
                paint(bitmap);
                if (_form.FormBorderStyle == FormBorderStyle.None && !Desktop.Current.BlendsWindows)
                    ShowOnlyPainted(locked.Address, locked.RowBytes, size);
            }

            _picture.InvalidateVisual();
        }

        private List<Rectangle>? _painted;

        /// <summary>Without a desktop that blends windows, what is see-through would be black. There the window gets the shape of its picture.</summary>
        private unsafe void ShowOnlyPainted(nint pixels, int stride, Size size)
        {
            const uint halfThere = 0x80000000;
            var parts = new List<Rectangle>();
            int above = 0; // where the parts of the row above begin
            for (int y = 0; y < size.Height && _form.Opacity >= 0.5; y++)
            {
                var row = new ReadOnlySpan<uint>((byte*)pixels + (long)y * stride, size.Width);
                int begin = parts.Count;
                for (int x = 0; x < row.Length;)
                {
                    int start = row[x..].IndexOfAnyInRange(halfThere, uint.MaxValue);
                    if (start < 0)
                        break;
                    x += start;
                    int length = row[x..].IndexOfAnyInRange(0u, halfThere - 1);
                    if (length < 0)
                        length = row.Length - x;
                    parts.Add(new Rectangle(x, y, length, 1));
                    x += length;
                }

                // Rows that are the same become one part.
                int count = parts.Count - begin;
                bool same = count == begin - above;
                for (int i = 0; same && i < count; i++)
                    same = parts[above + i].Bottom == y && parts[above + i].X == parts[begin + i].X && parts[above + i].Width == parts[begin + i].Width;
                if (same && count > 0)
                {
                    for (int i = above; i < begin; i++)
                        parts[i] = parts[i] with { Height = parts[i].Height + 1 };
                    parts.RemoveRange(begin, count);
                }
                else
                {
                    above = begin;
                }
            }

            bool isWhole = parts is [{ X: 0, Y: 0 } all] && all.Size == size;
            if (_painted is null ? isWhole : parts.SequenceEqual(_painted))
                return;
            _painted = parts;
            Desktop.Current.SetShape(_form.Handle, parts);
        }

        public void SavePixels(Stream to) => _pixels?.Save(to, new PngBitmapEncoderOptions());

        private sealed class Picture : Avalonia.Controls.Control
        {
            private readonly Host _host;

            public Picture(Host host)
            {
                _host = host;
                RenderOptions.SetBitmapInterpolationMode(this, BitmapInterpolationMode.None);
            }

            public override void Render(DrawingContext context)
            {
                if (_host._pixels is not { } pixels)
                    return;
                double scale = _host.Scale;
                context.DrawImage(pixels, new Avalonia.Rect(0, 0, pixels.PixelSize.Width / scale, pixels.PixelSize.Height / scale));
            }
        }

        // Input. Everything is in our pixels from here on.

        private Point At(PointerEventArgs e)
        {
            var at = e.GetPosition(this);
            Control.ModifierKeys = KeyNames.Modifiers(e.KeyModifiers);
            return new Point((int)Math.Floor(at.X * Scale), (int)Math.Floor(at.Y * Scale));
        }

        private static MouseButtons ToButtons(PointerPointProperties held) =>
            (held.IsLeftButtonPressed ? MouseButtons.Left : 0) | (held.IsRightButtonPressed ? MouseButtons.Right : 0) |
            (held.IsMiddleButtonPressed ? MouseButtons.Middle : 0) | (held.IsXButton1Pressed ? MouseButtons.XButton1 : 0) | (held.IsXButton2Pressed ? MouseButtons.XButton2 : 0);

        private static MouseButtons ToButton(PointerUpdateKind kind) => kind switch
        {
            PointerUpdateKind.LeftButtonPressed or PointerUpdateKind.LeftButtonReleased => MouseButtons.Left,
            PointerUpdateKind.RightButtonPressed or PointerUpdateKind.RightButtonReleased => MouseButtons.Right,
            PointerUpdateKind.MiddleButtonPressed or PointerUpdateKind.MiddleButtonReleased => MouseButtons.Middle,
            PointerUpdateKind.XButton1Pressed or PointerUpdateKind.XButton1Released => MouseButtons.XButton1,
            PointerUpdateKind.XButton2Pressed or PointerUpdateKind.XButton2Released => MouseButtons.XButton2,
            _ => MouseButtons.None
        };

        private int _clicks = 1;

        protected override void OnPointerMoved(PointerEventArgs e)
        {
            Control.MouseButtons = ToButtons(e.GetCurrentPoint(this).Properties);
            _form.MouseMoved(At(e));
        }

        protected override void OnPointerPressed(PointerPressedEventArgs e)
        {
            var properties = e.GetCurrentPoint(this).Properties;
            Control.MouseButtons = ToButtons(properties);
            _clicks = e.ClickCount == 2 ? 2 : 1;
            _form.MousePressed(At(e), ToButton(properties.PointerUpdateKind), _clicks);
            e.Handled = true;
        }

        protected override void OnPointerReleased(PointerReleasedEventArgs e)
        {
            var properties = e.GetCurrentPoint(this).Properties;
            Control.MouseButtons = ToButtons(properties);
            _form.MouseReleased(At(e), ToButton(properties.PointerUpdateKind), _clicks);
            e.Handled = true;
        }

        protected override void OnPointerExited(PointerEventArgs e)
        {
            if (_form.Captured is not null)
                return;
            _form._over?.MouseIsOver(false);
            _form._over = null;
        }

        protected override void OnPointerWheelChanged(PointerWheelEventArgs e)
        {
            // A touchpad sends small parts of a step.
            _wheel += (e.Delta.Y != 0 ? e.Delta.Y : e.Delta.X) * 120;
            int delta = (int)_wheel;
            if (delta == 0)
                return;
            _wheel -= delta;
            var (control, at) = _form.Target(At(e));
            control.MouseWheelTurns(new HandledMouseEventArgs(MouseButtons.None, 0, at.X, at.Y, delta));
            e.Handled = true;
        }

        protected override void OnKeyDown(Avalonia.Input.KeyEventArgs e)
        {
            var modifiers = KeyNames.Modifiers(e.KeyModifiers);
            Control.ModifierKeys = modifiers;
            var key = KeyNames.ToKeys(e.Key);
            if (key == Keys.None || _form.IsDisposed)
                return;
            e.Handled = (_form.ActiveControl ?? _form).KeyIsDown(key | modifiers);
        }

        protected override void OnKeyUp(Avalonia.Input.KeyEventArgs e)
        {
            var modifiers = KeyNames.Modifiers(e.KeyModifiers);
            Control.ModifierKeys = modifiers;
            var key = KeyNames.ToKeys(e.Key);
            if (key != Keys.None && !_form.IsDisposed)
                (_form.ActiveControl ?? _form).KeyIsUp(key | modifiers);
        }

        protected override void OnTextInput(TextInputEventArgs e)
        {
            if (e.Text is { Length: > 0 } text && !_form.IsDisposed)
                (_form.ActiveControl ?? _form).TextIsTyped(text);
            e.Handled = true;
        }

        private DragEventArgs ToArgs(Avalonia.Input.DragEventArgs e)
        {
            var at = e.GetPosition(this);
            var screen = _form.PointToScreen(new Point((int)(at.X * Scale), (int)(at.Y * Scale)));
            return new DragEventArgs(new DroppedData(e.DataTransfer), screen.X, screen.Y);
        }

        private void Drag(Avalonia.Input.DragEventArgs e, bool first)
        {
            var args = ToArgs(e);
            if (_form.AllowDrop)
                _form.DraggedOver(args, first: true);
            e.DragEffects = (Avalonia.Input.DragDropEffects)args.Effect;
        }
    }

    private sealed class DroppedData(IDataTransfer data) : IDataObject
    {
        public bool GetDataPresent(string format) => GetData(format) is not null;

        public object? GetData(string format) => format switch
        {
            DataFormats.FileDrop => data.TryGetFiles()?.Select(file => file.Path.LocalPath).ToArray() is { Length: > 0 } files ? files : null,
            DataFormats.Text or DataFormats.UnicodeText => data.TryGetText(),
            DataFormats.Bitmap => data.TryGetBitmap() is { } picture ? Clipboards.FromAvalonia(picture) : null,
            _ => null
        };
    }
}
