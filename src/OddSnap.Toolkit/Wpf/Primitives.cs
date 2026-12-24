using System.Globalization;

namespace System.Windows;

public enum HorizontalAlignment { Left, Center, Right, Stretch }
public enum VerticalAlignment { Top, Center, Bottom, Stretch }
public enum Visibility : byte { Visible, Hidden, Collapsed }
public enum FlowDirection { LeftToRight, RightToLeft }
public enum TextAlignment { Left, Right, Center, Justify }
public enum TextTrimming { None, CharacterEllipsis, WordEllipsis }
public enum TextWrapping { WrapWithOverflow, NoWrap, Wrap }
public enum LineStackingStrategy { BlockLineHeight, MaxHeight }
public enum GridUnitType { Auto, Pixel, Star }
public enum ResizeMode { NoResize, CanMinimize, CanResize, CanResizeWithGrip }
public enum SizeToContent { Manual, Width, Height, WidthAndHeight }
public enum WindowStartupLocation { Manual, CenterScreen, CenterOwner }
public enum WindowState { Normal, Minimized, Maximized }
public enum WindowStyle { None, SingleBorderWindow, ThreeDBorderWindow, ToolWindow }

public struct Point(double x, double y) : IEquatable<Point>
{
    public double X { get; set; } = x;
    public double Y { get; set; } = y;
    public static Vector operator -(Point a, Point b) => new(a.X - b.X, a.Y - b.Y);
    public static Point operator +(Point a, Vector b) => new(a.X + b.X, a.Y + b.Y);
    public static Point operator -(Point a, Vector b) => new(a.X - b.X, a.Y - b.Y);
    public static bool operator ==(Point a, Point b) => a.Equals(b);
    public static bool operator !=(Point a, Point b) => !a.Equals(b);
    public readonly bool Equals(Point other) => X == other.X && Y == other.Y;
    public override readonly bool Equals(object? obj) => obj is Point other && Equals(other);
    public override readonly int GetHashCode() => HashCode.Combine(X, Y);
    public override readonly string ToString() => string.Create(CultureInfo.InvariantCulture, $"{X},{Y}");
}

public record struct Vector(double X, double Y)
{
    public readonly double Length => Math.Sqrt(X * X + Y * Y);
    public readonly double LengthSquared => X * X + Y * Y;
    public static Vector operator +(Vector a, Vector b) => new(a.X + b.X, a.Y + b.Y);
    public static Vector operator -(Vector a, Vector b) => new(a.X - b.X, a.Y - b.Y);
    public static Vector operator *(Vector a, double by) => new(a.X * by, a.Y * by);
    public static Vector operator /(Vector a, double by) => new(a.X / by, a.Y / by);
}

public struct Size : IEquatable<Size>
{
    public Size(double width, double height)
    {
        if (width < 0 || height < 0)
            throw new ArgumentException("A size can't be negative.");
        (Width, Height) = (width, height);
    }

    public double Width { get; set; }
    public double Height { get; set; }
    public readonly bool IsEmpty => Width < 0;
    public static bool operator ==(Size a, Size b) => a.Equals(b);
    public static bool operator !=(Size a, Size b) => !a.Equals(b);
    public readonly bool Equals(Size other) => Width == other.Width && Height == other.Height;
    public override readonly bool Equals(object? obj) => obj is Size other && Equals(other);
    public override readonly int GetHashCode() => HashCode.Combine(Width, Height);
    public override readonly string ToString() => string.Create(CultureInfo.InvariantCulture, $"{Width},{Height}");
}

public struct Rect : IEquatable<Rect>
{
    /// <summary>The smallest rectangle around this one after the change.</summary>
    public static Rect Transform(Rect rect, Media.Matrix matrix) => matrix.TransformBounds(rect);

    private double _width, _height;

    public Rect(double x, double y, double width, double height)
    {
        if (width < 0 || height < 0)
            throw new ArgumentException("A rectangle can't have a negative size.");
        (X, Y, _width, _height) = (x, y, width, height);
    }

    public Rect(Point a, Point b) : this(Math.Min(a.X, b.X), Math.Min(a.Y, b.Y), Math.Abs(a.X - b.X), Math.Abs(a.Y - b.Y)) { }
    public Rect(Point location, Size size) : this(location.X, location.Y, size.Width, size.Height) { }
    public Rect(Size size) : this(0, 0, size.Width, size.Height) { }

    public static Rect Empty { get; } = new() { X = double.PositiveInfinity, Y = double.PositiveInfinity, _width = double.NegativeInfinity, _height = double.NegativeInfinity };
    public double X { get; set; }
    public double Y { get; set; }
    public double Width { readonly get => _width; set => _width = value >= 0 ? value : throw new ArgumentException("A rectangle can't have a negative size."); }
    public double Height { readonly get => _height; set => _height = value >= 0 ? value : throw new ArgumentException("A rectangle can't have a negative size."); }
    public readonly double Left => X;
    public readonly double Top => Y;
    public readonly double Right => IsEmpty ? double.NegativeInfinity : X + _width;
    public readonly double Bottom => IsEmpty ? double.NegativeInfinity : Y + _height;
    public readonly bool IsEmpty => _width < 0;
    public readonly Size Size => IsEmpty ? default : new(_width, _height);
    public readonly Point Location => new(X, Y);
    public readonly Point TopLeft => new(Left, Top);
    public readonly Point TopRight => new(Right, Top);
    public readonly Point BottomLeft => new(Left, Bottom);
    public readonly Point BottomRight => new(Right, Bottom);

    public readonly bool Contains(double x, double y) => !IsEmpty && x >= X && y >= Y && x <= X + _width && y <= Y + _height;
    public readonly bool Contains(Point point) => Contains(point.X, point.Y);
    public readonly bool IntersectsWith(Rect other) => !IsEmpty && !other.IsEmpty && other.Left <= Right && other.Right >= Left && other.Top <= Bottom && other.Bottom >= Top;
    public void Offset(double x, double y) => (X, Y) = (X + x, Y + y);
    public void Offset(Vector by) => Offset(by.X, by.Y);
    public static Rect Offset(Rect rect, Vector by) => new(rect.X + by.X, rect.Y + by.Y, rect._width, rect._height);

    public void Inflate(double width, double height)
    {
        // Smaller than nothing is empty, not turned around.
        if (_width + width * 2 < 0 || _height + height * 2 < 0)
            this = Empty;
        else
            (X, Y, _width, _height) = (X - width, Y - height, _width + width * 2, _height + height * 2);
    }

    public static Rect Inflate(Rect rect, double width, double height)
    {
        rect.Inflate(width, height);
        return rect;
    }

    public void Intersect(Rect other) => this = Intersect(this, other);
    public static Rect Intersect(Rect a, Rect b) => !a.IntersectsWith(b) ? Empty : new(new Point(Math.Max(a.Left, b.Left), Math.Max(a.Top, b.Top)), new Point(Math.Min(a.Right, b.Right), Math.Min(a.Bottom, b.Bottom)));
    public void Union(Rect other) => this = Union(this, other);
    public static Rect Union(Rect a, Rect b) => a.IsEmpty ? b : b.IsEmpty ? a : new(new Point(Math.Min(a.Left, b.Left), Math.Min(a.Top, b.Top)), new Point(Math.Max(a.Right, b.Right), Math.Max(a.Bottom, b.Bottom)));

    public static bool operator ==(Rect a, Rect b) => a.Equals(b);
    public static bool operator !=(Rect a, Rect b) => !a.Equals(b);
    public readonly bool Equals(Rect other) => X == other.X && Y == other.Y && _width == other._width && _height == other._height;
    public override readonly bool Equals(object? obj) => obj is Rect other && Equals(other);
    public override readonly int GetHashCode() => HashCode.Combine(X, Y, _width, _height);
    public override readonly string ToString() => IsEmpty ? "Empty" : string.Create(CultureInfo.InvariantCulture, $"{X},{Y},{_width},{_height}");
}

public struct Int32Rect(int x, int y, int width, int height)
{
    public static Int32Rect Empty => default;
    public int X { get; set; } = x;
    public int Y { get; set; } = y;
    public int Width { get; set; } = width;
    public int Height { get; set; } = height;
    public readonly bool IsEmpty => X == 0 && Y == 0 && Width == 0 && Height == 0;
}

public struct Thickness(double left, double top, double right, double bottom) : IEquatable<Thickness>
{
    public Thickness(double all) : this(all, all, all, all) { }
    public double Left { get; set; } = left;
    public double Top { get; set; } = top;
    public double Right { get; set; } = right;
    public double Bottom { get; set; } = bottom;
    public static bool operator ==(Thickness a, Thickness b) => a.Equals(b);
    public static bool operator !=(Thickness a, Thickness b) => !a.Equals(b);
    public readonly bool Equals(Thickness other) => Left == other.Left && Top == other.Top && Right == other.Right && Bottom == other.Bottom;
    public override readonly bool Equals(object? obj) => obj is Thickness other && Equals(other);
    public override readonly int GetHashCode() => HashCode.Combine(Left, Top, Right, Bottom);
}

public struct CornerRadius(double topLeft, double topRight, double bottomRight, double bottomLeft) : IEquatable<CornerRadius>
{
    public CornerRadius(double all) : this(all, all, all, all) { }
    public double TopLeft { get; set; } = topLeft;
    public double TopRight { get; set; } = topRight;
    public double BottomRight { get; set; } = bottomRight;
    public double BottomLeft { get; set; } = bottomLeft;
    public readonly bool Equals(CornerRadius other) => TopLeft == other.TopLeft && TopRight == other.TopRight && BottomRight == other.BottomRight && BottomLeft == other.BottomLeft;
    public override readonly bool Equals(object? obj) => obj is CornerRadius other && Equals(other);
    public override readonly int GetHashCode() => HashCode.Combine(TopLeft, TopRight, BottomRight, BottomLeft);
}

public readonly struct GridLength(double value, GridUnitType type) : IEquatable<GridLength>
{
    public GridLength(double pixels) : this(pixels, GridUnitType.Pixel) { }
    public static GridLength Auto { get; } = new(1, GridUnitType.Auto);
    public double Value { get; } = value;
    public GridUnitType GridUnitType { get; } = type;
    public bool IsAuto => GridUnitType == GridUnitType.Auto;
    public bool IsStar => GridUnitType == GridUnitType.Star;
    public bool IsAbsolute => GridUnitType == GridUnitType.Pixel;
    public bool Equals(GridLength other) => Value == other.Value && GridUnitType == other.GridUnitType;
    public override bool Equals(object? obj) => obj is GridLength other && Equals(other);
    public override int GetHashCode() => HashCode.Combine(Value, GridUnitType);
}

public readonly struct Duration(TimeSpan time)
{
    public TimeSpan TimeSpan { get; } = time;
    public bool HasTimeSpan => true;
    public static implicit operator Duration(TimeSpan time) => new(time);
}

public readonly struct DpiScale(double x, double y)
{
    public double DpiScaleX { get; } = x;
    public double DpiScaleY { get; } = y;
    public double PixelsPerDip => DpiScaleY;
    public double PixelsPerInchX => 96 * DpiScaleX;
    public double PixelsPerInchY => 96 * DpiScaleY;
}

public readonly record struct FontWeight(int Weight)
{
    public int ToOpenTypeWeight() => Weight;
}

public readonly record struct FontStyle(bool IsItalic);
public readonly record struct FontStretch(int Width);

public static class FontWeights
{
    public static FontWeight Light => new(300);
    public static FontWeight Normal => new(400);
    public static FontWeight Regular => new(400);
    public static FontWeight Medium => new(500);
    public static FontWeight SemiBold => new(600);
    public static FontWeight Bold => new(700);
}

public static class FontStyles
{
    public static FontStyle Normal => new(false);
    public static FontStyle Italic => new(true);
}

public static class FontStretches
{
    public static FontStretch Normal => new(5);
}
