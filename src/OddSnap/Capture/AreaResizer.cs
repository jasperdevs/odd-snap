using System.Drawing;
using System.Windows.Forms;
using OddSnap.Helpers;

namespace OddSnap.Capture;

/// <summary>An area that was already chosen and can still be moved, or resized by its edges and corners.</summary>
internal sealed class AreaResizer
{
    [Flags]
    internal enum Grip { None = 0, Left = 1, Top = 2, Right = 4, Bottom = 8, Inside = 16 }

    private const int SmallestSide = 16;

    /// <summary>How far beyond the area its handles are painted.</summary>
    public static int PaintReach => WindowsHandleRenderer.Size;

    private readonly Rectangle _limits;
    private readonly Size _smallest;
    private Grip _dragged;
    private Point _from;
    private Rectangle _before;

    /// <param name="limits">The area stays inside of this.</param>
    public AreaResizer(Rectangle area, Rectangle limits)
    {
        _limits = limits;
        Area = Rectangle.Intersect(area, limits);
        // Something smaller may have been chosen on purpose.
        _smallest = new Size(Math.Min(SmallestSide, Area.Width), Math.Min(SmallestSide, Area.Height));
    }

    public Rectangle Area { get; private set; }

    public bool IsDragging => _dragged != Grip.None;

    public Grip GripAt(Point point)
    {
        int reach = WindowsHandleRenderer.HitSize / 2;
        if (!Rectangle.Inflate(Area, reach, reach).Contains(point))
            return Grip.None;

        // Small areas keep some room in the middle to be moved by.
        int insideX = Math.Min(reach, Area.Width / 4), insideY = Math.Min(reach, Area.Height / 4);
        var grip = Grip.None;
        if (point.X < Area.Left + insideX)
            grip |= Grip.Left;
        else if (point.X >= Area.Right - insideX)
            grip |= Grip.Right;
        if (point.Y < Area.Top + insideY)
            grip |= Grip.Top;
        else if (point.Y >= Area.Bottom - insideY)
            grip |= Grip.Bottom;
        return grip == Grip.None ? Grip.Inside : grip;
    }

    /// <summary>Takes hold of what is under the mouse. False when that is nothing.</summary>
    public bool Begin(Point point)
    {
        _dragged = GripAt(point);
        _from = point;
        _before = Area;
        return IsDragging;
    }

    public void DragTo(Point point) => Change(_dragged, _before, point.X - _from.X, point.Y - _from.Y);

    public void End() => _dragged = Grip.None;

    /// <summary>With the arrow keys: moves the area, or only its bottom right corner.</summary>
    public void Nudge(int x, int y, bool resize) => Change(resize ? Grip.Right | Grip.Bottom : Grip.Inside, Area, x, y);

    private void Change(Grip grip, Rectangle start, int x, int y)
    {
        if (grip == Grip.None)
            return;

        if (grip == Grip.Inside)
        {
            Area = new Rectangle(
                Math.Clamp(start.X + x, _limits.Left, _limits.Right - start.Width),
                Math.Clamp(start.Y + y, _limits.Top, _limits.Bottom - start.Height),
                start.Width, start.Height);
            return;
        }

        int left = start.Left, top = start.Top, right = start.Right, bottom = start.Bottom;
        if (grip.HasFlag(Grip.Left))
            left = Math.Clamp(left + x, _limits.Left, right - _smallest.Width);
        else if (grip.HasFlag(Grip.Right))
            right = Math.Clamp(right + x, left + _smallest.Width, _limits.Right);
        if (grip.HasFlag(Grip.Top))
            top = Math.Clamp(top + y, _limits.Top, bottom - _smallest.Height);
        else if (grip.HasFlag(Grip.Bottom))
            bottom = Math.Clamp(bottom + y, top + _smallest.Height, _limits.Bottom);
        Area = Rectangle.FromLTRB(left, top, right, bottom);
    }

    /// <summary>The arrow key as a step, or null for any other key.</summary>
    public static Point? StepFor(Keys key) => key switch
    {
        Keys.Left => new(-1, 0),
        Keys.Right => new(1, 0),
        Keys.Up => new(0, -1),
        Keys.Down => new(0, 1),
        _ => null,
    };

    public Cursor CursorAt(Point point) => (IsDragging ? _dragged : GripAt(point)) switch
    {
        Grip.Inside => Cursors.SizeAll,
        Grip.Left or Grip.Right => Cursors.SizeWE,
        Grip.Top or Grip.Bottom => Cursors.SizeNS,
        Grip.Left | Grip.Top or Grip.Right | Grip.Bottom => Cursors.SizeNWSE,
        Grip.Right | Grip.Top or Grip.Left | Grip.Bottom => Cursors.SizeNESW,
        _ => Cursors.Cross, // drag out another one
    };

    public void PaintHandles(Graphics g)
    {
        int roomForMiddle = WindowsHandleRenderer.HitSize * 3;
        int right = Area.Right - 1, bottom = Area.Bottom - 1, middleX = Area.X + Area.Width / 2, middleY = Area.Y + Area.Height / 2;
        Point[] corners = [new(Area.X, Area.Y), new(right, Area.Y), new(Area.X, bottom), new(right, bottom)];
        Point[] sides = [.. Area.Width >= roomForMiddle ? new Point[] { new(middleX, Area.Y), new(middleX, bottom) } : [],
            .. Area.Height >= roomForMiddle ? new Point[] { new(Area.X, middleY), new(right, middleY) } : []];
        foreach (var handle in (Point[])[.. corners, .. sides])
            WindowsHandleRenderer.Paint(g, WindowsHandleRenderer.CenteredAt(handle));
    }
}
