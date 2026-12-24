using System.Drawing.Imaging;
using SkiaSharp;

namespace System.Drawing.Drawing2D
{
    public sealed class Matrix : IDisposable
    {
        internal SKMatrix Value = SKMatrix.Identity;

        public Matrix() { }
        public Matrix(float m11, float m12, float m21, float m22, float dx, float dy) => Value = new SKMatrix(m11, m21, dx, m12, m22, dy, 0, 0, 1);
        internal Matrix(SKMatrix value) => Value = value;

        public float[] Elements => [Value.ScaleX, Value.SkewY, Value.SkewX, Value.ScaleY, Value.TransX, Value.TransY];
        public float OffsetX => Value.TransX;
        public float OffsetY => Value.TransY;
        public bool IsIdentity => Value.IsIdentity;
        public bool IsInvertible => Value.IsInvertible;

        private void Apply(SKMatrix next, MatrixOrder order) =>
            Value = order == MatrixOrder.Prepend ? SKMatrix.Concat(Value, next) : SKMatrix.Concat(next, Value);

        public void Translate(float x, float y, MatrixOrder order = MatrixOrder.Prepend) => Apply(SKMatrix.CreateTranslation(x, y), order);
        public void Scale(float x, float y, MatrixOrder order = MatrixOrder.Prepend) => Apply(SKMatrix.CreateScale(x, y), order);
        public void Rotate(float degrees, MatrixOrder order = MatrixOrder.Prepend) => Apply(SKMatrix.CreateRotationDegrees(degrees), order);
        public void RotateAt(float degrees, PointF at, MatrixOrder order = MatrixOrder.Prepend) => Apply(SKMatrix.CreateRotationDegrees(degrees, at.X, at.Y), order);
        public void Multiply(Matrix other, MatrixOrder order = MatrixOrder.Prepend) => Apply(other.Value, order);
        public void Reset() => Value = SKMatrix.Identity;

        public void Invert()
        {
            if (!Value.TryInvert(out var inverse))
                throw new ArgumentException("Parameter is not valid.");
            Value = inverse;
        }

        public void TransformPoints(PointF[] points)
        {
            for (int i = 0; i < points.Length; i++)
            {
                var moved = Value.MapPoint(points[i].X, points[i].Y);
                points[i] = new PointF(moved.X, moved.Y);
            }
        }

        public Matrix Clone() => new(Value);
        public void Dispose() { }
    }

    public sealed class GraphicsPath : IDisposable
    {
        private SKPathBuilder _builder = new();
        private SKPath? _path;
        /// <summary>The next piece is joined to the last with a line.</summary>
        private bool _open;

        public GraphicsPath() : this(FillMode.Alternate) { }
        public GraphicsPath(FillMode mode) => FillMode = mode;

        public FillMode FillMode { get; set; }

        internal SKPath Path
        {
            get
            {
                _path ??= _builder.Snapshot();
                _path.FillType = FillMode == FillMode.Alternate ? SKPathFillType.EvenOdd : SKPathFillType.Winding;
                return _path;
            }
        }

        private SKPathBuilder Change()
        {
            _path?.Dispose();
            _path = null;
            return _builder;
        }

        private void Begin(PointF at)
        {
            var builder = Change();
            if (_open)
                builder.LineTo(at.ToSk());
            else
                builder.MoveTo(at.ToSk());
            _open = true;
        }

        public int PointCount => Path.PointCount;
        public PointF[] PathPoints => Path.Points.Select(point => new PointF(point.X, point.Y)).ToArray();

        public PointF GetLastPoint()
        {
            var last = Path.LastPoint;
            return new PointF(last.X, last.Y);
        }

        public void StartFigure() => _open = false;

        public void CloseFigure()
        {
            Change().Close();
            _open = false;
        }

        public void CloseAllFigures() => CloseFigure();

        public void Reset()
        {
            Change().Reset();
            _open = false;
            FillMode = FillMode.Alternate;
        }

        public void AddLine(float x1, float y1, float x2, float y2) => AddLine(new PointF(x1, y1), new PointF(x2, y2));

        public void AddLine(PointF from, PointF to)
        {
            Begin(from);
            _builder.LineTo(to.ToSk());
        }

        public void AddLines(PointF[] points)
        {
            if (points.Length == 0)
                throw new ArgumentException("Parameter is not valid.");
            Begin(points[0]);
            foreach (var point in points.AsSpan(1))
                _builder.LineTo(point.ToSk());
        }

        public void AddLines(Point[] points) => AddLines(Array.ConvertAll(points, point => (PointF)point));

        public void AddArc(RectangleF area, float start, float sweep) => AddArc(area.X, area.Y, area.Width, area.Height, start, sweep);
        public void AddArc(Rectangle area, float start, float sweep) => AddArc(area.X, area.Y, area.Width, area.Height, start, sweep);

        public void AddArc(float x, float y, float width, float height, float start, float sweep)
        {
            var builder = Change();
            builder.ArcTo(SKRect.Create(x, y, width, height), start, Math.Clamp(sweep, -359.99f, 359.99f), !_open);
            _open = true;
        }

        public void AddBezier(PointF from, PointF first, PointF second, PointF to)
        {
            Begin(from);
            _builder.CubicTo(first.ToSk(), second.ToSk(), to.ToSk());
        }

        public void AddBezier(float x1, float y1, float x2, float y2, float x3, float y3, float x4, float y4) =>
            AddBezier(new PointF(x1, y1), new PointF(x2, y2), new PointF(x3, y3), new PointF(x4, y4));

        public void AddCurve(PointF[] points) => AddCurve(points, 0.5f);

        public void AddCurve(PointF[] points, float tension)
        {
            if (points.Length < 2)
                throw new ArgumentException("Parameter is not valid.");
            Begin(points[0]);
            float part = tension / 3;
            for (int i = 0; i < points.Length - 1; i++)
            {
                var before = points[Math.Max(0, i - 1)];
                var from = points[i];
                var to = points[i + 1];
                var after = points[Math.Min(points.Length - 1, i + 2)];
                _builder.CubicTo(
                    from.X + part * (to.X - before.X), from.Y + part * (to.Y - before.Y),
                    to.X - part * (after.X - from.X), to.Y - part * (after.Y - from.Y), to.X, to.Y);
            }
        }

        public void AddRectangle(RectangleF area) => AddWhole(builder => builder.AddRect(area.ToSk()));
        public void AddRectangle(Rectangle area) => AddRectangle((RectangleF)area);
        public void AddEllipse(RectangleF area) => AddWhole(builder => builder.AddOval(area.ToSk()));
        public void AddEllipse(Rectangle area) => AddEllipse((RectangleF)area);
        public void AddEllipse(float x, float y, float width, float height) => AddEllipse(new RectangleF(x, y, width, height));
        public void AddPolygon(PointF[] points) => AddWhole(builder => builder.AddPoly(Array.ConvertAll(points, point => point.ToSk()), true));
        public void AddPolygon(Point[] points) => AddPolygon(Array.ConvertAll(points, point => (PointF)point));

        public void AddPath(GraphicsPath other, bool connect)
        {
            Change().AddPath(other.Path, connect && _open ? SKPathAddMode.Extend : SKPathAddMode.Append);
            _open = other._open;
        }

        public void AddString(string text, FontFamily family, int style, float size, PointF at, StringFormat? format) =>
            AddString(text, family, style, size, new RectangleF(at, SizeF.Empty), format);

        public void AddString(string text, FontFamily family, int style, float size, RectangleF area, StringFormat? format)
        {
            using var font = new Font(family, size, (FontStyle)style, GraphicsUnit.Pixel);
            AddWhole(builder =>
            {
                foreach (var line in new TextLayout(text, font, area, format).Lines)
                    new OddSnap.Toolkit.TextLine(line.Text, font.Skia).AddTo(builder, line.X, line.Top + font.Ascent);
            });
        }

        private void AddWhole(Action<SKPathBuilder> add)
        {
            add(Change());
            _open = false;
        }

        public void Transform(Matrix matrix)
        {
            using var moved = new SKPath();
            Path.Transform(matrix.Value, moved);
            _builder.Dispose();
            _builder = new SKPathBuilder(moved);
            Change();
        }

        public RectangleF GetBounds()
        {
            var bounds = Path.IsEmpty ? SKRect.Empty : Path.ComputeTightBounds();
            return RectangleF.FromLTRB(bounds.Left, bounds.Top, bounds.Right, bounds.Bottom);
        }

        public RectangleF GetBounds(Matrix? matrix, Pen? pen)
        {
            using var copy = (GraphicsPath)Clone();
            if (matrix is not null)
                copy.Transform(matrix);
            var bounds = copy.GetBounds();
            if (pen is not null)
                bounds.Inflate(pen.Width / 2, pen.Width / 2);
            return bounds;
        }

        public bool IsVisible(PointF point) => Path.Contains(point.X, point.Y);
        public bool IsVisible(Point point) => Path.Contains(point.X, point.Y);
        public bool IsVisible(float x, float y) => Path.Contains(x, y);

        public bool IsOutlineVisible(PointF point, Pen pen)
        {
            using var paint = pen.ToPaint();
            using var outline = paint.GetFillPath(Path);
            return outline is not null && outline.Contains(point.X, point.Y);
        }

        public object Clone()
        {
            var copy = new GraphicsPath(FillMode) { _open = _open };
            copy._builder.Dispose();
            copy._builder = new SKPathBuilder(Path);
            return copy;
        }

        public void Dispose()
        {
            _path?.Dispose();
            _builder.Dispose();
        }
    }

    public sealed class ColorBlend(int count)
    {
        public ColorBlend() : this(1) { }
        public Color[] Colors { get; set; } = new Color[count];
        public float[] Positions { get; set; } = new float[count];
    }

    public sealed class LinearGradientBrush : Brush
    {
        private readonly PointF _from, _to;
        private readonly Color _first, _last;

        public LinearGradientBrush(PointF from, PointF to, Color first, Color last) => (_from, _to, _first, _last) = (from, to, first, last);
        public LinearGradientBrush(Point from, Point to, Color first, Color last) : this((PointF)from, (PointF)to, first, last) { }
        public LinearGradientBrush(Rectangle area, Color first, Color last, LinearGradientMode mode) : this((RectangleF)area, first, last, mode) { }

        public LinearGradientBrush(RectangleF area, Color first, Color last, LinearGradientMode mode)
        {
            (_first, _last) = (first, last);
            (_from, _to) = mode switch
            {
                LinearGradientMode.Horizontal => (new PointF(area.Left, area.Top), new PointF(area.Right, area.Top)),
                LinearGradientMode.Vertical => (new PointF(area.Left, area.Top), new PointF(area.Left, area.Bottom)),
                LinearGradientMode.ForwardDiagonal => (new PointF(area.Left, area.Top), new PointF(area.Right, area.Bottom)),
                _ => (new PointF(area.Right, area.Top), new PointF(area.Left, area.Bottom))
            };
        }

        public WrapMode WrapMode { get; set; } = WrapMode.Tile;
        public ColorBlend? InterpolationColors { get; set; }

        internal override void ApplyTo(SKPaint paint)
        {
            var colors = InterpolationColors?.Colors ?? [_first, _last];
            using var shader = SKShader.CreateLinearGradient(_from.ToSk(), _to.ToSk(), Array.ConvertAll(colors, color => color.ToSk()), InterpolationColors?.Positions, TextureBrush.TileX(WrapMode));
            paint.Shader = shader;
        }
    }
}

namespace System.Drawing
{
    using System.Drawing.Drawing2D;

    public abstract class Brush : IDisposable
    {
        internal abstract void ApplyTo(SKPaint paint);

        internal SKPaint ToPaint()
        {
            var paint = new SKPaint { Style = SKPaintStyle.Fill };
            ApplyTo(paint);
            return paint;
        }

        public void Dispose()
        {
            Dispose(true);
            GC.SuppressFinalize(this);
        }

        protected virtual void Dispose(bool disposing) { }
    }

    public sealed class SolidBrush(Color color) : Brush
    {
        public Color Color { get; set; } = color;
        internal override void ApplyTo(SKPaint paint) => paint.Color = Color.ToSk();
    }

    public sealed class TextureBrush : Brush
    {
        private readonly Bitmap _picture;
        private readonly WrapMode _wrap;
        private SKMatrix _transform = SKMatrix.Identity;

        public TextureBrush(Image picture) : this(picture, WrapMode.Tile) { }
        public TextureBrush(Image picture, WrapMode wrap) => (_picture, _wrap) = (new Bitmap(picture, PixelFormat.Format32bppPArgb), wrap);

        public void TranslateTransform(float x, float y) => _transform = SKMatrix.Concat(_transform, SKMatrix.CreateTranslation(x, y));
        public void ScaleTransform(float x, float y) => _transform = SKMatrix.Concat(_transform, SKMatrix.CreateScale(x, y));
        public void ResetTransform() => _transform = SKMatrix.Identity;

        internal static SKShaderTileMode TileX(WrapMode wrap) => wrap switch
        {
            WrapMode.TileFlipX or WrapMode.TileFlipXY => SKShaderTileMode.Mirror,
            WrapMode.Clamp => SKShaderTileMode.Decal,
            _ => SKShaderTileMode.Repeat
        };

        private static SKShaderTileMode TileY(WrapMode wrap) => TileX(wrap switch { WrapMode.TileFlipX => WrapMode.Tile, WrapMode.TileFlipY => WrapMode.TileFlipXY, _ => wrap });

        internal override void ApplyTo(SKPaint paint)
        {
            using var image = _picture.ToSkImage();
            using var shader = image.ToShader(TileX(_wrap), TileY(_wrap), new SKSamplingOptions(SKFilterMode.Linear), _transform);
            paint.Shader = shader;
        }

        protected override void Dispose(bool disposing) => _picture.Dispose();
    }

    public static class Brushes
    {
        public static Brush White { get; } = new SolidBrush(Color.White);
        public static Brush Black { get; } = new SolidBrush(Color.Black);
        public static Brush Red { get; } = new SolidBrush(Color.Red);
        public static Brush Transparent { get; } = new SolidBrush(Color.Transparent);
    }

    public static class Pens
    {
        public static Pen White { get; } = new(Color.White);
        public static Pen Black { get; } = new(Color.Black);
    }

    public sealed class Pen : IDisposable
    {
        private readonly Brush? _brush;

        public Pen(Color color, float width = 1) => (Color, Width) = (color, width);
        public Pen(Brush brush, float width = 1) => (_brush, Width) = (brush, width);

        public Color Color { get; set; }
        public float Width { get; set; }
        public LineCap StartCap { get; set; }
        public LineCap EndCap { get; set; }
        public DashCap DashCap { get; set; }
        public LineJoin LineJoin { get; set; }
        public float MiterLimit { get; set; } = 10;
        public PenAlignment Alignment { get; set; }
        public float DashOffset { get; set; }
        public DashStyle DashStyle { get; set; }

        private float[] _pattern = [];
        public float[] DashPattern
        {
            get => _pattern;
            set => (_pattern, DashStyle) = (value, DashStyle.Custom);
        }

        public void SetLineCap(LineCap start, LineCap end, DashCap dash) => (StartCap, EndCap, DashCap) = (start, end, dash);

        internal SKPaint ToPaint(float scale = 1)
        {
            // Never thinner than a pixel, however small the drawing is shown.
            float width = Math.Max(Width, 1 / Math.Max(scale, 0.0001f));
            var paint = new SKPaint
            {
                Style = SKPaintStyle.Stroke,
                StrokeWidth = width,
                StrokeMiter = MiterLimit,
                StrokeCap = StartCap switch { LineCap.Round => SKStrokeCap.Round, LineCap.Square => SKStrokeCap.Square, _ => SKStrokeCap.Butt },
                StrokeJoin = LineJoin switch { LineJoin.Round => SKStrokeJoin.Round, LineJoin.Bevel => SKStrokeJoin.Bevel, _ => SKStrokeJoin.Miter }
            };
            if (_brush is null)
                paint.Color = Color.ToSk();
            else
                _brush.ApplyTo(paint);

            float[] pattern = DashStyle switch
            {
                DashStyle.Dash => [3, 1],
                DashStyle.Dot => [1, 1],
                DashStyle.DashDot => [3, 1, 1, 1],
                DashStyle.DashDotDot => [3, 1, 1, 1, 1, 1],
                DashStyle.Custom => _pattern.Length % 2 == 0 ? _pattern : [.. _pattern, .. _pattern],
                _ => []
            };
            if (pattern.Length > 0)
            {
                using var dashes = SKPathEffect.CreateDash(Array.ConvertAll(pattern, part => part * width), DashOffset * width);
                paint.PathEffect = dashes;
                paint.StrokeCap = DashCap == DashCap.Round ? SKStrokeCap.Round : SKStrokeCap.Butt;
            }

            return paint;
        }

        public void Dispose() { }
    }

    /// <summary>An area made of whole pixels.</summary>
    public sealed class Region : IDisposable
    {
        private static readonly SKRectI Everything = new(-4_000_000, -4_000_000, 4_000_000, 4_000_000);

        public Region() => Skia = new SKRegion(Everything);
        public Region(Rectangle area) => Skia = new SKRegion(area.ToSkI());
        public Region(RectangleF area) : this(Rectangle.Round(area)) { }
        public Region(GraphicsPath path) => Skia = FromPath(path);

        internal SKRegion Skia { get; }

        private static SKRegion FromPath(GraphicsPath path)
        {
            var region = new SKRegion();
            region.SetPath(path.Path);
            return region;
        }

        private void Combine(Rectangle area, SKRegionOperation how) => Skia.Op(area.ToSkI(), how);

        private void Combine(GraphicsPath path, SKRegionOperation how)
        {
            using var other = FromPath(path);
            Skia.Op(other, how);
        }

        public void Union(Rectangle area) => Combine(area, SKRegionOperation.Union);
        public void Union(RectangleF area) => Combine(Rectangle.Round(area), SKRegionOperation.Union);
        public void Union(GraphicsPath path) => Combine(path, SKRegionOperation.Union);
        public void Union(Region other) => Skia.Op(other.Skia, SKRegionOperation.Union);
        public void Exclude(Rectangle area) => Combine(area, SKRegionOperation.Difference);
        public void Exclude(RectangleF area) => Combine(Rectangle.Round(area), SKRegionOperation.Difference);
        public void Exclude(GraphicsPath path) => Combine(path, SKRegionOperation.Difference);
        public void Exclude(Region other) => Skia.Op(other.Skia, SKRegionOperation.Difference);
        public void Intersect(Rectangle area) => Combine(area, SKRegionOperation.Intersect);
        public void Intersect(RectangleF area) => Combine(Rectangle.Round(area), SKRegionOperation.Intersect);
        public void Intersect(GraphicsPath path) => Combine(path, SKRegionOperation.Intersect);
        public void Intersect(Region other) => Skia.Op(other.Skia, SKRegionOperation.Intersect);
        public void Translate(int x, int y) => Skia.Translate(x, y);
        public void MakeEmpty() => Skia.SetEmpty();
        public void MakeInfinite() => Skia.SetRect(Everything);
        public bool IsEmpty(Graphics graphics) => Skia.IsEmpty;
        public bool IsVisible(Point point) => Skia.Contains(point.X, point.Y);
        public bool IsVisible(Rectangle area) => Skia.Intersects(area.ToSkI());

        public RectangleF GetBounds(Graphics graphics)
        {
            var bounds = Skia.Bounds;
            return RectangleF.FromLTRB(bounds.Left, bounds.Top, bounds.Right, bounds.Bottom);
        }

        public Region Clone()
        {
            var copy = new Region();
            copy.Skia.SetRegion(Skia);
            return copy;
        }

        public void Dispose() => Skia.Dispose();
    }
}
