using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Drawing.Text;
using OddSnap.Toolkit;
using SkiaSharp;

namespace System.Drawing
{
    public sealed class GraphicsState
    {
        internal GraphicsState() { }
        internal SKMatrix World;
        internal Graphics.ClipStep[] Clip = [];
        internal SmoothingMode Smoothing;
        internal PixelOffsetMode Offset;
        internal CompositingMode Compositing;
        internal InterpolationMode Interpolation;
        internal TextRenderingHint Text;
    }

    /// <summary>
    /// GDI+ drawing done by Skia. The one real difference between them: without <see cref="PixelOffsetMode.Half"/>, the
    /// whole numbers of GDI+ are the middles of the pixels, while Skia's are always their corners.
    /// </summary>
    public sealed class Graphics : IDisposable
    {
        internal readonly record struct ClipStep(SKMatrix World, bool Half, SKRect? Area, SKPath? Path, SKRegion? Region, SKClipOperation How);

        /// <summary>A hair less than half: a pixel exactly on the edge belongs to the shape on its right or below it.</summary>
        private const float ToMiddle = 0.499f;

        private readonly SKCanvas _canvas;
        private Image? _image;
        private readonly bool _ownsCanvas;
        private readonly int _base;
        private readonly SKMatrix _device;
        private readonly SKRectI _bounds;
        private SKMatrix _world = SKMatrix.Identity;
        private ClipStep[] _clip = [];
        private bool _clipIsSet = true;

        private Graphics(SKCanvas canvas, bool ownsCanvas, SKRectI bounds)
        {
            _canvas = canvas;
            _ownsCanvas = ownsCanvas;
            _bounds = bounds;
            _device = canvas.TotalMatrix;
            _base = canvas.Save();
            canvas.Save();
        }

        /// <summary>For measuring text without anything to draw on.</summary>
        public static Graphics FromHwnd(IntPtr window) => FromImage(new Bitmap(1, 1));

        public static Graphics FromImage(Image image) => new(new SKCanvas(image.Pixels), true, new SKRectI(0, 0, image.Width, image.Height)) { _image = image };

        /// <summary>For a window that is being painted.</summary>
        public static Graphics FromCanvas(SKCanvas canvas, Size size) => new(canvas, false, new SKRectI(0, 0, size.Width, size.Height));

        public float DpiX => 96;
        public float DpiY => 96;
        public GraphicsUnit PageUnit { get; set; } = GraphicsUnit.Pixel;
        public SmoothingMode SmoothingMode { get; set; } = SmoothingMode.None;
        public PixelOffsetMode PixelOffsetMode { get; set; } = PixelOffsetMode.Default;
        public CompositingMode CompositingMode { get; set; }
        public CompositingQuality CompositingQuality { get; set; }
        public InterpolationMode InterpolationMode { get; set; } = InterpolationMode.Bilinear;
        public TextRenderingHint TextRenderingHint { get; set; }
        public int TextContrast { get; set; } = 4;

        private bool Smooth => SmoothingMode is SmoothingMode.AntiAlias or SmoothingMode.HighQuality;
        private bool WholeNumbersAreMiddles => PixelOffsetMode is not (PixelOffsetMode.Half or PixelOffsetMode.HighQuality);

        // Position and clip

        public Matrix Transform
        {
            get => new(_world);
            set => _world = value.Value;
        }

        public void ResetTransform() => _world = SKMatrix.Identity;
        private void Apply(SKMatrix next, MatrixOrder order) => _world = order == MatrixOrder.Prepend ? SKMatrix.Concat(_world, next) : SKMatrix.Concat(next, _world);
        public void TranslateTransform(float x, float y, MatrixOrder order = MatrixOrder.Prepend) => Apply(SKMatrix.CreateTranslation(x, y), order);
        public void ScaleTransform(float x, float y, MatrixOrder order = MatrixOrder.Prepend) => Apply(SKMatrix.CreateScale(x, y), order);
        public void RotateTransform(float degrees, MatrixOrder order = MatrixOrder.Prepend) => Apply(SKMatrix.CreateRotationDegrees(degrees), order);
        public void MultiplyTransform(Matrix matrix, MatrixOrder order = MatrixOrder.Prepend) => Apply(matrix.Value, order);

        public GraphicsState Save() => new()
        {
            World = _world,
            Clip = _clip,
            Smoothing = SmoothingMode,
            Offset = PixelOffsetMode,
            Compositing = CompositingMode,
            Interpolation = InterpolationMode,
            Text = TextRenderingHint
        };

        public void Restore(GraphicsState state)
        {
            _world = state.World;
            ChangeClip(state.Clip);
            SmoothingMode = state.Smoothing;
            PixelOffsetMode = state.Offset;
            CompositingMode = state.Compositing;
            InterpolationMode = state.Interpolation;
            TextRenderingHint = state.Text;
        }

        public void ResetClip() => ChangeClip([]);
        public void SetClip(Rectangle area, CombineMode how = CombineMode.Replace) => AddClip(new ClipStep(_world, WholeNumbersAreMiddles, area.ToSk(), null, null, How(how)), how);
        public void SetClip(RectangleF area, CombineMode how = CombineMode.Replace) => AddClip(new ClipStep(_world, WholeNumbersAreMiddles, area.ToSk(), null, null, How(how)), how);
        public void SetClip(GraphicsPath path, CombineMode how = CombineMode.Replace) => AddClip(new ClipStep(_world, WholeNumbersAreMiddles, null, new SKPath(path.Path), null, How(how)), how);
        public void SetClip(Region region, CombineMode how) => AddClip(new ClipStep(_world, WholeNumbersAreMiddles, null, null, new SKRegion(region.Skia), How(how)), how);
        public void IntersectClip(Rectangle area) => SetClip(area, CombineMode.Intersect);
        public void IntersectClip(RectangleF area) => SetClip(area, CombineMode.Intersect);
        public void ExcludeClip(Rectangle area) => SetClip(area, CombineMode.Exclude);
        public void ExcludeClip(Region region) => SetClip(region, CombineMode.Exclude);

        private static SKClipOperation How(CombineMode how) => how switch
        {
            CombineMode.Replace or CombineMode.Intersect => SKClipOperation.Intersect,
            CombineMode.Exclude => SKClipOperation.Difference,
            _ => throw new NotSupportedException($"A clip can't be combined with {how} here.")
        };

        private void AddClip(ClipStep step, CombineMode how) => ChangeClip(how == CombineMode.Replace ? [step] : [.. _clip, step]);

        private void ChangeClip(ClipStep[] clip) => (_clip, _clipIsSet) = (clip, false);

        private void ApplyClip()
        {
            if (_clipIsSet)
                return;
            _clipIsSet = true;
            _canvas.RestoreToCount(_base + 1);
            _canvas.Save();
            foreach (var step in _clip)
            {
                var matrix = SKMatrix.Concat(_device, step.World);
                _canvas.SetMatrix(step.Half && step.Region is null ? SKMatrix.Concat(SKMatrix.CreateTranslation(ToMiddle, ToMiddle), matrix) : matrix);
                if (step.Area is { } area)
                    _canvas.ClipRect(area, step.How, antialias: false);
                else if (step.Path is { } path)
                    _canvas.ClipPath(path, step.How, antialias: false);
                else if (step.Region is { } region)
                {
                    // Skia takes regions in the pixels of the canvas, whatever its position is.
                    using var outline = region.GetBoundaryPath();
                    _canvas.ClipPath(outline, step.How, antialias: false);
                }
            }
        }

        public RectangleF ClipBounds
        {
            get
            {
                Ready(half: false);
                var area = _canvas.LocalClipBounds;
                return RectangleF.FromLTRB(area.Left, area.Top, area.Right, area.Bottom);
            }
        }

        public RectangleF VisibleClipBounds => ClipBounds;
        public bool IsVisible(Rectangle area) => ClipBounds.IntersectsWith(area);
        public bool IsVisible(RectangleF area) => ClipBounds.IntersectsWith(area);

        private void Ready(bool half)
        {
            ApplyClip();
            var matrix = SKMatrix.Concat(_device, _world);
            if (half)
                matrix = SKMatrix.Concat(SKMatrix.CreateTranslation(ToMiddle, ToMiddle), matrix);
            _canvas.SetMatrix(matrix);
        }

        private float WorldScale => MathF.Sqrt(Math.Abs(_world.ScaleX * _world.ScaleY - _world.SkewX * _world.SkewY));

        private SKPaint Finish(SKPaint paint, bool? smooth = null)
        {
            paint.IsAntialias = smooth ?? Smooth;
            paint.BlendMode = CompositingMode == CompositingMode.SourceCopy ? SKBlendMode.Src : SKBlendMode.SrcOver;
            return paint;
        }

        // Areas

        public void Clear(Color color)
        {
            Ready(half: false);
            _canvas.Clear(color.ToSk());
            if (_image is not null)
                _image.Glass = color.A == 0 ? [] : null;
        }

        /// <summary>Leaves this place to the glass of the system. False when what is drawn on can't have any.</summary>
        internal bool AddGlass(RectangleF area, float radius)
        {
            if (_image?.Glass is not { } glass)
                return false;
            var place = _world.MapRect(new SKRect(area.Left, area.Top, area.Right, area.Bottom));
            glass.Add(new(new RectangleF(place.Left, place.Top, place.Width, place.Height), radius, OddSnap.Toolkit.GlassUse.Panel));
            return true;
        }

        public void FillRectangle(Brush brush, Rectangle area) => FillRectangle(brush, (RectangleF)area);
        public void FillRectangle(Brush brush, float x, float y, float width, float height) => FillRectangle(brush, new RectangleF(x, y, width, height));

        public void FillRectangle(Brush brush, RectangleF area)
        {
            if (area.Width <= 0 || area.Height <= 0)
                return;
            Ready(WholeNumbersAreMiddles);
            using var paint = Finish(brush.ToPaint());
            _canvas.DrawRect(area.ToSk(), paint);
        }

        public void FillRectangles(Brush brush, RectangleF[] areas)
        {
            foreach (var area in areas)
                FillRectangle(brush, area);
        }

        public void FillRectangles(Brush brush, Rectangle[] areas)
        {
            foreach (var area in areas)
                FillRectangle(brush, area);
        }

        public void FillEllipse(Brush brush, Rectangle area) => FillEllipse(brush, (RectangleF)area);
        public void FillEllipse(Brush brush, float x, float y, float width, float height) => FillEllipse(brush, new RectangleF(x, y, width, height));

        public void FillEllipse(Brush brush, RectangleF area)
        {
            Ready(WholeNumbersAreMiddles);
            using var paint = Finish(brush.ToPaint());
            _canvas.DrawOval(area.ToSk(), paint);
        }

        public void FillPath(Brush brush, GraphicsPath path)
        {
            Ready(WholeNumbersAreMiddles);
            using var paint = Finish(brush.ToPaint());
            _canvas.DrawPath(path.Path, paint);
        }

        public void FillPolygon(Brush brush, Point[] points) => FillPolygon(brush, Array.ConvertAll(points, point => (PointF)point));

        public void FillPolygon(Brush brush, PointF[] points)
        {
            using var path = new GraphicsPath();
            path.AddPolygon(points);
            FillPath(brush, path);
        }

        public void FillPie(Brush brush, Rectangle area, float start, float sweep)
        {
            Ready(WholeNumbersAreMiddles);
            using var paint = Finish(brush.ToPaint());
            _canvas.DrawArc(area.ToSk(), start, sweep, true, paint);
        }

        public void FillRegion(Brush brush, Region region)
        {
            Ready(half: false);
            using var paint = Finish(brush.ToPaint(), smooth: false);
            using var outline = region.Skia.GetBoundaryPath();
            _canvas.DrawPath(outline, paint);
        }

        // Lines

        public void DrawLine(Pen pen, Point from, Point to) => DrawLine(pen, from.X, from.Y, (float)to.X, to.Y);
        public void DrawLine(Pen pen, PointF from, PointF to) => DrawLine(pen, from.X, from.Y, to.X, to.Y);
        public void DrawLine(Pen pen, int x1, int y1, int x2, int y2) => DrawLine(pen, x1, y1, (float)x2, y2);

        public void DrawLine(Pen pen, float x1, float y1, float x2, float y2)
        {
            Ready(WholeNumbersAreMiddles);
            using var paint = Finish(pen.ToPaint(WorldScale));
            _canvas.DrawLine(x1, y1, x2, y2, paint);
        }

        public void DrawLines(Pen pen, Point[] points) => DrawLines(pen, Array.ConvertAll(points, point => (PointF)point));

        public void DrawLines(Pen pen, PointF[] points)
        {
            using var path = new GraphicsPath();
            path.AddLines(points);
            DrawPath(pen, path);
        }

        public void DrawCurve(Pen pen, PointF[] points) => DrawCurve(pen, points, 0.5f);

        public void DrawCurve(Pen pen, PointF[] points, float tension)
        {
            using var path = new GraphicsPath();
            path.AddCurve(points, tension);
            DrawPath(pen, path);
        }

        public void DrawBezier(Pen pen, PointF from, PointF first, PointF second, PointF to)
        {
            using var path = new GraphicsPath();
            path.AddBezier(from, first, second, to);
            DrawPath(pen, path);
        }

        public void DrawPolygon(Pen pen, PointF[] points)
        {
            using var path = new GraphicsPath();
            path.AddPolygon(points);
            DrawPath(pen, path);
        }

        public void DrawPath(Pen pen, GraphicsPath path)
        {
            Ready(WholeNumbersAreMiddles);
            using var paint = Finish(pen.ToPaint(WorldScale));
            _canvas.DrawPath(path.Path, paint);
        }

        public void DrawRectangle(Pen pen, Rectangle area) => DrawRectangle(pen, area.X, area.Y, (float)area.Width, area.Height);
        public void DrawRectangle(Pen pen, RectangleF area) => DrawRectangle(pen, area.X, area.Y, area.Width, area.Height);
        public void DrawRectangle(Pen pen, int x, int y, int width, int height) => DrawRectangle(pen, x, y, (float)width, height);

        public void DrawRectangle(Pen pen, float x, float y, float width, float height)
        {
            Ready(WholeNumbersAreMiddles);
            using var paint = Finish(pen.ToPaint(WorldScale));
            _canvas.DrawRect(x, y, width, height, paint);
        }

        public void DrawEllipse(Pen pen, Rectangle area) => DrawEllipse(pen, (RectangleF)area);
        public void DrawEllipse(Pen pen, float x, float y, float width, float height) => DrawEllipse(pen, new RectangleF(x, y, width, height));

        public void DrawEllipse(Pen pen, RectangleF area)
        {
            Ready(WholeNumbersAreMiddles);
            using var paint = Finish(pen.ToPaint(WorldScale));
            _canvas.DrawOval(area.ToSk(), paint);
        }

        public void DrawArc(Pen pen, Rectangle area, float start, float sweep) => DrawArc(pen, (RectangleF)area, start, sweep);
        public void DrawArc(Pen pen, float x, float y, float width, float height, float start, float sweep) => DrawArc(pen, new RectangleF(x, y, width, height), start, sweep);

        public void DrawArc(Pen pen, RectangleF area, float start, float sweep)
        {
            Ready(WholeNumbersAreMiddles);
            using var paint = Finish(pen.ToPaint(WorldScale));
            _canvas.DrawArc(area.ToSk(), start, sweep, false, paint);
        }

        // Pictures

        public void DrawImage(Image image, int x, int y) => DrawImage(image, new RectangleF(x, y, image.Width, image.Height), All(image), GraphicsUnit.Pixel);
        public void DrawImage(Image image, float x, float y) => DrawImage(image, new RectangleF(x, y, image.Width, image.Height), All(image), GraphicsUnit.Pixel);
        public void DrawImage(Image image, Point at) => DrawImage(image, at.X, at.Y);
        public void DrawImage(Image image, PointF at) => DrawImage(image, at.X, at.Y);
        public void DrawImage(Image image, int x, int y, int width, int height) => DrawImage(image, new RectangleF(x, y, width, height), All(image), GraphicsUnit.Pixel);
        public void DrawImage(Image image, float x, float y, float width, float height) => DrawImage(image, new RectangleF(x, y, width, height), All(image), GraphicsUnit.Pixel);
        public void DrawImage(Image image, Rectangle to) => DrawImage(image, (RectangleF)to, All(image), GraphicsUnit.Pixel);
        public void DrawImage(Image image, RectangleF to) => DrawImage(image, to, All(image), GraphicsUnit.Pixel);
        public void DrawImage(Image image, Rectangle to, Rectangle from, GraphicsUnit unit) => DrawImage(image, (RectangleF)to, (RectangleF)from, unit);
        public void DrawImage(Image image, RectangleF to, RectangleF from, GraphicsUnit unit) => DrawPicture(image, to, from, null);
        public void DrawImage(Image image, Rectangle to, int x, int y, int width, int height, GraphicsUnit unit) => DrawPicture(image, to, new RectangleF(x, y, width, height), null);
        public void DrawImage(Image image, Rectangle to, int x, int y, int width, int height, GraphicsUnit unit, ImageAttributes? attributes) => DrawPicture(image, to, new RectangleF(x, y, width, height), attributes);
        public void DrawImage(Image image, Rectangle to, float x, float y, float width, float height, GraphicsUnit unit, ImageAttributes? attributes) => DrawPicture(image, to, new RectangleF(x, y, width, height), attributes);
        public void DrawImageUnscaled(Image image, int x, int y) => DrawImage(image, x, y);
        public void DrawImageUnscaled(Image image, Point at) => DrawImage(image, at.X, at.Y);

        /// <summary>Onto the parallelogram with these three corners: top left, top right and bottom left.</summary>
        public void DrawImage(Image image, PointF[] corners, RectangleF from, GraphicsUnit unit, ImageAttributes? attributes = null)
        {
            var before = _world;
            var (origin, right, down) = (corners[0], corners[1], corners[2]);
            _world = SKMatrix.Concat(_world, new SKMatrix(
                (right.X - origin.X) / from.Width, (down.X - origin.X) / from.Height, origin.X,
                (right.Y - origin.Y) / from.Width, (down.Y - origin.Y) / from.Height, origin.Y, 0, 0, 1));
            try { DrawPicture(image, new RectangleF(0, 0, from.Width, from.Height), from, attributes); }
            finally { _world = before; }
        }

        private static RectangleF All(Image image) => new(0, 0, image.Width, image.Height);

        private void DrawPicture(Image image, RectangleF to, RectangleF from, ImageAttributes? attributes)
        {
            if (to.Width == 0 || to.Height == 0 || from.Width == 0 || from.Height == 0)
                return;

            float scaleX = Math.Abs(to.Width / from.Width) * MathF.Sqrt(_world.ScaleX * _world.ScaleX + _world.SkewY * _world.SkewY);
            float scaleY = Math.Abs(to.Height / from.Height) * MathF.Sqrt(_world.ScaleY * _world.ScaleY + _world.SkewX * _world.SkewX);
            bool upright = _world is { SkewX: 0, SkewY: 0 };
            bool pixelForPixel = upright && Math.Abs(scaleX - 1) < 1e-5f && Math.Abs(scaleY - 1) < 1e-5f && IsWhole(to.X + _world.TransX) && IsWhole(to.Y + _world.TransY) && IsWhole(from.X) && IsWhole(from.Y);
            var sampling = pixelForPixel || InterpolationMode == InterpolationMode.NearestNeighbor ? new SKSamplingOptions(SKFilterMode.Nearest)
                : Math.Min(scaleX, scaleY) < 0.75f ? new SKSamplingOptions(SKFilterMode.Linear, SKMipmapMode.Linear)
                : InterpolationMode is InterpolationMode.HighQualityBicubic or InterpolationMode.Bicubic or InterpolationMode.High ? new SKSamplingOptions(SKCubicResampler.CatmullRom)
                : new SKSamplingOptions(SKFilterMode.Linear);

            Ready(WholeNumbersAreMiddles && !pixelForPixel);
            using var picture = image.ToSkImage();
            using var paint = Finish(new SKPaint(), smooth: !upright);
            using var filter = attributes?.Matrix?.ToFilter();
            paint.ColorFilter = filter;
            _canvas.DrawImage(picture, from.ToSk(), to.ToSk(), sampling, paint);
        }

        private static bool IsWhole(float value) => Math.Abs(value - MathF.Round(value)) < 1e-4f;

        // Text

        public void DrawString(string? text, Font font, Brush brush, float x, float y) => DrawString(text, font, brush, new RectangleF(x, y, 0, 0), null);
        public void DrawString(string? text, Font font, Brush brush, PointF at) => DrawString(text, font, brush, new RectangleF(at, SizeF.Empty), null);
        public void DrawString(string? text, Font font, Brush brush, float x, float y, StringFormat? format) => DrawString(text, font, brush, new RectangleF(x, y, 0, 0), format);
        public void DrawString(string? text, Font font, Brush brush, PointF at, StringFormat? format) => DrawString(text, font, brush, new RectangleF(at, SizeF.Empty), format);
        public void DrawString(string? text, Font font, Brush brush, RectangleF area) => DrawString(text, font, brush, area, null);

        public void DrawString(string? text, Font font, Brush brush, RectangleF area, StringFormat? format)
        {
            if (string.IsNullOrEmpty(text))
                return;

            Ready(half: false);
            bool clipped = area is { Width: > 0, Height: > 0 } && ((format?.FormatFlags ?? 0) & StringFormatFlags.NoClip) == 0;
            int before = _canvas.Save();
            if (clipped)
                _canvas.ClipRect(area.ToSk());
            using var paint = Finish(brush.ToPaint(), smooth: true);
            DrawLines(new TextLayout(text, font, area, format), font, paint);
            _canvas.RestoreToCount(before);
        }

        internal void DrawLines(TextLayout layout, Font font, SKPaint paint)
        {
            foreach (var line in layout.Lines)
            {
                float baseline = line.Top + font.Ascent;
                // Fitted to the grid means that lines of text stand on whole pixels.
                if (TextRenderingHint != TextRenderingHint.AntiAlias && _world is { SkewX: 0, SkewY: 0, ScaleX: 1, ScaleY: 1 })
                    baseline = MathF.Round(baseline + _world.TransY + 0.25f) - _world.TransY;
                new TextLine(line.Text, font.Skia).Draw(_canvas, line.X, baseline, paint);
                float thickness = Math.Max(1, font.Pixels / 14);
                if (font.Underline)
                    _canvas.DrawRect(line.X, baseline + thickness, line.Width, thickness, paint);
                if (font.Strikeout)
                    _canvas.DrawRect(line.X, baseline - font.Pixels * 0.3f, line.Width, thickness, paint);
            }
        }

        /// <summary>For <c>TextRenderer</c>, which places text itself.</summary>
        internal void DrawTextLines(TextLayout layout, Font font, Color color, Rectangle? clip)
        {
            Ready(half: false);
            int before = _canvas.Save();
            if (clip is { } area)
                _canvas.ClipRect(area.ToSk());
            using var paint = Finish(new SKPaint { Color = color.ToSk() }, smooth: true);
            DrawLines(layout, font, paint);
            _canvas.RestoreToCount(before);
        }

        public SizeF MeasureString(string? text, Font font) => MeasureString(text, font, SizeF.Empty, null);
        public SizeF MeasureString(string? text, Font font, int width) => MeasureString(text, font, new SizeF(width, 999999), null);
        public SizeF MeasureString(string? text, Font font, SizeF room) => MeasureString(text, font, room, null);
        public SizeF MeasureString(string? text, Font font, PointF at, StringFormat? format) => MeasureString(text, font, SizeF.Empty, format);
        public SizeF MeasureString(string? text, Font font, int width, StringFormat? format) => MeasureString(text, font, new SizeF(width, 999999), format);
        public SizeF MeasureString(string? text, Font font, SizeF room, StringFormat? format) =>
            string.IsNullOrEmpty(text) ? SizeF.Empty : new TextLayout(text, font, new RectangleF(PointF.Empty, room), format).Size;

        public Region[] MeasureCharacterRanges(string text, Font font, RectangleF area, StringFormat format)
        {
            var layout = new TextLayout(text, font, area, format);
            return Array.ConvertAll(format.Ranges, range =>
            {
                var region = new Region();
                region.MakeEmpty();
                foreach (var line in layout.Lines)
                {
                    int first = Math.Max(range.First, line.Start) - line.Start;
                    int end = Math.Min(range.First + range.Length, line.Start + line.Text.Length) - line.Start;
                    if (end <= first)
                        continue;
                    float left = line.X + TextLayout.WidthOf(line.Text[..first], font, trailing: true);
                    float right = line.X + TextLayout.WidthOf(line.Text[..end], font, trailing: true);
                    region.Union(new RectangleF(left, line.Top, right - left, font.LineHeight));
                }

                return region;
            });
        }

        public void Flush() => _canvas.Flush();
        public void Flush(FlushIntention intention) => _canvas.Flush();

        public void Dispose()
        {
            _canvas.RestoreToCount(_base);
            if (_ownsCanvas)
                _canvas.Dispose();
        }
    }
}

namespace System.Drawing.Drawing2D
{
    public enum FlushIntention { Flush, Sync }
}
