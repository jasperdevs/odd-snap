using OddSnap.Toolkit;
using SkiaSharp;
using RectangleF = System.Drawing.RectangleF;

namespace System.Windows.Media;

/// <summary>
/// A background that is the glass of the system. The window has a hole there, and the system puts its own glass behind
/// it, in the same shape. Where a window can't have that it is this color.
/// </summary>
internal sealed class GlassBrush(Color color, GlassUse use) : Brush
{
    public GlassUse Use => use;

    /// <summary>What lies on Liquid Glass, so that text can be read whatever is behind it. The glass of sidebars, and older glass, has that itself.</summary>
    public Color Veil => Color.FromArgb((byte)(Desktop.Current.Glass != GlassKind.Liquid ? 0 : use == GlassUse.Sidebar ? 0 : 135), color.R, color.G, color.B);

    internal override SKPaint? ToPaint(Rect area) => new SolidColorBrush(color).ToPaint(area);
}

/// <summary>Finds out where the glass of a window is while the window is drawn.</summary>
internal static class Glass
{
    private static List<GlassArea>? _found;

    /// <summary>Of everything that is being drawn around the element.</summary>
    public static double Opacity { get; set; } = 1;

    public static List<GlassArea> Collect(Action draw)
    {
        var found = _found = [];
        Opacity = 1;
        try
        {
            draw();
        }
        finally
        {
            _found = null;
        }

        return found;
    }

    public static void Draw(SKCanvas canvas, GlassBrush brush, SKRoundRect shape, double radius)
    {
        if (_found is null)
        {
            using var solid = brush.ToPaint(default);
            canvas.DrawRoundRect(shape, solid);
            return;
        }

        var area = canvas.TotalMatrix.MapRect(shape.Rect);
        var bounds = new RectangleF(area.Left, area.Top, area.Width, area.Height);
        // Glass in glass is still one.
        if (_found.Exists(other => RectangleF.Inflate(other.Bounds, 0.5f, 0.5f).Contains(bounds)))
            return;
        using var hole = new SKPaint { BlendMode = SKBlendMode.Clear, IsAntialias = true };
        canvas.DrawRoundRect(shape, hole);
        if (new SolidColorBrush(brush.Veil).ToPaint(default) is { } paint)
        {
            using var veil = paint;
            // The edge stays free, where the glass shines.
            using var veiled = new SKRoundRect(shape);
            veiled.Deflate(1, 1);
            canvas.DrawRoundRect(veiled, veil);
        }

        _found.Add(new GlassArea(bounds, radius * Math.Abs(canvas.TotalMatrix.ScaleX), brush.Use, Opacity));
    }
}
