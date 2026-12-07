using System.Drawing;
using System.Drawing.Drawing2D;

namespace OddSnap.Capture;

public static partial class SketchRenderer
{
    private static readonly (int dx, int dy, int alpha)[] SoftShadowSteps =
    {
        (5, 5, 14),
        (3, 3, 24),
        (1, 1, 42),
        (0, 0, 58),
    };
    // Shadow pens are black with one of 4 fixed alphas; thickness varies by caller's annotation width.
    // Cache keyed on (alpha, width-quantized) — bounded since thicknesses come from a small set.
    private static readonly Dictionary<long, Pen> _shadowPens = new();

    private static Pen GetShadowPen(int alpha, float width)
    {
        lock (CacheLock)
        {
            long key = ((long)alpha << 32) | (uint)(int)Math.Round(width * 16f);
            if (_shadowPens.TryGetValue(key, out var pen)) return pen;
            TrimCacheIfNeeded(_shadowPens, MaxDynamicGdiCacheEntries);
            pen = new Pen(Color.FromArgb(alpha, 0, 0, 0), width)
            {
                StartCap = LineCap.Round,
                EndCap = LineCap.Round,
                LineJoin = LineJoin.Round
            };
            _shadowPens[key] = pen;
            return pen;
        }
    }

    private static void DrawSoftLineShadow(Graphics g, PointF from, PointF to, float thickness)
    {
        foreach (var step in SoftShadowSteps)
        {
            float w = thickness + (step.dx > 0 ? 1.2f : 0.5f);
            g.DrawLine(GetShadowPen(step.alpha, w),
                from.X + step.dx, from.Y + step.dy,
                to.X + step.dx, to.Y + step.dy);
        }
    }

    private static PointF RotatePoint(PointF point, PointF center, float angle)
    {
        float cos = MathF.Cos(angle), sin = MathF.Sin(angle);
        float dx = point.X - center.X, dy = point.Y - center.Y;
        return new PointF(
            center.X + dx * cos - dy * sin,
            center.Y + dx * sin + dy * cos);
    }

    public static GraphicsPath RoundedRect(RectangleF r, float rad)
    {
        var p = new GraphicsPath();
        float d = rad * 2;
        if (d > r.Width) d = r.Width;
        if (d > r.Height) d = r.Height;
        p.AddArc(r.X, r.Y, d, d, 180, 90);
        p.AddArc(r.Right - d, r.Y, d, d, 270, 90);
        p.AddArc(r.Right - d, r.Bottom - d, d, d, 0, 90);
        p.AddArc(r.X, r.Bottom - d, d, d, 90, 90);
        p.CloseFigure();
        return p;
    }
}
