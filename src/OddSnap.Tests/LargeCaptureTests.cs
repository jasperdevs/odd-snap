using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using OddSnap.Capture;
using OddSnap.Helpers;
using OddSnap.Models;
using Xunit;
using Brushes = System.Drawing.Brushes;
using Color = System.Drawing.Color;
using LinearGradientBrush = System.Drawing.Drawing2D.LinearGradientBrush;
using PixelFormat = System.Drawing.Imaging.PixelFormat;

namespace OddSnap.Tests;

// Drawing uses shared pens and brushes, which other tests may be using at the same moment.
[CollectionDefinition(nameof(LargeCaptureTests), DisableParallelization = true)]
public sealed class DrawsAlone;

/// <summary>With several large monitors less is copied, but the pictures must stay exactly the same.</summary>
[Collection(nameof(LargeCaptureTests))]
public sealed class LargeCaptureTests
{
    // Just above the size up to which the whole picture is kept with its drawings.
    private static readonly Size Large = new(4200, 2900);
    private static readonly Rectangle Selection = new(1003, 777, 641, 487);

    public static TheoryData<string> Drawings => new(Kinds().Keys.Append("everything"));

    private static Dictionary<string, Annotation[]> Kinds()
    {
        var turned = new Rectangle(1180, 900, 200, 120);
        List<Point> points = [new(980, 800), new(1100, 1010), new(1333, 921), new(1700, 1300)];
        return new()
        {
            ["stroke"] = [new DrawStroke(points, Color.Red), new DrawStroke(points, Color.Blue) { PreservePoints = true, Weight = 0.4f }],
            ["blur"] = [new BlurRect(new(990, 760, 300, 200)), new BlurRect(new(1200, 900, 301, 207))],
            ["blackout"] = [new BlackoutRect(new(1500, 1100, 300, 300)), new BlurRect(new(1400, 1000, 200, 200))],
            ["spotlight"] = [new SpotlightAnnotation(new(900, 700, 300, 300)), new SpotlightAnnotation(new(1300, 1000, 111, 99))],
            ["overlapping spotlights"] = [new SpotlightAnnotation(new(900, 700, 300, 300)), new SpotlightAnnotation(new(1100, 900, 311, 99))],
            ["image"] = [new ImageAnnotation(turned, Picture(new(64, 48)), 0.7f), new ImageAnnotation(new(1600, 1200, 90, 90), Picture(new(200, 200))) { Rotation = 20 }],
            ["arrow"] = [new ArrowAnnotation(new(950, 700), new(1300, 1000), Color.Lime), new ArrowAnnotation(new(1500, 800), new(1200, 1100), Color.Red) { HandDrawn = true, Seed = 5 }],
            ["curved arrow"] = [new CurvedArrowAnnotation(points, Color.Orange), new CurvedArrowAnnotation(points, Color.Cyan) { HandDrawn = true, Seed = 9 }],
            ["highlight"] = [new HighlightAnnotation(new(990, 850, 300, 40), Color.Yellow), new HighlightAnnotation(new(1200, 860, 300, 60), Color.Yellow), new HighlightAnnotation(turned, Color.Lime) { Rotation = 10 }],
            ["step"] = [new StepNumberAnnotation(new(1010, 790), 1, Color.Red), new StepNumberAnnotation(new(1301, 1003), 12, Color.Blue) { Scale = 1.7f }],
            ["eraser"] = [new EraserFill(new(1600, 800, 100, 100), Color.Beige)],
            ["text"] = [new TextAnnotation(new(1100, 850), "Hello, World 123", 24, Color.Red, true, false, true, true, false, "Segoe UI"),
                new TextAnnotation(new(1201, 1003), "Two\nlines", 17.5f, Color.White, false, true, false, false, true, "Segoe UI"),
                new TextAnnotation(new(1301, 1103), "Turned", 21, Color.Black, false, false, false, false, false, "Arial") { Rotation = 33 }],
            ["magnifier"] = [new MagnifierAnnotation(new(1200, 900), new(1500, 800, 40, 40)), new MagnifierAnnotation(new(1600, 1200), new(10, 10, 40, 40)), new BlackoutRect(new(1510, 810, 10, 10))],
            ["emoji"] = [new EmojiAnnotation(new(1250, 950), "😀", 48)],
            ["line"] = [new LineAnnotation(new(900, 700), new(1700, 1301), Color.Red), new LineAnnotation(new(1000, 1200), new(1700, 900), Color.Blue) { HandDrawn = true, Seed = 3 }],
            ["ruler"] = [new RulerAnnotation(new(1100, 850), new(1500, 1120))],
            ["shapes"] = [new RectShapeAnnotation(turned, Color.Red), new RectShapeAnnotation(new(950, 750, 200, 99), Color.Blue, true) { HandDrawn = true, Seed = 4 }, new RectShapeAnnotation(turned, Color.Green) { Rotation = 45 }],
            ["circles"] = [new CircleShapeAnnotation(turned, Color.Red), new CircleShapeAnnotation(new(1500, 1100, 300, 199), Color.Blue, true) { HandDrawn = true, Seed = 4 }],
        };
    }

    [Theory]
    [MemberData(nameof(Drawings))]
    public void ThePartDrawnAloneIsTheSameAsCutFromEverything(string kind) => OnWindowThread(() =>
    {
        using var overlay = new RegionOverlayForm(Picture(Large), new Rectangle(Point.Empty, Large));
        var drawings = (List<Annotation>)typeof(RegionOverlayForm).GetField("_drawings", BindingFlags.Instance | BindingFlags.NonPublic)!.GetValue(overlay)!;
        var kinds = Kinds();
        drawings.AddRange(kind == "everything" ? kinds.Values.SelectMany(drawing => drawing) : kinds[kind]);

        using var everything = overlay.RenderAnnotatedBitmap();
        foreach (var selection in new[] { Selection, new Rectangle(-20, -10, 1200, 900), new Rectangle(1400, 1000, 9000, 9000) })
        {
            using var expected = ScreenCapture.CropRegion(everything, selection);
            using var part = overlay.RenderSelection(selection);
            Assert.Equal((expected.Size, expected.PixelFormat), (part.Size, part.PixelFormat));
            Same(expected, part, $"{kind} {selection}");
        }
    });

    [Fact]
    public void AnAreaOutsideOfThePictureStaysHarmless() => OnWindowThread(() =>
    {
        using var overlay = new RegionOverlayForm(Picture(Large), new Rectangle(Point.Empty, Large));
        var drawings = (List<Annotation>)typeof(RegionOverlayForm).GetField("_drawings", BindingFlags.Instance | BindingFlags.NonPublic)!.GetValue(overlay)!;
        drawings.Add(new EraserFill(new(0, 0, 10, 10), Color.Red));
        using var part = overlay.RenderSelection(new Rectangle(5000, 10, 20, 20));
        Assert.Equal(new Size(1, 1), part.Size);
    });

    [Fact]
    public void TheBackgroundLooksTheSameAsWhenGdiPlusDrewIt()
    {
        var size = new Size(700, 500);
        var part = new Rectangle(33, 41, 555, 333);
        using var picture = Picture(size);
        using var before = new GdiScreenReader(size);
        using var after = new GdiScreenReader(size);
        using (var g = Graphics.FromHdc(before.Dc))
            g.DrawImage(picture, part, part, GraphicsUnit.Pixel);
        using (var source = new GdiBlitSource())
        using (var g = Graphics.FromHdc(after.Dc))
            source.Blit(g, picture, part);
        using var expected = new Bitmap(size.Width, size.Height);
        using var actual = new Bitmap(size.Width, size.Height);
        before.CopyTo(expected);
        after.CopyTo(actual);
        Same(expected, actual, "background");
    }

    [Fact]
    public void AnOverlayThatWasNeverPaintedFreesTheScreensMemory() => OnWindowThread(() =>
    {
        using var picture = Picture(new(64, 48));
        var reader = new GdiScreenReader(picture.Size);
        GdiScreenReader.KeepWith(picture, reader);
        new RegionOverlayForm(picture, new Rectangle(Point.Empty, picture.Size)).Dispose();
        Assert.Equal(IntPtr.Zero, reader.Dc);
    });

    [Theory]
    [InlineData(3840, 2160, 1920, 1080)]
    [InlineData(7680, 2160, 1920, 540)]
    [InlineData(1900, 1000, 1900, 1000)]
    [InlineData(1001, 9000, 126, 1125)] // a long page: 8 rows become one
    public void OnlyMuchLargerPicturesAreReducedForTheToast(int width, int height, int shownWidth, int shownHeight)
    {
        using var picture = Picture(new(width, height));
        var reduced = BitmapPerf.ToReducedBitmapSource(picture, new Size(996, 660));
        Assert.Equal((shownWidth, shownHeight), (reduced.PixelWidth, reduced.PixelHeight));
    }

    [Fact]
    public void ReducingKeepsColorsAndSeeThroughParts()
    {
        using var picture = new Bitmap(32, 16, PixelFormat.Format32bppArgb);
        for (int y = 0; y < 16; y++)
            for (int x = 0; x < 32; x++)
                picture.SetPixel(x, y, x < 16 ? Color.FromArgb(255, 200, 100, 50) : x < 24 ? Color.FromArgb(0, 0, 255, 0) : Color.FromArgb(x % 2 * 255, x % 2 * 255, 0, 255 - x % 2 * 255));
        var reduced = BitmapPerf.ToReducedBitmapSource(picture, new Size(4, 2));
        var pixels = new byte[4 * 2 * 4];
        reduced.CopyPixels(pixels, 16, 0);
        Assert.Equal(new byte[] { 50, 100, 200, 255, 50, 100, 200, 255, 0, 0, 0, 0, 0, 0, 255, 128 }, pixels[..16]);
    }

    [Fact]
    public void TheToastShowsTheSamePicture() => OnWindowThread(() =>
    {
        using var picture = Picture(new(3840, 2160));
        var full = Show(BitmapPerf.ToBitmapSource(picture));
        var reduced = Show(BitmapPerf.ToReducedBitmapSource(picture, new Size(996, 660)));
        int largest = full.Zip(reduced, (a, b) => Math.Abs(a - b)).Max();
        double average = full.Zip(reduced, (a, b) => Math.Abs(a - b)).Average();
        Assert.True(largest <= 24 && average < 1, $"largest {largest}, average {average}");
    });

    private static byte[] Show(BitmapSource source)
    {
        var image = new System.Windows.Controls.Image { Source = source, Stretch = Stretch.Uniform };
        RenderOptions.SetBitmapScalingMode(image, BitmapScalingMode.HighQuality);
        var area = new System.Windows.Rect(0, 0, 332, 187);
        image.Measure(area.Size);
        image.Arrange(area);
        var shown = new RenderTargetBitmap(332, 187, 96, 96, PixelFormats.Pbgra32);
        shown.Render(image);
        var pixels = new byte[332 * 187 * 4];
        shown.CopyPixels(pixels, 332 * 4, 0);
        return pixels;
    }

    /// <summary>Something like a screen: areas, thin lines and text.</summary>
    internal static Bitmap Picture(Size size)
    {
        var picture = new Bitmap(size.Width, size.Height, PixelFormat.Format32bppArgb);
        using var g = Graphics.FromImage(picture);
        using var back = new LinearGradientBrush(new Rectangle(Point.Empty, size), Color.SteelBlue, Color.Bisque, 30f);
        using var font = new Font("Segoe UI", 14);
        g.FillRectangle(back, new Rectangle(Point.Empty, size));
        for (int y = 20; y < size.Height; y += 97)
            for (int x = 10; x < size.Width; x += 211)
            {
                g.FillRectangle(Brushes.White, x, y, 150, 60);
                g.DrawRectangle(Pens.DarkRed, x, y, 150, 60);
                g.DrawString($"{x}, {y}", font, Brushes.Black, x + 5, y + 10);
            }
        return picture;
    }

    private static void Same(Bitmap expected, Bitmap actual, string what)
    {
        int[] a = Read(expected), b = Read(actual);
        int different = 0, first = -1, largest = 0;
        for (int i = 0; i < a.Length; i++)
        {
            if (a[i] == b[i])
                continue;
            if (different++ == 0)
                first = i;
            for (int shift = 0; shift < 32; shift += 8)
                largest = Math.Max(largest, Math.Abs((a[i] >> shift & 255) - (b[i] >> shift & 255)));
        }
        Assert.True(different == 0, $"{what}: {different} pixels differ by up to {largest}, first at {first % expected.Width}, {first / expected.Width}");
    }

    private static int[] Read(Bitmap bitmap)
    {
        var pixels = new int[bitmap.Width * bitmap.Height];
        var data = bitmap.LockBits(new Rectangle(Point.Empty, bitmap.Size), ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
        Marshal.Copy(data.Scan0, pixels, 0, pixels.Length);
        bitmap.UnlockBits(data);
        return pixels;
    }

    /// <summary>Nothing a form does there can show up on the screen of whoever runs the tests.</summary>
    internal static void OnWindowThread(Action action)
    {
        _ = System.IO.Packaging.PackUriHelper.UriSchemePack;
        Exception? error = null;
        NativeStart start = _ =>
        {
            try
            {
                var desktop = CreateDesktop($"OddSnapTests{Environment.ProcessId}-{Interlocked.Increment(ref _desktops)}", IntPtr.Zero, IntPtr.Zero, 0, 0x10000000, IntPtr.Zero);
                Assert.True(desktop != IntPtr.Zero && SetThreadDesktop(desktop), $"No hidden desktop: {Marshal.GetLastPInvokeError()}");
                Assert.True(Thread.CurrentThread.TrySetApartmentState(ApartmentState.STA));
                action();
            }
            catch (Exception ex) { error = ex; }
            return 0;
        };
        // Not a .NET thread: those that can have windows start with a hidden one already, and then can't change desktops.
        var thread = CreateThread(IntPtr.Zero, 0, Marshal.GetFunctionPointerForDelegate(start), IntPtr.Zero, 0, IntPtr.Zero);
        Assert.NotEqual(IntPtr.Zero, thread);
        WaitForSingleObject(thread, uint.MaxValue);
        CloseHandle(thread);
        GC.KeepAlive(start);
        Assert.True(error is null, error?.ToString());
    }

    private static int _desktops;

    private delegate uint NativeStart(IntPtr parameter);

    [DllImport("user32.dll", EntryPoint = "CreateDesktopW", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern IntPtr CreateDesktop(string name, IntPtr device, IntPtr mode, uint flags, uint access, IntPtr security);

    [DllImport("user32.dll", SetLastError = true)]
    private static extern bool SetThreadDesktop(IntPtr desktop);

    [DllImport("kernel32.dll")]
    private static extern IntPtr CreateThread(IntPtr security, nint stack, IntPtr start, IntPtr parameter, uint flags, IntPtr id);

    [DllImport("kernel32.dll")]
    private static extern uint WaitForSingleObject(IntPtr handle, uint milliseconds);

    [DllImport("kernel32.dll")]
    private static extern bool CloseHandle(IntPtr handle);
}
