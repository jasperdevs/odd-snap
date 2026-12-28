using System.Collections;
using System.Drawing;

namespace System.Windows.Forms;

using Point = System.Drawing.Point;
using Size = System.Drawing.Size;

public enum ToolStripDropDownDirection { AboveLeft, AboveRight, BelowLeft, BelowRight }

public abstract class ToolStripItem : IDisposable
{
    private int _width, _height;

    public ToolStrip? Owner { get; internal set; }
    public virtual string Text { get; set; } = "";
    public string Name { get; set; } = "";
    public object? Tag { get; set; }
    public Image? Image { get; set; }
    public ToolStripItemImageScaling ImageScaling { get; set; }
    public bool AutoSize { get; set; } = true;
    public bool Enabled { get; set; } = true;
    public bool Visible { get; set; } = true;
    public bool Selected { get; internal set; }
    public Font Font { get; set; } = SystemFonts.MenuFont;
    public Color ForeColor { get; set; }
    public Padding Padding { get; set; }
    public Padding Margin { get; set; }
    public int Width { get => _width; set => _width = value; }
    public virtual int Height { get => _height; set => _height = value; }
    public Size Size { get => new(Width, Height); set => (Width, Height) = (value.Width, value.Height); }
    public Rectangle Bounds { get; internal set; }
    public event EventHandler? Click;
    public void PerformClick() => Click?.Invoke(this, EventArgs.Empty);
    public virtual void Dispose() => Image?.Dispose();
}

public class ToolStripMenuItem : ToolStripItem
{
    public ToolStripMenuItem() { }
    public ToolStripMenuItem(string text) => Text = text;
    public ToolStripMenuItem(string text, Image? image, EventHandler? click)
    {
        (Text, Image) = (text, image);
        Click += click;
    }

    public string? ShortcutKeyDisplayString { get; set; }
    public bool Checked { get; set; }
}

public class ToolStripSeparator : ToolStripItem
{
    public ToolStripSeparator() => Height = 6;
}

public class ProfessionalColorTable
{
    public virtual Color MenuBorder => SystemColors.ControlDark;
    public virtual Color MenuItemBorder => SystemColors.Highlight;
    public virtual Color ToolStripDropDownBackground => SystemColors.Menu;
    public virtual Color ImageMarginGradientBegin => SystemColors.Menu;
    public virtual Color ImageMarginGradientMiddle => SystemColors.Menu;
    public virtual Color ImageMarginGradientEnd => SystemColors.Menu;
}

public class ToolStripRenderEventArgs(Graphics graphics, ToolStrip strip, Rectangle area) : EventArgs
{
    public Graphics Graphics { get; } = graphics;
    public ToolStrip ToolStrip { get; } = strip;
    public Rectangle AffectedBounds { get; } = area;
}

public class ToolStripItemRenderEventArgs(Graphics graphics, ToolStripItem item) : EventArgs
{
    public Graphics Graphics { get; } = graphics;
    public ToolStripItem Item { get; } = item;
    public ToolStrip? ToolStrip => Item.Owner;
}

public class ToolStripItemImageRenderEventArgs(Graphics graphics, ToolStripItem item, Rectangle area) : ToolStripItemRenderEventArgs(graphics, item)
{
    public Image? Image => Item.Image;
    public Rectangle ImageRectangle { get; } = area;
}

public class ToolStripItemTextRenderEventArgs(Graphics graphics, ToolStripItem item) : ToolStripItemRenderEventArgs(graphics, item)
{
    public string Text => Item.Text;
}

public class ToolStripSeparatorRenderEventArgs(Graphics graphics, ToolStripSeparator item) : ToolStripItemRenderEventArgs(graphics, item);

/// <summary>OddSnap paints its menus itself, so there is no look of its own here.</summary>
public class ToolStripProfessionalRenderer
{
    public ToolStripProfessionalRenderer() : this(new ProfessionalColorTable()) { }
    public ToolStripProfessionalRenderer(ProfessionalColorTable colors) => ColorTable = colors;

    public ProfessionalColorTable ColorTable { get; }
    public bool RoundedEdges { get; set; }

    protected virtual void OnRenderToolStripBackground(ToolStripRenderEventArgs e) { }
    protected virtual void OnRenderToolStripBorder(ToolStripRenderEventArgs e) { }
    protected virtual void OnRenderImageMargin(ToolStripRenderEventArgs e) { }
    protected virtual void OnRenderMenuItemBackground(ToolStripItemRenderEventArgs e) { }
    protected virtual void OnRenderItemImage(ToolStripItemImageRenderEventArgs e) { }
    protected virtual void OnRenderItemText(ToolStripItemTextRenderEventArgs e) =>
        TextRenderer.DrawText(e.Graphics, e.Text, e.Item.Font, new Rectangle(8, 0, e.Item.Width - 16, e.Item.Height), e.Item.ForeColor, TextFormatFlags.VerticalCenter);
    protected virtual void OnRenderSeparator(ToolStripSeparatorRenderEventArgs e) { }

    internal void Draw(Graphics graphics, ToolStrip strip, Rectangle area)
    {
        var all = new ToolStripRenderEventArgs(graphics, strip, area);
        OnRenderToolStripBackground(all);
        OnRenderImageMargin(all);
        foreach (var item in strip.Items)
        {
            if (!item.Visible || !item.Bounds.IntersectsWith(area))
                continue;
            var before = graphics.Save();
            graphics.TranslateTransform(item.Bounds.X, item.Bounds.Y);
            if (item is ToolStripSeparator separator)
            {
                OnRenderSeparator(new ToolStripSeparatorRenderEventArgs(graphics, separator));
            }
            else
            {
                OnRenderMenuItemBackground(new ToolStripItemRenderEventArgs(graphics, item));
                if (item.Image is not null)
                    OnRenderItemImage(new ToolStripItemImageRenderEventArgs(graphics, item, new Rectangle(4, (item.Height - item.Image.Height) / 2, item.Image.Width, item.Image.Height)));
                OnRenderItemText(new ToolStripItemTextRenderEventArgs(graphics, item));
            }

            graphics.Restore(before);
        }

        OnRenderToolStripBorder(all);
    }
}

public abstract class ToolStrip : Form
{
    protected ToolStrip() => Items = new ItemCollection(this);

    public ItemCollection Items { get; }
    public ToolStripProfessionalRenderer Renderer { get; set; } = new();

    public sealed class ItemCollection(ToolStrip owner) : IEnumerable<ToolStripItem>
    {
        private readonly List<ToolStripItem> _all = [];

        public int Count => _all.Count;
        public ToolStripItem this[int index] => _all[index];

        public int Add(ToolStripItem item)
        {
            item.Owner = owner;
            _all.Add(item);
            return _all.Count - 1;
        }

        public ToolStripItem Add(string text)
        {
            var item = new ToolStripMenuItem(text);
            Add(item);
            return item;
        }

        public void AddRange(ToolStripItem[] items) => Array.ForEach(items, item => Add(item));
        public void Clear() => _all.Clear();
        public IEnumerator<ToolStripItem> GetEnumerator() => _all.GetEnumerator();
        IEnumerator IEnumerable.GetEnumerator() => GetEnumerator();
    }
}

public class ContextMenuStrip : ToolStrip
{
    private int _selected = -1;
    private bool _done;

    public ContextMenuStrip()
    {
        FormBorderStyle = FormBorderStyle.None;
        StartPosition = FormStartPosition.Manual;
        ShowInTaskbar = false;
        TopMost = true;
        Size = new Size(160, 10);
    }

    public bool ShowImageMargin { get; set; } = true;
    public bool ShowCheckMargin { get; set; }
    public bool DropShadowEnabled { get; set; } = true;
    public bool AutoClose { get; set; } = true;
    public Control? SourceControl { get; private set; }

    public event ComponentModel.CancelEventHandler? Opening;
    public event EventHandler? Opened;
    public event ToolStripDropDownClosingEventHandler? Closing;
    public event ToolStripDropDownClosedEventHandler? Closed;

    public void Show(Control control, Point at)
    {
        SourceControl = control;
        Owner = control.FindForm();
        Show(control.PointToScreen(at));
    }

    public void Show(Control control, int x, int y) => Show(control, new Point(x, y));

    /// <summary>The corner of the menu that is at the point. Above it, or below it.</summary>
    public void Show(Control control, Point at, ToolStripDropDownDirection direction)
    {
        Arrange();
        if (direction == ToolStripDropDownDirection.AboveRight)
            at.Y -= Height;
        Show(control, at);
    }

    public void Show(int x, int y) => Show(new Point(x, y));

    public void Show(Point screen)
    {
        var e = new ComponentModel.CancelEventArgs();
        Opening?.Invoke(this, e);
        if (e.Cancel)
            return;

        Arrange();
        var area = Screen.FromPoint(screen).WorkingArea;
        Location = new Point(
            screen.X + Width > area.Right ? Math.Max(area.Left, screen.X - Width) : screen.X,
            screen.Y + Height > area.Bottom ? Math.Max(area.Top, screen.Y - Height) : screen.Y);
        _selected = -1;
        _done = false;
        // Some window managers put a window with an owner in the middle of it.
        if (Owner is not null)
            OddSnap.Toolkit.Desktop.Current.SetFree(Handle);
        base.Show(Owner);
        // Some window managers put a window with an owner elsewhere while showing it: put it where the caller said.
        var at = Location;
        Location = new Point(at.X + 1, at.Y); // a move to the place it has is none
        Location = at;
        Activate();
        Opened?.Invoke(this, EventArgs.Empty);
    }

    private void Arrange()
    {
        int width = Math.Max(MinimumSize.Width, Width), y = Padding.Top;
        foreach (var item in Items)
        {
            if (!item.Visible)
                continue;
            int height = Math.Max(1, item.Height);
            if (item is ToolStripSeparator)
                item.Width = width - Padding.Horizontal;
            item.Bounds = new Rectangle(Padding.Left, y, Math.Max(item.Width, width - Padding.Horizontal), height);
            y += height;
        }

        Size = new Size(width, y + Padding.Bottom);
    }

    public new void Close() => Finish(ToolStripDropDownCloseReason.CloseCalled);
    public void Close(ToolStripDropDownCloseReason reason) => Finish(reason);

    private void Finish(ToolStripDropDownCloseReason reason)
    {
        if (_done || !Visible)
            return;
        var e = new ToolStripDropDownClosingEventArgs(reason);
        Closing?.Invoke(this, e);
        if (e.Cancel)
            return;
        _done = true;
        Hide();
        // The window manager doesn't do this for a free window.
        if (reason != ToolStripDropDownCloseReason.AppFocusChange)
            Owner?.Activate();
        Closed?.Invoke(this, new ToolStripDropDownClosedEventArgs(reason));
    }

    protected override void OnPaintBackground(PaintEventArgs e) => e.Graphics.Clear(Color.Transparent);

    protected override void OnPaint(PaintEventArgs e)
    {
        // Windows rounds its menus itself. Here the corners are part of the picture.
        int radius = Math.Min(8, Math.Min(Width, Height) / 2);
        using var shape = new Drawing.Drawing2D.GraphicsPath();
        shape.AddArc(0, 0, radius * 2, radius * 2, 180, 90);
        shape.AddArc(Width - radius * 2, 0, radius * 2, radius * 2, 270, 90);
        shape.AddArc(Width - radius * 2, Height - radius * 2, radius * 2, radius * 2, 0, 90);
        shape.AddArc(0, Height - radius * 2, radius * 2, radius * 2, 90, 90);
        shape.CloseFigure();
        var before = e.Graphics.Save();
        e.Graphics.SetClip(shape, Drawing.Drawing2D.CombineMode.Intersect);
        Renderer.Draw(e.Graphics, this, e.ClipRectangle);
        e.Graphics.Restore(before);
        base.OnPaint(e);
    }

    private void Select(int index)
    {
        if (index == _selected)
            return;
        _selected = index;
        for (int i = 0; i < Items.Count; i++)
            Items[i].Selected = i == index;
        Invalidate();
    }

    private int ItemAt(Point point)
    {
        for (int i = 0; i < Items.Count; i++)
            if (Items[i] is { Visible: true, Enabled: true } and not ToolStripSeparator && Items[i].Bounds.Contains(point))
                return i;
        return -1;
    }

    private void Choose(int index, ToolStripDropDownCloseReason reason)
    {
        if (index < 0)
            return;
        var item = Items[index];
        Finish(reason);
        item.PerformClick();
    }

    protected override void OnMouseMove(MouseEventArgs e) => Select(ItemAt(e.Location));
    protected override void OnMouseLeave(EventArgs e) => Select(-1);
    protected override void OnMouseUp(MouseEventArgs e) => Choose(ItemAt(e.Location), ToolStripDropDownCloseReason.ItemClicked);

    protected override void OnDeactivate(EventArgs e)
    {
        base.OnDeactivate(e);
        if (AutoClose)
            Finish(ToolStripDropDownCloseReason.AppFocusChange);
    }

    protected override void OnKeyDown(KeyEventArgs e)
    {
        e.Handled = true;
        switch (e.KeyCode)
        {
            case Keys.Escape: Finish(ToolStripDropDownCloseReason.Keyboard); break;
            case Keys.Enter or Keys.Space: Choose(_selected, ToolStripDropDownCloseReason.ItemClicked); break;
            case Keys.Down or Keys.Up:
                for (int step = 1, direction = e.KeyCode == Keys.Down ? 1 : -1; step <= Items.Count; step++)
                {
                    int from = _selected < 0 && direction < 0 ? 0 : _selected;
                    int index = ((from + direction * step) % Items.Count + Items.Count) % Items.Count;
                    if (Items[index] is not { Visible: true, Enabled: true } or ToolStripSeparator)
                        continue;
                    Select(index);
                    break;
                }

                break;
            default: e.Handled = false; break;
        }
    }

    protected override void Dispose(bool disposing)
    {
        foreach (var item in Items)
            item.Dispose();
        base.Dispose(disposing);
    }
}
