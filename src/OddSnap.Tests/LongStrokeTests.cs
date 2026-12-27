using System.Drawing;
using System.Drawing.Imaging;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Windows.Forms;
using OddSnap.Capture;
using OddSnap.Models;
using Xunit;

namespace OddSnap.Tests;

/// <summary>While drawing, only what changed is painted again. It must look as if everything was.</summary>
[Collection(nameof(LargeCaptureTests))]
public sealed class LongStrokeTests
{
    private static readonly Size Screen = new(900, 600);

    [Theory]
    [InlineData(false, 255, 1f, true)]
    [InlineData(true, 255, 0.5f, true)]
    [InlineData(false, 92, 2f, false)] // see-through: where pieces meet or cross it may not get darker
    [InlineData(true, 92, 2f, true)]
    public void EveryMoveLooksLikeAFullRepaint(bool preservePoints, int alpha, float weight, bool shadow) => LargeCaptureTests.OnWindowThread(() =>
    {
        var points = Loops(260);
        points.InsertRange(100, Enumerable.Repeat(points[100], 5));
        using var overlay = Drawing(points[0], preservePoints, Color.FromArgb(alpha, 200, 30, 60), weight, shadow);
        using var live = new Bitmap(Screen.Width, Screen.Height);
        using var full = new Bitmap(Screen.Width, Screen.Height);
        var dirty = Rectangle.Empty;
        overlay.Invalidated += (_, e) => dirty = dirty.IsEmpty ? e.InvalidRect : Rectangle.Union(dirty, e.InvalidRect);
        Paint(overlay, live, new(Point.Empty, Screen));

        for (int i = 1; i <= points.Count; i++)
        {
            if (i < points.Count)
                Call(overlay, "OnMouseMove", new MouseEventArgs(MouseButtons.Left, 0, points[i].X, points[i].Y, 0));
            else
                Call(overlay, "CancelActivePointerInteraction");
            // Several moves often share one paint.
            if (i % 3 == 0 && i < points.Count - 1)
                continue;
            Paint(overlay, live, dirty);
            dirty = Rectangle.Empty;
            Paint(overlay, full, new(Point.Empty, Screen));
            LooksTheSame(full, live, $"after move {i}");
        }
        Assert.Equal(Read(full), Read(live)); // cancelled: nothing of it is left
    });

    [Theory]
    [InlineData(false)]
    [InlineData(true)]
    public void AMoveCostsTheSameHoweverLongTheStrokeIs(bool preservePoints) => LargeCaptureTests.OnWindowThread(() =>
    {
        // Writing, line after line.
        var points = Enumerable.Range(0, 1200).Select(i => new Point(
            (int)(60 + i % 300 * 2.5 + 15 * Math.Cos(i * 0.3)), (int)(80 + i / 300 * 130 + 30 * Math.Sin(i * 0.3)))).ToList();
        using var overlay = Drawing(points[0], preservePoints, Color.Red, 1f, shadow: true);
        var areas = new List<long>();
        overlay.Invalidated += (_, e) => areas.Add((long)e.InvalidRect.Width * e.InvalidRect.Height);
        foreach (var point in points.Skip(1))
            Call(overlay, "OnMouseMove", new MouseEventArgs(MouseButtons.Left, 0, point.X, point.Y, 0));

        long usual = areas.TakeLast(300).Order().ElementAt(150);
        Assert.InRange(usual, 1, Screen.Width * Screen.Height / 20);
    });

    [Fact]
    public void APartOfAStrokeIsTheSameAsCutFromAllOfIt()
    {
        // Fast zigzags with very short pieces at the turns: a long line may not start elsewhere when what is before it is left out.
        var random = new Random(4);
        var points = new List<Point>();
        for (int i = 0; i < 60; i++)
            for (int j = 0; j < 4; j++)
                points.Add(new(30 + i * 14 + random.Next(3), (i % 2 == 0 ? 40 : 560) + random.Next(3)));

        using var all = new Bitmap(Screen.Width, Screen.Height);
        using var part = new Bitmap(Screen.Width, Screen.Height);
        foreach (bool preservePoints in new[] { false, true })
        {
            Draw(all, new(Point.Empty, Screen), preservePoints);
            for (int x = 20; x < 800; x += 60)
            {
                var clip = new Rectangle(x, 200, 70, 90);
                Draw(part, clip, preservePoints);
                using var expected = all.Clone(clip, PixelFormat.Format32bppArgb);
                using var actual = part.Clone(clip, PixelFormat.Format32bppArgb);
                LooksTheSame(expected, actual, $"at {clip}");
            }
        }

        void Draw(Bitmap bitmap, Rectangle clip, bool preservePoints)
        {
            using var g = Graphics.FromImage(bitmap);
            g.SetClip(clip);
            g.Clear(Color.White);
            SketchRenderer.DrawFreehandStroke(g, points, Color.Red, 3, strokeShadow: true, preservePoints);
        }
    }

    /// <summary>
    /// GDI+ itself can round a few pixels differently where a line crosses itself, depending on how it goes on far away.
    /// </summary>
    private static void LooksTheSame(Bitmap expected, Bitmap actual, string when)
    {
        int[] a = Read(expected), b = Read(actual);
        int different = 0, largest = 0;
        for (int i = 0; i < a.Length; i++)
        {
            if (a[i] == b[i])
                continue;
            different++;
            for (int shift = 0; shift < 32; shift += 8)
                largest = Math.Max(largest, Math.Abs((a[i] >> shift & 255) - (b[i] >> shift & 255)));
        }
        Assert.True(different <= 12 && largest <= 8, $"{different} pixels differ by up to {largest} {when}.");
    }

    /// <summary>Large loops that cross each other, as a mouse sends them.</summary>
    private static List<Point> Loops(int count)
    {
        var random = new Random(1);
        return Enumerable.Range(0, count).Select(i => i * 0.045).Select(t => new Point(
            (int)(450 + 340 * Math.Sin(1.3 * t)) + random.Next(2),
            (int)(300 + 220 * Math.Sin(1.9 * t)) + random.Next(2))).ToList();
    }

    private static RegionOverlayForm Drawing(Point start, bool preservePoints, Color color, float weight, bool shadow)
    {
        var picture = new Bitmap(Screen.Width, Screen.Height);
        using (var g = Graphics.FromImage(picture))
            g.Clear(Color.SteelBlue);
        var overlay = new RegionOverlayForm(picture, new Rectangle(Point.Empty, Screen)) { AnnotationStrokeShadow = shadow };
        _ = overlay.Handle;
        Set("_mode", CaptureMode.Draw);
        Set("_isSelecting", true);
        Set("_preserveStrokePoints", preservePoints);
        Set("_currentStroke", new List<Point> { start });
        Set("_lastCursorPos", start);
        Set("_toolColor", color);
        Set("_lineWeight", weight);
        return overlay;

        void Set(string field, object value) =>
            typeof(RegionOverlayForm).GetField(field, BindingFlags.Instance | BindingFlags.NonPublic)!.SetValue(overlay, value);
    }

    private static void Call(RegionOverlayForm overlay, string method, params object[] arguments) =>
        typeof(RegionOverlayForm).GetMethod(method, BindingFlags.Instance | BindingFlags.NonPublic)!.Invoke(overlay, arguments);

    private static void Paint(RegionOverlayForm overlay, Bitmap bitmap, Rectangle clip)
    {
        clip.Intersect(new Rectangle(Point.Empty, Screen));
        if (clip.IsEmpty)
            return;
        using var g = Graphics.FromImage(bitmap);
        g.SetClip(clip);
        using var e = new PaintEventArgs(g, clip);
        Call(overlay, "OnPaint", e);
    }

    private static int[] Read(Bitmap bitmap)
    {
        var pixels = new int[bitmap.Width * bitmap.Height];
        var data = bitmap.LockBits(new Rectangle(Point.Empty, bitmap.Size), ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
        Marshal.Copy(data.Scan0, pixels, 0, pixels.Length);
        bitmap.UnlockBits(data);
        return pixels;
    }
}
