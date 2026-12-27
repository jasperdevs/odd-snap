using System.Drawing;
using System.Reflection;
using System.Windows.Forms;
using Avalonia.Headless;
using Avalonia.Input;
using OddSnap.Capture;
using OddSnap.Models;
using Xunit;

namespace OddSnap.Desktop.Tests;

/// <summary>The overlay that a capture opens and the editor, used with the mouse and the keyboard.</summary>
public class CaptureTests
{
    private static Bitmap Screen()
    {
        var picture = new Bitmap(1920, 1080);
        using var graphics = Graphics.FromImage(picture);
        graphics.Clear(Color.SteelBlue);
        using var yellow = new SolidBrush(Color.Gold);
        graphics.FillEllipse(yellow, 800, 400, 300, 300);
        return picture;
    }

    private static RegionOverlayForm OpenOverlay(CaptureMode mode = CaptureMode.Rectangle)
    {
        var overlay = new RegionOverlayForm(Screen(), new Rectangle(0, 0, 1920, 1080), mode);
        overlay.SetEnabledTools(null);
        overlay.Show();
        AppThread.Settle();
        return overlay;
    }

    [Theory]
    [InlineData(true, true)]
    [InlineData(true, false)]
    [InlineData(false, true)]
    [InlineData(false, false)]
    public void DraggingSelectsAnArea(bool mac, bool dark) => AppThread.Run(() =>
    {
        AppThread.UseLook(mac, dark);
        var overlay = OpenOverlay();
        Rectangle? selected = null;
        overlay.RegionSelected += area => selected = area;
        AppThread.SaveScreen($"{(mac ? "mac" : "linux")}-{(dark ? "dark" : "light")}-Overlay");
        var window = overlay.Window!;
        window.MouseMove(new(700, 350));
        window.MouseDown(new(700, 350), MouseButton.Left);
        window.MouseMove(new(900, 500), RawInputModifiers.LeftMouseButton);
        window.MouseMove(new(1200, 750), RawInputModifiers.LeftMouseButton);
        AppThread.Settle();
        AppThread.SaveScreen($"{(mac ? "mac" : "linux")}-{(dark ? "dark" : "light")}-Selecting");
        window.MouseUp(new(1200, 750), MouseButton.Left);
        AppThread.Settle();
        Assert.NotNull(selected);
        Assert.InRange(selected.Value.Width, 498, 502);
        Assert.InRange(selected.Value.Height, 398, 402);
        using (var picture = overlay.RenderSelection(selected.Value))
            Assert.Equal(Color.Gold.ToArgb(), picture.GetPixel(250, 200).ToArgb());
        overlay.Close();
    });

    [Theory]
    [InlineData(true, false)]
    [InlineData(false, true)]
    public void TheRulerMeasuresAtEveryAngleWithTheMagnifier(bool mac, bool dark) => AppThread.Run(() =>
    {
        AppThread.UseLook(mac, dark);
        string look = $"{(mac ? "mac" : "linux")}-{(dark ? "dark" : "light")}";
        var overlay = OpenOverlay(CaptureMode.Ruler);
        overlay.ShowCaptureMagnifier = true;
        var window = overlay.Window!;
        (int X, int Y, int ToX, int ToY)[] lines = [(200, 200, 620, 200), (1000, 200, 1300, 330), (1700, 200, 1700, 480), (500, 500, 250, 760), (1250, 900, 1020, 720), (700, 950, 380, 950)];
        foreach (var (x, y, toX, toY) in lines)
        {
            window.MouseMove(new(x, y));
            window.MouseDown(new(x, y), MouseButton.Left);
            window.MouseMove(new((x + toX) / 2, (y + toY) / 2), RawInputModifiers.LeftMouseButton);
            window.MouseMove(new(toX, toY), RawInputModifiers.LeftMouseButton);
            AppThread.Settle();
            Assert.True(overlay.IsCaptureMagnifierOpen);
            AppThread.SaveScreen($"{look}-Ruler-{Array.IndexOf(lines, (x, y, toX, toY))}");
            window.MouseUp(new(toX, toY), MouseButton.Left);
        }

        AppThread.Settle();
        overlay.Close();
    });

    [Fact]
    public void TheMagnifierLandsWhereTheButtonGoesUp() => AppThread.Run(() =>
    {
        AppThread.UseLook(mac: false, dark: true);
        var editor = RegionOverlayForm.CreateEditor(Screen(), new Rectangle(0, 0, 1920, 1040));
        editor.Show();
        AppThread.Settle();
        var window = editor.Window!;

        MagnifierAnnotation OnlyMagnifier() =>
            Assert.Single(editor.CreateDocument().Drawings.OfType<MagnifierAnnotation>());

        window.KeyPressQwerty(PhysicalKey.G, RawInputModifiers.None);
        AppThread.Settle();

        // Moving the pointer only aims the glass, it stamps nothing.
        window.MouseMove(new(500, 400));
        window.MouseMove(new(700, 500));
        AppThread.Settle();
        Assert.Empty(editor.CreateDocument().Drawings);

        // A click puts the glass down at the click.
        window.MouseDown(new(600, 450), MouseButton.Left);
        window.MouseUp(new(600, 450), MouseButton.Left);
        AppThread.Settle();
        var clicked = OnlyMagnifier().SrcRect;

        window.KeyPressQwerty(PhysicalKey.Z, AppThread.CommandKey);
        AppThread.Settle();
        Assert.Empty(editor.CreateDocument().Drawings);

        // Press elsewhere, drag to the same spot and let go there: nothing is
        // stamped on the way, and the glass shows the spot it was let go on.
        window.MouseDown(new(900, 300), MouseButton.Left);
        window.MouseMove(new(750, 380), RawInputModifiers.LeftMouseButton);
        AppThread.Settle();
        Assert.Empty(editor.CreateDocument().Drawings);
        window.MouseMove(new(600, 450), RawInputModifiers.LeftMouseButton);
        window.MouseUp(new(600, 450), MouseButton.Left);
        AppThread.Settle();
        Assert.Equal(clicked, OnlyMagnifier().SrcRect);

        // Letting go outside the picture stamps nothing.
        window.MouseDown(new(1000, 300), MouseButton.Left);
        window.MouseMove(new(-40, -40), RawInputModifiers.LeftMouseButton);
        window.MouseUp(new(-40, -40), MouseButton.Left);
        AppThread.Settle();
        Assert.Equal(clicked, OnlyMagnifier().SrcRect);
        editor.Close();
    });

    [Fact]
    public void EscapeClosesIt() => AppThread.Run(() =>
    {
        AppThread.UseLook(mac: false, dark: true);
        var overlay = OpenOverlay();
        bool cancelled = false;
        overlay.SelectionCancelled += () => cancelled = true;
        overlay.Window!.KeyPressQwerty(PhysicalKey.Escape, RawInputModifiers.None);
        AppThread.Settle();
        Assert.True(cancelled);
        if (!overlay.IsDisposed)
            overlay.Close();
    });

    [Theory]
    [InlineData(true, false)]
    [InlineData(false, true)]
    public void TheEditorDrawsAnArrowAndTakesItBack(bool mac, bool dark) => AppThread.Run(() =>
    {
        AppThread.UseLook(mac, dark);
        var editor = RegionOverlayForm.CreateEditor(Screen(), new Rectangle(0, 0, 1920, 1040));
        editor.Show();
        AppThread.Settle();
        var window = editor.Window!;
        window.MouseMove(new(500, 400));
        window.MouseDown(new(500, 400), MouseButton.Left);
        window.MouseMove(new(700, 500), RawInputModifiers.LeftMouseButton);
        window.MouseMove(new(800, 600), RawInputModifiers.LeftMouseButton);
        window.MouseUp(new(800, 600), MouseButton.Left);
        AppThread.Settle();
        AppThread.SaveScreen($"{(mac ? "mac" : "linux")}-{(dark ? "dark" : "light")}-Editor");
        Assert.True(editor.HasEditorChanges);
        window.KeyPressQwerty(PhysicalKey.Z, AppThread.CommandKey);
        AppThread.Settle();
        Assert.False(editor.HasEditorChanges);
        editor.Close();
        AppThread.Settle();
    });

    [Theory]
    [InlineData(PhysicalKey.A)] // arrow
    [InlineData(PhysicalKey.G)] // magnifier
    [InlineData(PhysicalKey.B)] // blur
    public void ZoomedInTheWindowShowsWhatPaintingAllOfItWould(PhysicalKey tool) => AppThread.Run(() =>
    {
        AppThread.UseLook(mac: false, dark: true);
        var editor = RegionOverlayForm.CreateEditor(Screen(), new Rectangle(0, 0, 1920, 1040));
        editor.Show();
        AppThread.Settle();
        var window = editor.Window!;
        var painted = typeof(RegionOverlayForm).GetField("_paintedView", BindingFlags.Instance | BindingFlags.NonPublic)!;

        byte[] Shown()
        {
            AppThread.Settle();
            using var stream = new MemoryStream();
            editor.SavePixels(stream);
            return stream.ToArray();
        }

        void Check()
        {
            var shown = Shown();
            painted.SetValue(editor, null); // as if it was never painted: everything, straight onto the window
            editor.Invalidate();
            Assert.Equal(Shown(), shown);
            editor.Invalidate();
            Assert.Equal(Shown(), shown); // and from the picture that is kept
        }

        editor.ZoomEditor(1.6f);
        window.KeyPressQwerty(tool, RawInputModifiers.None);
        Check();
        window.MouseMove(new(700, 450));
        window.MouseDown(new(700, 450), MouseButton.Left);
        foreach (var at in new[] { new Avalonia.Point(900, 600), new(1000, 500), new(820, 560) })
        {
            window.MouseMove(at, RawInputModifiers.LeftMouseButton);
            Check();
        }

        window.MouseUp(new(820, 560), MouseButton.Left);
        Check();
        window.KeyPressQwerty(PhysicalKey.Z, AppThread.CommandKey);
        Check();
        editor.Close();
        AppThread.Settle();
    });
}
