using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Windows.Media;
using DrawingColor = System.Drawing.Color;
using DrawingPixelFormat = System.Drawing.Imaging.PixelFormat;

namespace OddSnap.Helpers;

public static partial class StreamlineIcons
{
    // How WPF smooths an outline: eight by eight points in every pixel, on curves cut into lines this close to them.
    private const int PointsPerPixel = 8;
    private const double CurveTolerance = 0.25;

    /// <summary>
    /// Draws an icon like WPF would, without WPF. The first picture WPF draws starts all of its drawing, which took
    /// longer than everything else before the first capture, and 20 MB from then on.
    /// </summary>
    static partial void DrawWithoutWpf(string id, DrawingColor color, int size, bool active, ref Bitmap? drawn)
    {
        if (GetOutline(id, active) is not { } geometry)
            return;

        int detail = size * PointsPerPixel;
        var flat = geometry.GetFlattenedPathGeometry(CurveTolerance * ViewBoxSize / size, ToleranceType.Absolute);
        using var outline = new GraphicsPath(flat.FillRule == FillRule.EvenOdd ? FillMode.Alternate : FillMode.Winding);
        foreach (var figure in flat.Figures)
        {
            var points = new List<PointF> { ToPoint(figure.StartPoint) };
            foreach (var segment in figure.Segments)
            {
                if (segment is PolyLineSegment lines)
                    points.AddRange(lines.Points.Select(ToPoint));
                else if (segment is LineSegment line)
                    points.Add(ToPoint(line.Point));
            }
            if (points.Count > 2)
                outline.AddPolygon(points.ToArray());
        }

        using var large = new Bitmap(detail, detail, DrawingPixelFormat.Format32bppPArgb);
        using (var graphics = Graphics.FromImage(large))
            graphics.FillPath(System.Drawing.Brushes.White, outline);

        var icon = new Bitmap(size, size, DrawingPixelFormat.Format32bppPArgb);
        var from = large.LockBits(new Rectangle(0, 0, detail, detail), ImageLockMode.ReadOnly, DrawingPixelFormat.Format32bppPArgb);
        var to = icon.LockBits(new Rectangle(0, 0, size, size), ImageLockMode.WriteOnly, DrawingPixelFormat.Format32bppPArgb);
        unsafe
        {
            for (int y = 0; y < size; y++)
            {
                var row = (uint*)(to.Scan0 + y * to.Stride);
                for (int x = 0; x < size; x++)
                {
                    int inside = 0;
                    for (int line = 0; line < PointsPerPixel; line++)
                    {
                        var point = (uint*)(from.Scan0 + (y * PointsPerPixel + line) * from.Stride) + x * PointsPerPixel;
                        for (int i = 0; i < PointsPerPixel; i++)
                            inside += (int)(point[i] >> 31);
                    }

                    int alpha = Part(color.A, inside, PointsPerPixel * PointsPerPixel);
                    row[x] = (uint)(alpha << 24 | Part(color.R, alpha, 255) << 16 | Part(color.G, alpha, 255) << 8 | Part(color.B, alpha, 255));
                }
            }
        }
        large.UnlockBits(from);
        icon.UnlockBits(to);
        drawn = icon;

        PointF ToPoint(System.Windows.Point point) => new((float)point.X * detail / ViewBoxSize, (float)point.Y * detail / ViewBoxSize);
        static int Part(int value, int part, int whole) => (value * part + whole / 2) / whole;
    }
}
