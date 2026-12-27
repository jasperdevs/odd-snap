using System.Drawing;
using System.Reflection;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using OddSnap.Presentation;
using OddSnap.UI;
using Xunit;

namespace OddSnap.Tests;

public class ToastSpareTests
{
    private const BindingFlags Hidden = BindingFlags.NonPublic | BindingFlags.Static | BindingFlags.Instance;

    private static ToastWindow? Current => (ToastWindow?)Field("_current").GetValue(null);
    private static ToastWindow? Spare => (ToastWindow?)Field("_spare").GetValue(null);
    private static FieldInfo Field(string name) => typeof(ToastWindow).GetField(name, Hidden)!;

    [Theory]
    [InlineData(true)]
    [InlineData(false)]
    public void AToastMadeAheadLooksLikeANewOne(bool preparedForPicture) => LargeCaptureTests.OnWindowThread(() =>
    {
        foreach (var (name, spec) in Kinds())
        {
            var expected = ShowAndDraw(spec());
            ToastWindow.PrepareNext(preparedForPicture);
            var spare = Spare;
            Assert.NotNull(spare);
            var actual = ShowAndDraw(spec(), shown => Assert.Same(spare, shown));
            Assert.Null(Spare);
            Assert.True(expected.Size == actual.Size, $"{name}: {expected.Size} became {actual.Size}");
            Assert.True(expected.Pixels.AsSpan().SequenceEqual(actual.Pixels), $"{name} looks different");
        }
    });

    [Fact]
    public void TheSpareIsNotSeenAndHasNoPicture() => LargeCaptureTests.OnWindowThread(() =>
    {
        ToastWindow.PrepareNext(forPicture: true);
        var spare = Spare!;
        Assert.False(spare.IsVisible);
        Assert.Null(spare.PreviewImage.Source);
        Assert.Null(Field("_previewBitmap").GetValue(spare));
        Assert.Null(Current);

        ToastWindow.PrepareNext(forPicture: true);
        Assert.Same(spare, Spare); // never more than one

        ToastWindow.DropSpare();
        Assert.Null(Spare);
        Assert.Equal(IntPtr.Zero, new WindowInteropHelper(spare).Handle);
    });

    // Setting up the graphics card for every new window took longer than all the rest.
    [Fact]
    public void ToastsDoNotWaitForTheGraphicsCard() => LargeCaptureTests.OnWindowThread(() =>
        ShowAndDraw(ToastSpec.Standard("Saved", "picture.png"), shown =>
            Assert.Equal(RenderMode.SoftwareOnly, HwndSource.FromHwnd(new WindowInteropHelper(shown).Handle)!.CompositionTarget!.RenderMode)));

    [Fact]
    public void ASpareFromBeforeAChangeOfTheLookIsNotUsed() => LargeCaptureTests.OnWindowThread(() =>
    {
        ToastWindow.PrepareNext(forPicture: false);
        var old = Spare;
        var madeFor = Field("_spareMadeFor");
        madeFor.SetValue(null, Activator.CreateInstance(madeFor.FieldType, !Theme.IsDark, null, UiScale.Current, "en"));
        ShowAndDraw(ToastSpec.Standard("Saved", "picture.png"), shown => Assert.NotSame(old, shown));
        Assert.Null(Spare);
    });

    [Fact]
    public void AnotherThreadLeavesTheSpareAlone() => LargeCaptureTests.OnWindowThread(() =>
    {
        ToastWindow.PrepareNext(forPicture: true);
        var spare = Spare;
        Exception? failed = null;
        var other = new Thread(() =>
        {
            try { ShowAndDraw(ToastSpec.Error("Something went wrong", "Try again."), shown => Assert.NotSame(spare, shown)); }
            catch (Exception ex) { failed = ex; }
        });
        other.SetApartmentState(ApartmentState.STA);
        other.Start();
        other.Join();
        Assert.Null(failed);
        Assert.Same(spare, Spare);
        ToastWindow.DropSpare();
    });

    private static IEnumerable<(string, Func<ToastSpec>)> Kinds()
    {
        static Bitmap Picture(int width, int height) => LargeCaptureTests.Picture(new(width, height));
        yield return ("text", () => ToastSpec.Standard("OCR copied", "A longer text that needs more than only one line in a small window like this."));
        yield return ("short text", () => ToastSpec.Standard("Deleted"));
        yield return ("error", () => ToastSpec.Error("Capture error", "Try again."));
        yield return ("color", () => ToastSpec.WithColor("Color copied", "336699", System.Windows.Media.Color.FromRgb(51, 102, 153)));
        yield return ("code", () => ToastSpec.InlinePreview(Picture(80, 80), "QR Code copied", "hello"));
        yield return ("picture", () => ToastSpec.ImagePreview(Picture(800, 600), "", "", "none.png", autoPin: false, transparentShell: false, showOverlayButtons: true));
        yield return ("tall pinned picture", () => ToastSpec.ImagePreview(Picture(100, 700), "", "", "none.png", autoPin: true, transparentShell: false, showOverlayButtons: true));
        yield return ("picture with text", () => ToastSpec.ImagePreview(Picture(300, 200), "GIF recorded", "File copied to clipboard", "none.gif", autoPin: false, transparentShell: false, showOverlayButtons: true));
    }

    private static (System.Drawing.Size Size, byte[] Pixels) ShowAndDraw(ToastSpec spec, Action<ToastWindow>? check = null)
    {
        ToastWindow.Show(spec with { SuppressSound = true });
        var toast = Current!;
        try
        {
            check?.Invoke(toast);
            Assert.True(toast.IsVisible);
            // As with the mouse over it.
            foreach (var (button, _, _) in ((System.Windows.Controls.Border, System.Windows.Controls.Image, Helpers.ToastButtonKind)[])typeof(ToastWindow).GetProperty("OverlayButtons", Hidden)!.GetValue(toast)!)
                button.Opacity = 1;
            toast.UpdateLayout();
            var drawn = new RenderTargetBitmap((int)toast.ActualWidth, (int)toast.ActualHeight, 96, 96, PixelFormats.Pbgra32);
            drawn.Render((Visual)toast.Content);
            var pixels = new byte[drawn.PixelWidth * drawn.PixelHeight * 4];
            drawn.CopyPixels(pixels, drawn.PixelWidth * 4, 0);
            Assert.Contains(pixels, value => value != 0);
            return (new(drawn.PixelWidth, drawn.PixelHeight), pixels);
        }
        finally
        {
            toast.Close();
        }
    }
}
