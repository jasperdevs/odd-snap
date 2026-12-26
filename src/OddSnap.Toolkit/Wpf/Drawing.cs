using System.Collections.Concurrent;
using System.Globalization;
using System.Windows.Media.Imaging;
using OddSnap.Toolkit;
using SkiaSharp;

namespace System.Windows.Media;

public enum Stretch { None, Fill, Uniform, UniformToFill }
public enum TileMode { None, Tile }
public enum BrushMappingMode { Absolute, RelativeToBoundingBox }
public enum PenLineCap { Flat, Square, Round }
public enum PenLineJoin { Miter, Bevel, Round }
public enum BitmapScalingMode { Unspecified, LowQuality, HighQuality, NearestNeighbor }

public abstract class Brush : Animation.Animatable
{
    public static readonly DependencyProperty OpacityProperty = DependencyProperty.Register("Opacity", typeof(double), typeof(Brush), new PropertyMetadata(1.0));
    public double Opacity { get => (double)GetValue(OpacityProperty)!; set => SetValue(OpacityProperty, value); }

    /// <summary>What to fill this area with. Null when there is nothing to see.</summary>
    internal abstract SKPaint? ToPaint(Rect area);
}

public sealed class SolidColorBrush : Brush
{
    public static readonly DependencyProperty ColorProperty = DependencyProperty.Register("Color", typeof(Color), typeof(SolidColorBrush), new PropertyMetadata(Colors.Transparent));
    public SolidColorBrush() { }
    public SolidColorBrush(Color color) => Color = color;
    public Color Color { get => (Color)GetValue(ColorProperty)!; set => SetValue(ColorProperty, value); }

    internal override SKPaint? ToPaint(Rect area)
    {
        byte alpha = (byte)Math.Round(Color.A * Math.Clamp(Opacity, 0, 1));
        return alpha == 0 ? null : new SKPaint { IsAntialias = true, Color = new SKColor(Color.R, Color.G, Color.B, alpha) };
    }
}

public abstract class TileBrush : Brush
{
    public TileMode TileMode { get; set; }
    public Stretch Stretch { get; set; } = Stretch.Fill;
    public Rect Viewport { get; set; } = new(0, 0, 1, 1);
    public BrushMappingMode ViewportUnits { get; set; } = BrushMappingMode.RelativeToBoundingBox;
    public Rect Viewbox { get; set; } = new(0, 0, 1, 1);
    public BrushMappingMode ViewboxUnits { get; set; } = BrushMappingMode.RelativeToBoundingBox;

    /// <summary>The size of what is drawn, and how.</summary>
    private protected abstract (Rect Bounds, Action<DrawingContext> Draw)? Content { get; }

    internal override SKPaint? ToPaint(Rect area)
    {
        if (Opacity <= 0 || area.IsEmpty || Content is not { Bounds: { Width: > 0, Height: > 0 } bounds } content)
            return null;
        static Rect In(Rect rect, BrushMappingMode units, Rect whole) => units == BrushMappingMode.Absolute ? rect
            : new Rect(whole.X + rect.X * whole.Width, whole.Y + rect.Y * whole.Height, rect.Width * whole.Width, rect.Height * whole.Height);
        Rect from = In(Viewbox, ViewboxUnits, bounds), to = In(Viewport, ViewportUnits, area);
        if (from.Width <= 0 || from.Height <= 0 || to.Width <= 0 || to.Height <= 0)
            return null;
        // Recorded at 0,0 and moved after that: Skia loses a picture that isn't repeated when it starts anywhere else.
        var tileArea = new Rect(to.Size);
        var fitted = Fit(from.Size, tileArea, Stretch);

        using var recorder = new SKPictureRecorder();
        var canvas = recorder.BeginRecording(DrawingContext.ToSk(tileArea));
        canvas.Translate((float)fitted.X, (float)fitted.Y);
        canvas.Scale((float)(fitted.Width / from.Width), (float)(fitted.Height / from.Height));
        canvas.Translate((float)-from.X, (float)-from.Y);
        content.Draw(new DrawingContext(canvas));
        using var picture = recorder.EndRecording();
        var tile = TileMode == TileMode.Tile ? SKShaderTileMode.Repeat : SKShaderTileMode.Decal;
        return new SKPaint { IsAntialias = true, Shader = picture.ToShader(tile, tile, SKFilterMode.Linear, SKMatrix.CreateTranslation((float)to.X, (float)to.Y), DrawingContext.ToSk(tileArea)), Color = SKColors.Black.WithAlpha((byte)Math.Round(255 * Math.Clamp(Opacity, 0, 1))) };
    }

    internal static Rect Fit(Size content, Rect area, Stretch stretch)
    {
        double x = area.Width / content.Width, y = area.Height / content.Height;
        (x, y) = stretch switch
        {
            Stretch.None => (1, 1),
            Stretch.Uniform => (Math.Min(x, y), Math.Min(x, y)),
            Stretch.UniformToFill => (Math.Max(x, y), Math.Max(x, y)),
            _ => (x, y)
        };
        double width = content.Width * x, height = content.Height * y;
        return new Rect(area.X + (area.Width - width) / 2, area.Y + (area.Height - height) / 2, width, height);
    }
}

public sealed class ImageBrush(ImageSource? image) : TileBrush
{
    public ImageBrush() : this(null) { }
    public ImageSource? ImageSource { get; set; } = image;
    private protected override (Rect, Action<DrawingContext>)? Content => ImageSource is { } image ? (new Rect(0, 0, image.Width, image.Height), context => context.DrawImage(image, new Rect(0, 0, image.Width, image.Height))) : null;
}

public sealed class DrawingBrush(Drawing drawing) : TileBrush
{
    private protected override (Rect, Action<DrawingContext>)? Content => (drawing.Bounds, context => context.DrawDrawing(drawing));
}

public static class Brushes
{
    private static SolidColorBrush Make(Color color)
    {
        var brush = new SolidColorBrush(color);
        brush.Freeze();
        return brush;
    }

    public static SolidColorBrush Transparent { get; } = Make(Colors.Transparent);
    public static SolidColorBrush White { get; } = Make(Colors.White);
    public static SolidColorBrush Black { get; } = Make(Colors.Black);
    public static SolidColorBrush Gray { get; } = Make(Color.FromRgb(128, 128, 128));
    public static SolidColorBrush DodgerBlue { get; } = Make(Color.FromRgb(30, 144, 255));
}

public sealed class Pen(Brush? brush, double thickness) : Freezable
{
    public Brush? Brush { get; set; } = brush;
    public double Thickness { get; set; } = thickness;
    public PenLineCap StartLineCap { get; set; }
    public PenLineCap EndLineCap { get; set; }
    public PenLineJoin LineJoin { get; set; }

    internal SKPaint? ToPaint(Rect area)
    {
        if (Thickness <= 0 || Brush?.ToPaint(Rect.Inflate(area, Thickness, Thickness)) is not { } paint)
            return null;
        paint.Style = SKPaintStyle.Stroke;
        paint.StrokeWidth = (float)Thickness;
        paint.StrokeCap = StartLineCap switch { PenLineCap.Round => SKStrokeCap.Round, PenLineCap.Square => SKStrokeCap.Square, _ => SKStrokeCap.Butt };
        paint.StrokeJoin = LineJoin switch { PenLineJoin.Round => SKStrokeJoin.Round, PenLineJoin.Bevel => SKStrokeJoin.Bevel, _ => SKStrokeJoin.Miter };
        paint.StrokeMiter = 10;
        return paint;
    }
}

public abstract class ImageSource : Freezable
{
    public abstract double Width { get; }
    public abstract double Height { get; }
    internal abstract void Draw(DrawingContext context, Rect area);
}

public sealed class DrawingImage(Drawing drawing) : ImageSource
{
    public Drawing Drawing { get; } = drawing;
    public override double Width => Drawing.Bounds is { IsEmpty: false } bounds ? bounds.Width : 0;
    public override double Height => Drawing.Bounds is { IsEmpty: false } bounds ? bounds.Height : 0;

    internal override void Draw(DrawingContext context, Rect area)
    {
        var bounds = Drawing.Bounds;
        if (bounds.IsEmpty || bounds.Width <= 0 || bounds.Height <= 0)
            return;
        double x = area.Width / bounds.Width, y = area.Height / bounds.Height;
        context.PushTransform(new MatrixTransform(x, 0, 0, y, area.X - bounds.X * x, area.Y - bounds.Y * y));
        context.DrawDrawing(Drawing);
        context.Pop();
    }
}

public abstract class Drawing : Freezable
{
    public abstract Rect Bounds { get; }
    internal abstract void Draw(DrawingContext context);
}

public sealed class GeometryDrawing(Brush? brush, Pen? pen, Geometry geometry) : Drawing
{
    public override Rect Bounds => pen is null ? geometry.Bounds : Rect.Inflate(geometry.Bounds, pen.Thickness / 2, pen.Thickness / 2);
    internal override void Draw(DrawingContext context) => context.DrawGeometry(brush, pen, geometry);
}

/// <summary>An icon of the system, in the middle of an area as large as those of the app. See <see cref="IDesktop.GetIcon"/>.</summary>
public sealed class IconDrawing(string icon, bool filled, Brush brush, Rect area, float detail) : Drawing
{
    public const float WindowDetail = 2;

    // The icons of a Mac are made to be as large as the text beside them, ours are 20 units with a margin.
    private const double TextSize = 0.74;

    public override Rect Bounds => area;

    internal override void Draw(DrawingContext context)
    {
        using var paint = brush.ToPaint(area);
        if (paint is not null)
            SystemIcons.Draw(context.Canvas, icon, filled, (float)(area.Height * TextSize), new SKPoint((float)(area.X + area.Width / 2), (float)(area.Y + area.Height / 2)), paint, detail);
    }
}

public sealed class ImageDrawing(ImageSource image, Rect area) : Drawing
{
    public override Rect Bounds => area;
    internal override void Draw(DrawingContext context) => context.DrawImage(image, area);
}

public sealed class DrawingCollection : FreezableCollection<Drawing>;

[Markup.ContentProperty(nameof(Children))]
public sealed class DrawingGroup : Drawing
{
    public DrawingGroup() => Children.Touched = RaiseChanged;
    public DrawingCollection Children { get; } = [];
    public Transform? Transform { get; set; }
    public Geometry? ClipGeometry { get; set; }
    public double Opacity { get; set; } = 1;

    public override Rect Bounds
    {
        get
        {
            var bounds = Children.Aggregate(Rect.Empty, (all, child) => Rect.Union(all, child.Bounds));
            if (ClipGeometry is not null)
                bounds = Rect.Intersect(bounds, ClipGeometry.Bounds);
            return Transform?.TransformBounds(bounds) ?? bounds;
        }
    }

    internal override void Draw(DrawingContext context)
    {
        context.PushTransform(Transform);
        context.PushClip(ClipGeometry);
        context.PushOpacity(Opacity);
        foreach (var child in Children)
            child.Draw(context);
        for (int i = 0; i < 3; i++)
            context.Pop();
    }
}

public sealed class DrawingContext : IDisposable
{
    private readonly Action? _done;
    private readonly Stack<int> _saved = [];
    private readonly Stack<(Matrix, Rect)> _states = [];
    private Matrix _matrix = Matrix.Identity;
    private Rect _clip = Rect.Empty;

    internal DrawingContext(SKCanvas canvas, Action? done = null) => (Canvas, _done) = (canvas, done);

    internal SKCanvas Canvas { get; }
    internal BitmapScalingMode Scaling { get; set; }

    /// <summary>While this is on, <see cref="DrawnBounds"/> collects the bounds of everything drawn through this context, cut down by the bounds of the clips in effect. One element is recorded with it on, so the mouse can take hold where it draws, as WPF does. Drawing straight on <see cref="Canvas"/> is not seen.</summary>
    internal bool Tracking { get; set; }
    internal Rect DrawnBounds { get; private set; } = Rect.Empty;

    private void Drawn(Rect bounds, bool drawn, Pen? pen = null)
    {
        if (!Tracking || !drawn || bounds.IsEmpty)
            return;
        if (pen is { Thickness: > 0 })
            bounds = Rect.Inflate(bounds, pen.Thickness / 2, pen.Thickness / 2);
        bounds = _matrix.TransformBounds(bounds);
        if (!_clip.IsEmpty)
            bounds = Rect.Intersect(bounds, _clip);
        if (bounds.Width > 0 && bounds.Height > 0)
            DrawnBounds = Rect.Union(DrawnBounds, bounds);
    }

    internal static SKRect ToSk(Rect rect) => rect.IsEmpty ? SKRect.Empty : new((float)rect.Left, (float)rect.Top, (float)rect.Right, (float)rect.Bottom);

    private static void With(SKPaint? paint, Action<SKPaint> draw)
    {
        if (paint is null)
            return;
        using (paint)
        {
            draw(paint);
            paint.Shader?.Dispose();
        }
    }

    public void DrawRectangle(Brush? brush, Pen? pen, Rect rect)
    {
        if (rect.IsEmpty)
            return;
        Drawn(rect, brush is not null || pen is { Thickness: > 0, Brush: not null }, pen);
        With(brush?.ToPaint(rect), paint => Canvas.DrawRect(ToSk(rect), paint));
        With(pen?.ToPaint(rect), paint => Canvas.DrawRect(ToSk(rect), paint));
    }

    public void DrawRoundedRectangle(Brush? brush, Pen? pen, Rect rect, double radiusX, double radiusY)
    {
        if (rect.IsEmpty)
            return;
        float x = (float)Math.Min(radiusX, rect.Width / 2), y = (float)Math.Min(radiusY, rect.Height / 2);
        Drawn(rect, brush is not null || pen is { Thickness: > 0, Brush: not null }, pen);
        With(brush?.ToPaint(rect), paint => Canvas.DrawRoundRect(ToSk(rect), x, y, paint));
        With(pen?.ToPaint(rect), paint => Canvas.DrawRoundRect(ToSk(rect), x, y, paint));
    }

    public void DrawEllipse(Brush? brush, Pen? pen, Point center, double radiusX, double radiusY)
    {
        var rect = new Rect(center.X - radiusX, center.Y - radiusY, radiusX * 2, radiusY * 2);
        Drawn(rect, brush is not null || pen is { Thickness: > 0, Brush: not null }, pen);
        With(brush?.ToPaint(rect), paint => Canvas.DrawOval(ToSk(rect), paint));
        With(pen?.ToPaint(rect), paint => Canvas.DrawOval(ToSk(rect), paint));
    }

    public void DrawLine(Pen? pen, Point from, Point to)
    {
        Drawn(new Rect(from, to), pen is { Thickness: > 0, Brush: not null }, pen);
        With(pen?.ToPaint(new Rect(from, to)), paint => Canvas.DrawLine((float)from.X, (float)from.Y, (float)to.X, (float)to.Y, paint));
    }

    public void DrawGeometry(Brush? brush, Pen? pen, Geometry? geometry)
    {
        if (geometry is null)
            return;
        Drawn(geometry.Bounds, brush is not null || pen is { Thickness: > 0, Brush: not null }, pen);
        With(brush?.ToPaint(geometry.Bounds), paint => Canvas.DrawPath(geometry.Path, paint));
        With(pen?.ToPaint(geometry.Bounds), paint => Canvas.DrawPath(geometry.Path, paint));
    }

    public void DrawImage(ImageSource? image, Rect area)
    {
        if (!area.IsEmpty)
        {
            Drawn(area, image is not null);
            image?.Draw(this, area);
        }
    }

    public void DrawDrawing(Drawing? drawing) => drawing?.Draw(this);

    public void DrawText(FormattedText text, Point at)
    {
        Drawn(new Rect(at, new Size(text.Width, text.Height)), text.Width > 0 && text.Height > 0);
        text.Draw(this, at);
    }

    public void PushTransform(Transform? transform)
    {
        _saved.Push(Canvas.Save());
        _states.Push((_matrix, _clip));
        if (transform is not null)
        {
            Canvas.Concat(transform.Value.ToSk());
            _matrix = transform.Value * _matrix;
        }
    }

    public void PushClip(Geometry? clip)
    {
        _saved.Push(Canvas.Save());
        _states.Push((_matrix, _clip));
        if (clip is not null)
        {
            Canvas.ClipPath(clip.Path, SKClipOperation.Intersect, antialias: true);
            var bounds = _matrix.TransformBounds(clip.Bounds);
            _clip = _clip.IsEmpty ? bounds : Rect.Intersect(_clip, bounds);
        }
    }

    public void PushOpacity(double opacity)
    {
        _states.Push((_matrix, _clip));
        if (opacity >= 1)
        {
            _saved.Push(Canvas.Save());
            return;
        }

        using var paint = new SKPaint { Color = SKColors.Black.WithAlpha((byte)Math.Round(255 * Math.Max(0, opacity))) };
        _saved.Push(Canvas.SaveLayer(paint));
    }

    public void Pop()
    {
        Canvas.RestoreToCount(_saved.Pop());
        (_matrix, _clip) = _states.Pop();
    }
    public void Close() => Dispose();
    public void Dispose() => _done?.Invoke();
}

public sealed class FontFamily(string source)
{
    public string Source { get; } = source;
    public override string ToString() => Source;
    public override bool Equals(object? obj) => obj is FontFamily other && other.Source == Source;
    public override int GetHashCode() => Source.GetHashCode();

    private static readonly ConcurrentDictionary<(string, int, bool), SKTypeface> Faces = new();

    /// <summary>The first font of the list that this system has.</summary>
    internal SKTypeface Find(FontWeight weight, FontStyle style) => Faces.GetOrAdd((Source, weight.Weight, style.IsItalic), static key =>
    {
        var (source, weight, italic) = key;
        foreach (var name in source.Split(',', StringSplitOptions.TrimEntries))
        {
            string wanted = weight is >= 550 and < 650 ? name + " Semibold" : name;
            if ((FontLibrary.Find(wanted, weight >= 650, italic) ?? FontLibrary.Find(name, weight >= 550, italic)) is { } found)
                return found;
        }

        return FontLibrary.Find(FontLibrary.DefaultFamily, weight >= 550, italic) ?? SKTypeface.Default;
    });
}

public sealed class Typeface(FontFamily family, FontStyle style, FontWeight weight, FontStretch stretch)
{
    public FontFamily FontFamily { get; } = family;
    public FontStyle Style { get; } = style;
    public FontWeight Weight { get; } = weight;
    public FontStretch Stretch { get; } = stretch;
}

/// <summary>Text that is broken into lines and measured.</summary>
public sealed class FormattedText(string text, CultureInfo culture, FlowDirection direction, Typeface typeface, double size, Brush? foreground, double pixelsPerDip)
{
    private double _maxWidth;
    private int _maxLines = int.MaxValue;
    private TextTrimming _trimming = TextTrimming.WordEllipsis;
    private TextLayout? _layout;

    public string Text { get; } = text;
    public CultureInfo Culture { get; } = culture;
    public double PixelsPerDip { get; } = pixelsPerDip;
    public double MaxTextWidth { get => _maxWidth; set => (_maxWidth, _layout) = (value, null); }
    public int MaxLineCount { get => _maxLines; set => (_maxLines, _layout) = (value, null); }
    public TextTrimming Trimming { get => _trimming; set => (_trimming, _layout) = (value, null); }

    private TextLayout Layout => _layout ??= new TextLayout([new TextRun(Text, typeface.FontFamily, size, typeface.Weight, typeface.Style, foreground)],
        _maxWidth > 0 ? _maxWidth : double.PositiveInfinity, _maxWidth > 0 ? TextWrapping.Wrap : TextWrapping.NoWrap, _trimming, _maxLines, rightToLeft: direction == FlowDirection.RightToLeft);

    public double Width => Layout.Width;
    public double Height => Layout.Height;
    internal void Draw(DrawingContext context, Point at) => Layout.Draw(context, at, _maxWidth > 0 ? _maxWidth : Layout.Width, direction == FlowDirection.RightToLeft ? TextAlignment.Right : TextAlignment.Left);
}

/// <summary>A piece of text that looks the same all the way.</summary>
internal sealed record TextRun(string Text, FontFamily Family, double Size, FontWeight Weight, FontStyle Style, Brush? Foreground, bool Underlined = false, object? Source = null)
{
    /// <summary>The symbols keep their size, because they are placed in boxes.</summary>
    public double Size { get; } = Family.Source.Contains("Icons", StringComparison.Ordinal) ? Size : Size * SystemLook.TextScale;
    public bool IsIcon => Family.Source.Contains("Icons", StringComparison.Ordinal);
}

internal sealed class TextLayout
{
    /// <summary>Some letters that look the same and read the same way.</summary>
    internal readonly record struct Part(TextRun Run, int Start, int Length, TextLine Line, double X, double Width, bool RightToLeft)
    {
        public int End => Start + Length;
    }

    /// <summary>The parts are from left to right.</summary>
    internal sealed record Row(List<Part> Parts, int Start, int End, double Width, double Height, double Baseline, double Y);

    private readonly IReadOnlyList<TextRun> _runs;
    private readonly string _text;
    private readonly bool _rightToLeft, _isPlain;

    public List<Row> Rows { get; } = [];
    public double Width { get; }
    public double Height { get; }

    /// <param name="lineHeight">Of every line, or null for that of the font.</param>
    /// <param name="rightToLeft">How the language of the text reads. Where the text is aligned to is up to who draws it.</param>
    public TextLayout(IReadOnlyList<TextRun> runs, double maxWidth, TextWrapping wrapping, TextTrimming trimming, int maxRows = int.MaxValue, double? lineHeight = null, double maxHeight = double.PositiveInfinity, bool rightToLeft = false)
    {
        _runs = runs;
        _text = string.Concat(runs.Select(run => run.Text));
        _rightToLeft = rightToLeft;
        _isPlain = !rightToLeft && ReadingOrder.IsPlain(_text);
        double y = 0;
        int start = 0;
        do
        {
            int newline = _text.IndexOf('\n', start), paragraph = newline < 0 ? _text.Length : newline;
            int shown = paragraph > start && _text[paragraph - 1] == '\r' ? paragraph - 1 : paragraph;
            do
            {
                int end = wrapping == TextWrapping.NoWrap ? shown : Break(start, shown, maxWidth, wrapping);
                var row = MakeRow(start, end, y, lineHeight);
                bool last = Rows.Count + 1 >= maxRows || y + row.Height * 2 > maxHeight + 0.01;
                bool cut = trimming != TextTrimming.None && (row.Width > maxWidth + 0.01 || last && end < _text.TrimEnd().Length && !double.IsInfinity(maxWidth));
                if (cut)
                    row = Trim(start, last ? shown : end, y, maxWidth, lineHeight);
                Rows.Add(row);
                y += row.Height;
                if (last && end < _text.Length)
                {
                    start = -1;
                    break;
                }

                start = end;
                // The space that a line was broken at belongs to neither.
                while (start < shown && _text[start] == ' ')
                    start++;
            }
            while (start < shown);

            if (start < 0)
                break;
            start = newline < 0 ? _text.Length + 1 : newline + 1;
        }
        while (start <= _text.Length);

        Width = Rows.Max(row => row.Width);
        Height = y;
    }

    // The lines of an icon are as heavy as the text beside it.
    private static SKFont MakeFont(TextRun run) => new(run.Family.Find(run.Weight, run.Style), (float)run.Size)
    {
        Subpixel = true,
        Edging = SKFontEdging.Antialias,
        Hinting = SKFontHinting.None,
        Embolden = run.IsIcon && run.Weight.ToOpenTypeWeight() >= 600,
    };

    private List<Part> Cut(int start, int end)
    {
        var parts = new List<Part>();
        double x = 0;
        if (_isPlain)
            Add(start, end, false);
        else
            foreach (var piece in ReadingOrder.Of(_text[start..end], _rightToLeft))
                Add(start + piece.Start, start + piece.Start + piece.Length, piece.RightToLeft);
        return parts;

        void Add(int start, int end, bool rightToLeft)
        {
            int at = rightToLeft ? _text.Length : 0;
            foreach (var run in rightToLeft ? _runs.Reverse() : _runs)
            {
                if (rightToLeft)
                    at -= run.Text.Length;
                int from = Math.Max(start, at), to = Math.Min(end, at + run.Text.Length);
                if (from < to)
                {
                    var line = new TextLine(_text[from..to], MakeFont(run), rightToLeft);
                    parts.Add(new Part(run, from, to - from, line, x, line.Width, rightToLeft));
                    x += line.Width;
                }

                if (!rightToLeft)
                    at += run.Text.Length;
            }
        }
    }

    private double Measure(int start, int end) => Cut(start, end).Sum(part => part.Width);

    private Row MakeRow(int start, int end, double y, double? lineHeight, List<Part>? parts = null)
    {
        parts ??= Cut(start, end);
        // An empty line is as high as the text around it.
        var runs = parts.Count > 0 ? parts.Select(part => part.Run) : [_runs.Count > 0 ? RunAt(start) : new TextRun("", new FontFamily(FontLibrary.DefaultFamily), 12, FontWeights.Normal, FontStyles.Normal, null)];
        double above = 0, below = 0;
        foreach (var run in runs)
        {
            using var font = MakeFont(run);
            above = Math.Max(above, -font.Metrics.Ascent);
            below = Math.Max(below, font.Metrics.Descent + font.Metrics.Leading);
        }

        double height = lineHeight ?? above + below;
        return new Row(parts, start, end, parts.Sum(part => part.Width), height, above + (height - above - below) / 2, y);
    }

    private TextRun RunAt(int index)
    {
        int at = 0;
        foreach (var run in _runs)
            if (index < (at += run.Text.Length))
                return run;
        return _runs[^1];
    }

    private static bool IsWide(char c) => c is >= '\u2E80' and <= '\uD7FF' or >= '\uF900' and <= '\uFAFF' or >= '\uFF00' and <= '\uFFEF';

    private int Break(int start, int end, double maxWidth, TextWrapping wrapping)
    {
        if (Measure(start, end) <= maxWidth + 0.01)
            return end;
        int best = -1;
        for (int i = start + 1; i <= end; i++)
        {
            // Between words, after a dash, and between any two Chinese or Japanese characters.
            bool can = i == end || _text[i] == ' ' && _text[i - 1] != ' ' || _text[i - 1] is '-' or '\u2013' or '\u2014' || IsWide(_text[i]) || IsWide(_text[i - 1]);
            if (!can)
                continue;
            if (Measure(start, i) > maxWidth + 0.01)
            {
                if (best < 0 && wrapping == TextWrapping.WrapWithOverflow)
                    return i;
                break;
            }

            best = i;
        }

        return best > start ? best : Math.Max(Longest(start, end, maxWidth), start + (char.IsSurrogatePair(_text, start) ? 2 : 1));
    }

    private int Longest(int start, int end, double maxWidth)
    {
        int low = start, high = end;
        while (low < high)
        {
            int middle = (low + high + 1) / 2;
            if (Measure(start, middle) <= maxWidth)
                low = middle;
            else
                high = middle - 1;
        }

        return low > start && char.IsHighSurrogate(_text[low - 1]) ? low - 1 : low;
    }

    private Row Trim(int start, int end, double y, double maxWidth, double? lineHeight)
    {
        var dots = RunAt(Math.Max(start, end - 1)) with { Text = "\u2026" };
        var line = new TextLine(dots.Text, MakeFont(dots));
        int cut = Longest(start, end, Math.Max(0, maxWidth - line.Width));
        while (cut > start && _text[cut - 1] == ' ')
            cut--;
        var parts = Cut(start, cut);
        double width = parts.Sum(part => part.Width);
        if (_rightToLeft)
            parts = parts.ConvertAll(part => part with { X = part.X + line.Width });
        parts.Insert(_rightToLeft ? 0 : parts.Count, new Part(dots, cut, 0, line, _rightToLeft ? 0 : width, line.Width, _rightToLeft));
        return MakeRow(start, cut, y, lineHeight, parts);
    }

    private static double Shift(Row row, double width, TextAlignment alignment) => alignment switch
    {
        TextAlignment.Right => width - row.Width,
        TextAlignment.Center => (width - row.Width) / 2,
        _ => 0
    };

    public void Draw(DrawingContext context, Point at, double width, TextAlignment alignment)
    {
        foreach (var row in Rows)
        {
            double x = at.X + Shift(row, width, alignment), y = at.Y + row.Y;
            foreach (var part in row.Parts)
            {
                using var paint = part.Run.Foreground?.ToPaint(new Rect(x + part.X, y, part.Width, row.Height));
                if (paint is null)
                    continue;
                part.Line.Draw(context.Canvas, (float)(x + part.X), (float)(y + row.Baseline), paint, IconDrawing.WindowDetail);
                if (part.Run.Underlined)
                    context.Canvas.DrawRect((float)(x + part.X), (float)(y + row.Baseline + part.Run.Size / 9), (float)part.Width, (float)Math.Max(1, part.Run.Size / 16), paint);
            }
        }
    }

    /// <summary>Where the cursor is drawn before this character.</summary>
    public Rect CaretAt(int index, double width, TextAlignment alignment)
    {
        var row = Rows.FindLast(row => row.Start <= index) ?? Rows[0];
        index = Math.Clamp(index, row.Start, row.End);
        double x = 0;
        // Between two pieces that read different ways it belongs to the one that is typed on, or to the first of the line.
        if (row.Parts.FindLast(part => part.Start < index && index <= part.End) is { Line: not null } before)
            x = PlaceIn(before, index);
        else if (row.Parts.Find(part => part.Start <= index && index <= part.End) is { Line: not null } first)
            x = PlaceIn(first, index);
        return new Rect(Shift(row, width, alignment) + x, row.Y, 0, row.Height);
    }

    /// <summary>Whether the letters at the cursor go to the left.</summary>
    public bool ReadsLeftAt(int index)
    {
        if (_isPlain)
            return false;
        foreach (var row in Rows)
            foreach (var part in row.Parts)
                if (part.Start < index && index <= part.End || index == row.Start && part.Start == index && part.Length > 0)
                    return part.RightToLeft;
        return _rightToLeft;
    }

    /// <summary>How far from the left of the row the space before this letter is.</summary>
    private double PlaceIn(Part part, int index)
    {
        double before = index <= part.Start ? 0 : index >= part.End ? part.Width : new TextLine(_text[part.Start..index], MakeFont(part.Run), part.RightToLeft).Width;
        return part.X + (part.RightToLeft ? part.Width - before : before);
    }

    /// <summary>What a selection covers, a piece for every line.</summary>
    public IEnumerable<Rect> AreasOf(int start, int end, double width, TextAlignment alignment)
    {
        foreach (var row in Rows)
        {
            int from = Math.Max(start, row.Start), to = Math.Min(end, row.End);
            if (from > to || from == to && end <= row.End)
                continue;
            double shift = Shift(row, width, alignment);
            foreach (var part in row.Parts)
                if (Math.Max(from, part.Start) is var first && Math.Min(to, part.End) is var last && first < last)
                {
                    double one = PlaceIn(part, first), other = PlaceIn(part, last);
                    yield return new Rect(shift + Math.Min(one, other), row.Y, Math.Abs(one - other), row.Height);
                }

            // The end of a line that is selected as well is shown a bit wide.
            if (end > row.End)
                yield return new Rect(shift + (_rightToLeft ? -4 : row.Width), row.Y, 4, row.Height);
        }
    }

    public int IndexAt(Point point, double width, TextAlignment alignment)
    {
        var row = Rows.FindLast(row => row.Y <= point.Y) ?? Rows[0];
        double x = point.X - Shift(row, width, alignment);
        if (row.Parts.Count == 0)
            return row.Start;
        var part = row.Parts.Find(part => x < part.X + part.Width) is { Line: not null } found ? found : row.Parts[^1];
        // How far it is from where the part starts to be read.
        double way = Math.Clamp(part.RightToLeft ? part.X + part.Width - x : x - part.X, 0, part.Width);
        int low = part.Start, high = part.End;
        while (low < high)
        {
            int middle = (low + high + 1) / 2;
            if (Way(middle) <= way)
                low = middle;
            else
                high = middle - 1;
        }

        if (low > part.Start && char.IsHighSurrogate(_text[low - 1]))
            low--;
        if (low >= part.End)
            return part.End;
        int next = low + (char.IsSurrogatePair(_text, low) ? 2 : 1);
        return way > (Way(low) + Way(next)) / 2 ? next : low;

        double Way(int index) => Math.Abs(PlaceIn(part, index) - PlaceIn(part, part.Start));
    }

    public TextRun? RunAt(Point point, double width, TextAlignment alignment)
    {
        foreach (var row in Rows)
            foreach (var part in row.Parts)
                if (new Rect(Shift(row, width, alignment) + part.X, row.Y, part.Width, row.Height).Contains(point))
                    return part.Run;
        return null;
    }
}
