using System.Globalization;
using SkiaSharp;

namespace System.Windows.Media;

public enum SweepDirection { Counterclockwise, Clockwise }
public enum GeometryCombineMode { Union, Intersect, Xor, Exclude }
public enum FillRule { EvenOdd, Nonzero }

public struct Matrix(double m11, double m12, double m21, double m22, double offsetX, double offsetY)
{
    public static Matrix Identity => new(1, 0, 0, 1, 0, 0);
    public double M11 { get; set; } = m11;
    public double M12 { get; set; } = m12;
    public double M21 { get; set; } = m21;
    public double M22 { get; set; } = m22;
    public double OffsetX { get; set; } = offsetX;
    public double OffsetY { get; set; } = offsetY;
    public readonly bool IsIdentity => M11 == 1 && M12 == 0 && M21 == 0 && M22 == 1 && OffsetX == 0 && OffsetY == 0;
    public readonly bool HasInverse => M11 * M22 - M12 * M21 != 0;
    public readonly Point Transform(Point p) => new(p.X * M11 + p.Y * M21 + OffsetX, p.X * M12 + p.Y * M22 + OffsetY);

    /// <summary>First a, then b.</summary>
    public static Matrix operator *(Matrix a, Matrix b) => new(
        a.M11 * b.M11 + a.M12 * b.M21, a.M11 * b.M12 + a.M12 * b.M22, a.M21 * b.M11 + a.M22 * b.M21, a.M21 * b.M12 + a.M22 * b.M22,
        a.OffsetX * b.M11 + a.OffsetY * b.M21 + b.OffsetX, a.OffsetX * b.M12 + a.OffsetY * b.M22 + b.OffsetY);

    public void Invert()
    {
        double size = M11 * M22 - M12 * M21;
        if (size == 0)
            throw new InvalidOperationException("This can't be undone.");
        this = new Matrix(M22 / size, -M12 / size, -M21 / size, M11 / size, (M21 * OffsetY - M22 * OffsetX) / size, (M12 * OffsetX - M11 * OffsetY) / size);
    }

    internal readonly Rect TransformBounds(Rect rect)
    {
        if (rect.IsEmpty)
            return rect;
        var result = new Rect(Transform(rect.TopLeft), Transform(rect.BottomRight));
        return Rect.Union(result, new Rect(Transform(rect.TopRight), Transform(rect.BottomLeft)));
    }

    internal readonly SKMatrix ToSk() => new((float)M11, (float)M21, (float)OffsetX, (float)M12, (float)M22, (float)OffsetY, 0, 0, 1);
}

public abstract class GeneralTransform : Freezable
{
    internal abstract Matrix Matrix { get; }
    public Point Transform(Point point) => Matrix.Transform(point);
    public Rect TransformBounds(Rect rect) => Matrix.TransformBounds(rect);
}

public abstract class Transform : Animation.AnimatableTransform
{
    public static Transform Identity { get; } = new MatrixTransform(Matrix.Identity);
    public Matrix Value => Matrix;

    private protected static DependencyProperty Number(string name, Type owner, double value = 0) => DependencyProperty.Register(name, typeof(double), owner, new PropertyMetadata(value));
}

public sealed class MatrixTransform(Matrix matrix) : Transform
{
    public MatrixTransform(double m11, double m12, double m21, double m22, double x, double y) : this(new Matrix(m11, m12, m21, m22, x, y)) { }
    internal override Matrix Matrix => matrix;
}

public sealed class TranslateTransform : Transform
{
    public static readonly DependencyProperty XProperty = Number("X", typeof(TranslateTransform)), YProperty = Number("Y", typeof(TranslateTransform));

    public TranslateTransform() { }
    public TranslateTransform(double x, double y) => (X, Y) = (x, y);
    public double X { get => (double)GetValue(XProperty)!; set => SetValue(XProperty, value); }
    public double Y { get => (double)GetValue(YProperty)!; set => SetValue(YProperty, value); }
    internal override Matrix Matrix => new(1, 0, 0, 1, X, Y);
}

public sealed class ScaleTransform : Transform
{
    public static readonly DependencyProperty ScaleXProperty = Number("ScaleX", typeof(ScaleTransform), 1), ScaleYProperty = Number("ScaleY", typeof(ScaleTransform), 1),
        CenterXProperty = Number("CenterX", typeof(ScaleTransform)), CenterYProperty = Number("CenterY", typeof(ScaleTransform));

    public ScaleTransform() { }
    public ScaleTransform(double x, double y) => (ScaleX, ScaleY) = (x, y);
    public ScaleTransform(double x, double y, double centerX, double centerY) : this(x, y) => (CenterX, CenterY) = (centerX, centerY);
    public double ScaleX { get => (double)GetValue(ScaleXProperty)!; set => SetValue(ScaleXProperty, value); }
    public double ScaleY { get => (double)GetValue(ScaleYProperty)!; set => SetValue(ScaleYProperty, value); }
    public double CenterX { get => (double)GetValue(CenterXProperty)!; set => SetValue(CenterXProperty, value); }
    public double CenterY { get => (double)GetValue(CenterYProperty)!; set => SetValue(CenterYProperty, value); }
    internal override Matrix Matrix => new(ScaleX, 0, 0, ScaleY, CenterX - ScaleX * CenterX, CenterY - ScaleY * CenterY);
}

public sealed class RotateTransform : Transform
{
    public static readonly DependencyProperty AngleProperty = Number("Angle", typeof(RotateTransform)), CenterXProperty = Number("CenterX", typeof(RotateTransform)), CenterYProperty = Number("CenterY", typeof(RotateTransform));

    public RotateTransform() { }
    public RotateTransform(double angle) => Angle = angle;
    public double Angle { get => (double)GetValue(AngleProperty)!; set => SetValue(AngleProperty, value); }
    public double CenterX { get => (double)GetValue(CenterXProperty)!; set => SetValue(CenterXProperty, value); }
    public double CenterY { get => (double)GetValue(CenterYProperty)!; set => SetValue(CenterYProperty, value); }

    internal override Matrix Matrix
    {
        get
        {
            var (sin, cos) = Math.SinCos(Angle * Math.PI / 180);
            return new Matrix(1, 0, 0, 1, -CenterX, -CenterY) * new Matrix(cos, sin, -sin, cos, CenterX, CenterY);
        }
    }
}

/// <summary>A list that tells its owner when something in it changes.</summary>
public class FreezableCollection<T> : Collections.ObjectModel.Collection<T> where T : Freezable
{
    internal Action? Touched;

    private void PartChanged(object? sender, EventArgs e) => Touched?.Invoke();

    private void Join(T item)
    {
        if (!item.IsFrozen)
            item.Changed += PartChanged;
    }

    protected override void InsertItem(int index, T item)
    {
        base.InsertItem(index, item);
        Join(item);
        Touched?.Invoke();
    }

    protected override void SetItem(int index, T item)
    {
        this[index].Changed -= PartChanged;
        base.SetItem(index, item);
        Join(item);
        Touched?.Invoke();
    }

    protected override void RemoveItem(int index)
    {
        this[index].Changed -= PartChanged;
        base.RemoveItem(index);
        Touched?.Invoke();
    }

    protected override void ClearItems()
    {
        foreach (var item in this)
            item.Changed -= PartChanged;
        base.ClearItems();
        Touched?.Invoke();
    }
}

public sealed class TransformCollection : FreezableCollection<Transform>;

[Markup.ContentProperty(nameof(Children))]
public sealed class TransformGroup : Transform
{
    public TransformGroup() => Children.Touched = RaiseChanged;
    public TransformCollection Children { get; } = [];
    internal override Matrix Matrix => Children.Aggregate(Matrix.Identity, (matrix, transform) => matrix * transform.Matrix);
}

public abstract class Geometry : Animation.Animatable
{
    public static readonly DependencyProperty TransformProperty = DependencyProperty.Register("Transform", typeof(Transform), typeof(Geometry));
    private SKPath? _path;

    private protected Geometry() => Changed += (_, _) => _path = null;

    public Transform? Transform { get => (Transform?)GetValue(TransformProperty); set => SetValue(TransformProperty, value); }
    public Rect Bounds => FromSk(Path.TightBounds);
    public bool FillContains(Point point) => Path.Contains((float)point.X, (float)point.Y);

    private protected abstract SKPath Build();

    /// <summary>The shape, already moved by its transform.</summary>
    internal SKPath Path
    {
        get
        {
            if (_path is not null)
                return _path;
            _path = Build();
            if (Transform is { Value.IsIdentity: false } transform)
                _path.Transform(transform.Value.ToSk());
            return _path;
        }
    }

    internal static Rect FromSk(SKRect rect) => new(rect.Left, rect.Top, rect.Width, rect.Height);

    /// <summary>An outline as in SVG. In XAML it can start with F1, for the other way to fill it.</summary>
    public static Geometry Parse(string text)
    {
        text = text.Trim();
        bool nonzero = false;
        if (text.StartsWith("F0", StringComparison.Ordinal) || text.StartsWith("F1", StringComparison.Ordinal))
            (nonzero, text) = (text[1] == '1', text[2..].TrimStart());
        var path = SKPath.ParseSvgPathData(text) ?? throw new FormatException("This is not the outline of a shape.");
        path.FillType = nonzero ? SKPathFillType.Winding : SKPathFillType.EvenOdd;
        return new PathGeometry(path);
    }

    private sealed class PathGeometry(SKPath path) : Geometry
    {
        private protected override SKPath Build() => new(path);
    }
}

public sealed class RectangleGeometry : Geometry
{
    public static readonly DependencyProperty RectProperty = DependencyProperty.Register("Rect", typeof(Rect), typeof(RectangleGeometry)),
        RadiusXProperty = DependencyProperty.Register("RadiusX", typeof(double), typeof(RectangleGeometry)), RadiusYProperty = DependencyProperty.Register("RadiusY", typeof(double), typeof(RectangleGeometry));

    public RectangleGeometry() { }
    public RectangleGeometry(Rect rect) => Rect = rect;
    public RectangleGeometry(Rect rect, double radiusX, double radiusY) : this(rect) => (RadiusX, RadiusY) = (radiusX, radiusY);
    public Rect Rect { get => (Rect)GetValue(RectProperty)!; set => SetValue(RectProperty, value); }
    public double RadiusX { get => (double)GetValue(RadiusXProperty)!; set => SetValue(RadiusXProperty, value); }
    public double RadiusY { get => (double)GetValue(RadiusYProperty)!; set => SetValue(RadiusYProperty, value); }

    private protected override SKPath Build()
    {
        var path = new SKPath();
        if (!Rect.IsEmpty)
            path.AddRoundRect(DrawingContext.ToSk(Rect), (float)Math.Min(RadiusX, Rect.Width / 2), (float)Math.Min(RadiusY, Rect.Height / 2));
        return path;
    }
}

public sealed class EllipseGeometry(Point center, double radiusX, double radiusY) : Geometry
{
    private protected override SKPath Build()
    {
        var path = new SKPath();
        path.AddOval(DrawingContext.ToSk(new Rect(center.X - radiusX, center.Y - radiusY, radiusX * 2, radiusY * 2)));
        return path;
    }
}

public sealed class LineGeometry(Point from, Point to) : Geometry
{
    private protected override SKPath Build()
    {
        var path = new SKPath();
        path.MoveTo((float)from.X, (float)from.Y);
        path.LineTo((float)to.X, (float)to.Y);
        return path;
    }
}

public sealed class CombinedGeometry(GeometryCombineMode mode, Geometry a, Geometry b) : Geometry
{
    private protected override SKPath Build() => a.Path.Op(b.Path, mode switch
    {
        GeometryCombineMode.Union => SKPathOp.Union,
        GeometryCombineMode.Intersect => SKPathOp.Intersect,
        GeometryCombineMode.Xor => SKPathOp.Xor,
        _ => SKPathOp.Difference
    }) ?? new SKPath();
}

[Markup.ContentProperty(nameof(Children))]
public sealed class GeometryGroup : Geometry
{
    public GeometryGroup() => Children.Touched = RaiseChanged;
    public FreezableCollection<Geometry> Children { get; } = [];
    public FillRule FillRule { get; set; }

    private protected override SKPath Build()
    {
        var path = new SKPath { FillType = FillRule == FillRule.EvenOdd ? SKPathFillType.EvenOdd : SKPathFillType.Winding };
        foreach (var child in Children)
            path.AddPath(child.Path);
        return path;
    }
}

public sealed class StreamGeometry : Geometry
{
    private SKPath _drawn = new();
    public FillRule FillRule { get; set; }

    public StreamGeometryContext Open() => new(path =>
    {
        path.FillType = FillRule == FillRule.EvenOdd ? SKPathFillType.EvenOdd : SKPathFillType.Winding;
        _drawn = path;
        RaiseChanged();
    });

    private protected override SKPath Build() => new(_drawn);
}

public sealed class StreamGeometryContext : IDisposable
{
    private readonly SKPath _path = new();
    private readonly Action<SKPath> _done;
    private bool _closes;

    internal StreamGeometryContext(Action<SKPath> done) => _done = done;

    public void BeginFigure(Point start, bool isFilled, bool isClosed)
    {
        CloseFigure();
        _path.MoveTo((float)start.X, (float)start.Y);
        _closes = isClosed;
    }

    public void LineTo(Point point, bool isStroked, bool isSmoothJoin) => _path.LineTo((float)point.X, (float)point.Y);

    public void ArcTo(Point point, Size size, double rotationAngle, bool isLargeArc, SweepDirection sweep, bool isStroked, bool isSmoothJoin) =>
        _path.ArcTo((float)size.Width, (float)size.Height, (float)rotationAngle, isLargeArc ? SKPathArcSize.Large : SKPathArcSize.Small,
            sweep == SweepDirection.Clockwise ? SKPathDirection.Clockwise : SKPathDirection.CounterClockwise, (float)point.X, (float)point.Y);

    private void CloseFigure()
    {
        if (_closes)
            _path.Close();
        _closes = false;
    }

    public void Close() => Dispose();

    public void Dispose()
    {
        CloseFigure();
        _done(_path);
    }
}
