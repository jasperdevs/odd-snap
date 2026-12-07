using System.Drawing;
using System.Drawing.Drawing2D;

namespace OddSnap.Capture;

/// <summary>Lines and shapes as a person would draw them: not quite straight, and gone over twice.</summary>
public static partial class SketchRenderer
{
    private const int Passes = 2;

    public static void DrawHandLine(Graphics g, PointF from, PointF to, Color color, int seed, bool shadow, float thickness)
    {
        using var path = new GraphicsPath();
        var random = new Random(seed);
        for (int pass = 0; pass < Passes; pass++)
            AddHandLine(path, from, to, random, thickness);
        StrokeHandPath(g, path, color, 2.6f * thickness, shadow);
    }

    public static void DrawHandArrow(Graphics g, PointF from, PointF to, Color color, int seed, bool shadow, float thickness)
    {
        float length = Distance(from, to);
        if (length < 3)
            return;

        using var path = new GraphicsPath();
        var random = new Random(seed);
        for (int pass = 0; pass < Passes; pass++)
            AddHandLine(path, from, to, random, thickness);
        AddHandHead(path, to, (to.X - from.X) / length, (to.Y - from.Y) / length, length, random, thickness);
        StrokeHandPath(g, path, color, 4f * thickness, shadow);
    }

    public static void DrawHandCurvedArrow(Graphics g, List<Point> points, Color color, int seed, bool shadow, float thickness)
    {
        if (points.Count < 2)
            return;
        var simple = SimplifyPoints(points, 2.5f);
        var curve = SmoothCurvePoints(simple, minDistance: 1.2f);
        if (curve.Length < 2)
            return;

        float length = 0;
        for (int i = 1; i < curve.Length; i++)
            length += Distance(curve[i - 1], curve[i]);
        if (length < 3)
            return;

        using var path = new GraphicsPath();
        var random = new Random(seed);
        for (int pass = 0; pass < Passes; pass++)
        {
            // The tip stays where it was put.
            var wobbly = curve.Select((point, i) => i == curve.Length - 1 ? point : Wobble(point, random, 2.6f * thickness)).ToArray();
            path.StartFigure();
            if (wobbly.Length >= 3)
                path.AddCurve(wobbly, 0.5f);
            else
                path.AddLines(wobbly);
        }

        var tip = curve[^1];
        float reach = Math.Max(GetArrowheadSize(length, thickness), 20f * thickness), walked = 0;
        var behind = curve[0];
        for (int i = curve.Length - 1; i > 0; i--)
        {
            walked += Distance(curve[i], curve[i - 1]);
            if (walked < reach)
                continue;
            behind = curve[i - 1];
            break;
        }

        float away = Distance(behind, tip);
        if (away >= 1)
            AddHandHead(path, tip, (tip.X - behind.X) / away, (tip.Y - behind.Y) / away, length, random, thickness);
        StrokeHandPath(g, path, color, 4f * thickness, shadow);
    }

    public static void DrawHandRect(Graphics g, Rectangle rect, Color color, int seed, bool shadow, float thickness, bool filled)
    {
        if (rect.Width < 1 || rect.Height < 1)
            return;

        var random = new Random(seed);
        if (filled)
        {
            using var inside = new GraphicsPath();
            inside.AddRectangle(rect);
            Hatch(g, inside, rect, color, random, thickness);
        }

        using var path = new GraphicsPath();
        PointF[] corners = [new(rect.Left, rect.Top), new(rect.Right, rect.Top), new(rect.Right, rect.Bottom), new(rect.Left, rect.Bottom)];
        for (int pass = 0; pass < Passes; pass++)
        {
            for (int i = 0; i < 4; i++)
                AddHandLine(path, corners[i], corners[(i + 1) % 4], random, thickness);
        }

        StrokeHandPath(g, path, color, 2.6f * thickness, shadow);
    }

    public static void DrawHandCircle(Graphics g, Rectangle rect, Color color, int seed, bool shadow, float thickness, bool filled)
    {
        if (rect.Width < 1 || rect.Height < 1)
            return;

        var random = new Random(seed);
        if (filled)
        {
            using var inside = new GraphicsPath();
            inside.AddEllipse(rect);
            Hatch(g, inside, rect, color, random, thickness);
        }

        float rx = rect.Width / 2f, ry = rect.Height / 2f, cx = rect.X + rx, cy = rect.Y + ry;
        float loose = Math.Min(4.2f * thickness, Math.Min(rx, ry) * 0.14f);
        using var path = new GraphicsPath();
        for (int pass = 0; pass < Passes; pass++)
        {
            // Each round starts somewhere near the top and goes a little past where it began.
            double start = -Math.PI / 2 + (random.NextDouble() - 0.5) * 0.7, past = 0.15 + random.NextDouble() * 0.25;
            float wide = rx + Around(random, loose), high = ry + Around(random, loose);
            const int count = 12;
            var points = new PointF[count + 1];
            for (int i = 0; i <= count; i++)
            {
                double angle = start + (Math.PI * 2 + past) * i / count;
                points[i] = Wobble(new PointF(cx + (float)Math.Cos(angle) * wide, cy + (float)Math.Sin(angle) * high), random, loose * 0.6f);
            }

            path.StartFigure();
            path.AddCurve(points, 0.55f);
        }

        StrokeHandPath(g, path, color, 2.6f * thickness, shadow);
    }

    private static void AddHandHead(GraphicsPath path, PointF tip, float nx, float ny, float length, Random random, float thickness)
    {
        float size = GetArrowheadSize(length, thickness) * 1.15f;
        var back = new PointF(tip.X - nx * size, tip.Y - ny * size);
        foreach (float angle in (float[])[-0.46f, 0.46f])
        {
            var end = RotatePoint(back, tip, angle);
            for (int pass = 0; pass < Passes; pass++)
                AddHandLine(path, tip, end, random, thickness * 0.7f);
        }
    }

    /// <summary>One stroke that bends a little and starts and ends a little off.</summary>
    private static void AddHandLine(GraphicsPath path, PointF from, PointF to, Random random, float thickness)
    {
        float length = Distance(from, to);
        // Long lines wobble less for their length, or they look drunk rather than drawn.
        float calm = length < 200 ? 1f : length > 500 ? 0.4f : 1f - (length - 200) / 500f;
        float off = Math.Min(3.4f * thickness * Math.Max(calm, 0.6f), length / 9f);
        float bow = Math.Min(length / 55f, 7f) * thickness;
        float nx = length < 1 ? 0 : -(to.Y - from.Y) / length, ny = length < 1 ? 0 : (to.X - from.X) / length, bend = Around(random, bow);
        float middle = 0.35f + (float)random.NextDouble() * 0.3f;

        PointF Along(float t) => Wobble(new PointF(from.X + (to.X - from.X) * t + nx * bend, from.Y + (to.Y - from.Y) * t + ny * bend), random, off);
        path.StartFigure();
        path.AddBezier(Wobble(from, random, off * 0.8f), Along(middle), Along(Math.Min(0.9f, middle * 1.7f)), Wobble(to, random, off * 0.8f));
    }

    /// <summary>Fills a shape with slanted strokes.</summary>
    private static void Hatch(Graphics g, GraphicsPath inside, Rectangle rect, Color color, Random random, float thickness)
    {
        float gap = Math.Max(5f, 8f * thickness), reach = rect.Height;
        using var strokes = new GraphicsPath();
        for (float x = rect.Left - reach + gap / 2; x < rect.Right; x += gap)
            AddHandLine(strokes, new PointF(x, rect.Bottom), new PointF(x + reach, rect.Top), random, thickness * 0.6f);

        var state = g.Save();
        g.SetClip(inside, CombineMode.Intersect);
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.DrawPath(GetRoundCapPen(color, 1.7f * thickness), strokes);
        g.Restore(state);
    }

    private static void StrokeHandPath(Graphics g, GraphicsPath path, Color color, float width, bool shadow)
    {
        if (path.PointCount == 0)
            return;

        var state = g.Save();
        g.SmoothingMode = SmoothingMode.AntiAlias;
        if (shadow)
            DrawSoftPathStrokeShadow(g, path, width);
        g.DrawPath(GetRoundCapPen(color, width), path);
        g.Restore(state);
    }

    private static float Around(Random random, float most) => ((float)random.NextDouble() * 2 - 1) * most;

    private static PointF Wobble(PointF point, Random random, float most) => new(point.X + Around(random, most), point.Y + Around(random, most));

    private static float Distance(PointF a, PointF b) => MathF.Sqrt((a.X - b.X) * (a.X - b.X) + (a.Y - b.Y) * (a.Y - b.Y));
}
