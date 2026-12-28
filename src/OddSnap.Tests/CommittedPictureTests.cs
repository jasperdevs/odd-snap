using System.Drawing;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Windows.Forms;
using OddSnap.Capture;
using OddSnap.Helpers;
using OddSnap.Models;
using Xunit;

namespace OddSnap.Tests;

/// <summary>After a change only the part that looks different is drawn again. It must look exactly as if everything was.</summary>
[Collection(nameof(LargeCaptureTests))]
public sealed class CommittedPictureTests
{
    private static RegionOverlayForm Open(Size size) =>
        new(LargeCaptureTests.Picture(size), new Rectangle(Point.Empty, size), CaptureMode.Arrow);

    [Theory]
    [InlineData(1)]
    [InlineData(2)]
    [InlineData(3)]
    public void AnyChangesLookAsIfEverythingWasDrawnAgain(int seed) => LargeCaptureTests.OnWindowThread(() =>
    {
        using var overlay = Open(new(560, 420));
        var edits = new RandomEdits(overlay, seed);
        for (int step = 0; step < 80; step++)
        {
            string what = edits.Step();
            using var all = edits.DrawnAtOnce();
            var difference = RandomEdits.Difference(RandomEdits.Read(all), RandomEdits.Read(edits.Kept()), all.Width);
            Assert.True(difference is null || IsTextOfGdi(edits, all), $"step {step}, {what}: {difference}");
        }
    });

    /// <summary>GDI+ now and then draws a few pixels of the same text differently, depending on which text it drew before.</summary>
    private static bool IsTextOfGdi(RandomEdits edits, Bitmap all)
    {
        int[] expected = RandomEdits.Read(all), actual = RandomEdits.Read(edits.Kept());
        var different = Enumerable.Range(0, expected.Length).Where(i => expected[i] != actual[i]).Select(i => new Point(i % all.Width, i / all.Width)).ToArray();
        var texts = edits.Drawings.OfType<TextAnnotation>().Select(text => (Rectangle)edits.Call("GetPaintBounds", text)!).ToArray();
        return different.Length <= 20 && different.All(pixel => texts.Any(text => text.Contains(pixel)));
    }

    [Theory]
    [InlineData(1)]
    [InlineData(2)]
    public void TheWindowIsRepaintedWhereverItLooksDifferent(int seed) => LargeCaptureTests.OnWindowThread(() =>
    {
        var size = new Size(560, 420);
        using var overlay = Open(size);
        _ = overlay.Handle;
        overlay.Size = size;
        var edits = new RandomEdits(overlay, seed);
        // Otherwise it looks where the real mouse is.
        edits.Set("_lastCursorPos", new Point(5, 5));
        using var window = new GdiScreenReader(size);
        using var fresh = new GdiScreenReader(size);
        using var shown = new Bitmap(size.Width, size.Height);
        using var expected = new Bitmap(size.Width, size.Height);
        var repaint = overlay.ClientRectangle;
        overlay.Invalidated += (_, e) => repaint = repaint.IsEmpty ? e.InvalidRect : Rectangle.Union(repaint, e.InvalidRect);
        for (int step = 0; step < 60; step++)
        {
            string what = edits.Step();
            Paint(edits, window, Rectangle.Intersect(repaint, overlay.ClientRectangle));
            repaint = Rectangle.Empty;
            Paint(edits, fresh, overlay.ClientRectangle);
            window.CopyTo(shown);
            fresh.CopyTo(expected);
            var difference = RandomEdits.Difference(RandomEdits.Read(expected), RandomEdits.Read(shown), size.Width);
            Assert.True(difference is null, $"step {step}, {what}: {difference}");
        }
    });

    [Theory]
    [InlineData("Undo")]
    [InlineData("Redo")]
    public void NothingStaysDarkWhenASpotlightIsGivenUp(string how) => LargeCaptureTests.OnWindowThread(() =>
    {
        var size = new Size(560, 420);
        using var overlay = Open(size);
        _ = overlay.Handle;
        overlay.Size = size;
        var edits = new RandomEdits(overlay, 1);
        edits.Call("AddAnnotation", new ArrowAnnotation(new(40, 40), new(120, 90), Color.Red));
        if (how == "Redo")
            edits.Call("Undo");
        edits.Set("_lastCursorPos", new Point(300, 250));
        edits.Set("_mode", CaptureMode.Spotlight);
        edits.Set("_blurStart", new Point(200, 150));
        edits.Set("_isBlurring", true);

        using var window = new GdiScreenReader(size);
        using var fresh = new GdiScreenReader(size);
        using var shown = new Bitmap(size.Width, size.Height);
        using var expected = new Bitmap(size.Width, size.Height);
        Paint(edits, window, overlay.ClientRectangle);
        window.CopyTo(shown);
        var dark = shown.GetPixel(500, 380);
        var repaint = Rectangle.Empty;
        overlay.Invalidated += (_, e) => repaint = repaint.IsEmpty ? e.InvalidRect : Rectangle.Union(repaint, e.InvalidRect);
        edits.Call(how);
        Paint(edits, window, Rectangle.Intersect(repaint, overlay.ClientRectangle));
        Paint(edits, fresh, overlay.ClientRectangle);
        window.CopyTo(shown);
        fresh.CopyTo(expected);
        Assert.NotEqual(dark, expected.GetPixel(500, 380));
        Assert.Null(RandomEdits.Difference(RandomEdits.Read(expected), RandomEdits.Read(shown), size.Width));
    });

    [Fact]
    public void ALabelHasOneSizeOnAMonitorWithAnotherScale() => LargeCaptureTests.OnWindowThread(() =>
    {
        double before = UiChrome.DpiScale;
        try
        {
            UiChrome.SetDpiScale(1);
            using var overlay = Open(new(560, 420));
            var edits = new RandomEdits(overlay, 1);
            edits.Call("AddAnnotation", new RulerAnnotation(new(100, 200), new(400, 200)));
            edits.Kept();
            UiChrome.SetDpiScale(1.5);
            edits.Call("AddAnnotation", new BlackoutRect(new(250, 190, 8, 8)));
            using var all = edits.DrawnAtOnce();
            Assert.Null(RandomEdits.Difference(RandomEdits.Read(all), RandomEdits.Read(edits.Kept()), all.Width));
        }
        finally
        {
            UiChrome.SetDpiScale(before);
        }
    });

    private static void Paint(RandomEdits edits, GdiScreenReader to, Rectangle part)
    {
        if (part.IsEmpty)
            return;
        using var g = Graphics.FromHdc(to.Dc);
        g.SetClip(part);
        using var e = new PaintEventArgs(g, part);
        edits.Call("OnPaint", e);
    }

    [Fact]
    public void ASmallChangeDrawsAndRepaintsLittle() => LargeCaptureTests.OnWindowThread(() =>
    {
        var size = new Size(1920, 1080);
        using var overlay = Open(size);
        _ = overlay.Handle;
        var edits = new RandomEdits(overlay, 1);
        edits.Call("AddAnnotation", new ArrowAnnotation(new(1500, 800), new(1700, 900), Color.Red));
        var kept = edits.Kept();
        long repainted = 0;
        overlay.Invalidated += (_, e) => repainted += (long)e.InvalidRect.Width * e.InvalidRect.Height;

        void Little(Action change)
        {
            repainted = 0;
            change();
            var stale = (Rectangle)typeof(RegionOverlayForm).GetField("_committedStale", BindingFlags.Instance | BindingFlags.NonPublic)!.GetValue(overlay)!;
            Assert.InRange((long)stale.Width * stale.Height, 1, 100_000);
            Assert.InRange(repainted, 1, 400_000);
            Assert.Same(kept, edits.Kept());
        }

        Little(() => edits.Call("AddAnnotation", new RectShapeAnnotation(new(300, 300, 150, 100), Color.Red)));
        Little(() => edits.Call("ReplaceSelectedDrawing", edits.Call("MoveAnnotation", edits.Drawings[1], 1, 0), "nudge"));
        Little(() => edits.Call("Undo"));
        Little(() => edits.Call("Redo"));
        edits.Call("Pick", 1);
        Little(() => edits.Call("BeginChange", new Point(300, 300)));
        edits.Set("_isSelectDragging", true);
        Little(() => edits.Call("EndChangingDrawing"));
        Little(() => edits.Call("DeleteSelectedDrawing"));
    });

    [Fact]
    public void AWholeSelectionOutlivesTheOverlay() => LargeCaptureTests.OnWindowThread(() =>
    {
        var size = new Size(640, 480);
        Bitmap selected;
        int[] expected;
        using (var overlay = Open(size))
        {
            var edits = new RandomEdits(overlay, 1);
            edits.Call("AddAnnotation", new RectShapeAnnotation(new(100, 100, 200, 100), Color.Red));
            using var all = edits.DrawnAtOnce();
            expected = RandomEdits.Read(all);
            selected = overlay.RenderSelection(new Rectangle(Point.Empty, size));
            Assert.Equal(all.PixelFormat, selected.PixelFormat);
            // Clone would share the memory of the kept picture, which goes on changing and is then freed.
            edits.Call("AddAnnotation", new EraserFill(new(0, 0, 640, 480), Color.Lime));
            edits.Kept();
        }

        using (selected)
            Assert.Null(RandomEdits.Difference(expected, RandomEdits.Read(selected), size.Width));
    });

    [Fact]
    public void ManyChangesKeepNoGdiObjects() => LargeCaptureTests.OnWindowThread(() =>
    {
        using var overlay = Open(new(400, 300));
        var edits = new RandomEdits(overlay, 7);
        for (int i = 0; i < 100; i++)
            Change();
        int before = GetGuiResources(GetCurrentProcess(), 0);
        for (int i = 0; i < 1000; i++)
            Change();
        Assert.InRange(GetGuiResources(GetCurrentProcess(), 0) - before, -1000, 20);

        void Change()
        {
            edits.Call("AddAnnotation", new ArrowAnnotation(new(40, 40), new(200, 150), Color.Red));
            edits.Kept();
            edits.Call("Undo");
            edits.Kept();
        }
    });

    [DllImport("user32.dll")]
    private static extern int GetGuiResources(IntPtr process, int kind);

    [DllImport("kernel32.dll")]
    private static extern IntPtr GetCurrentProcess();
}
