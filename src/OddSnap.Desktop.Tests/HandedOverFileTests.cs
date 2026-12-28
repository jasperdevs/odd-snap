using System.Drawing;
using Avalonia.Headless;
using Avalonia.Input;
using OddSnap.Services;
using OddSnap.UI;
using Xunit;

namespace OddSnap.Desktop.Tests;

/// <summary>The temporary files that other apps get from the preview of a capture that is not saved.</summary>
public class HandedOverFileTests
{
    private static void WithPreview(int cleanUpDelay, Action<ToastWindow> test) => AppThread.Run(() =>
    {
        AppThread.UseLook(mac: false, dark: true);
        using var picture = new Bitmap(640, 360);
        var (drag, share, delay) = (ToastWindow.StartDrag, ToastWindow.ShareFile, OfficeExportService.OpenWithTemporaryFileCleanupDelayMilliseconds);
        OfficeExportService.OpenWithTemporaryFileCleanupDelayMilliseconds = cleanUpDelay;
        ToastWindow? toast = null;
        try
        {
            ToastWindow.Show(ToastSpec.ImagePreview(picture, "", "", null, autoPin: true, transparentShell: false, showOverlayButtons: true) with { SuppressSound = true });
            AppThread.Settle();
            toast = System.Windows.Application.Current!.Windows.OfType<ToastWindow>().Last();
            test(toast);
        }
        finally
        {
            toast?.Close();
            AppThread.Settle();
            (ToastWindow.StartDrag, ToastWindow.ShareFile, OfficeExportService.OpenWithTemporaryFileCleanupDelayMilliseconds) = (drag, share, delay);
        }
    });

    private static void Drag(ToastWindow toast)
    {
        var (top, at) = AppThread.Place(toast, new System.Windows.Point(toast.ActualWidth / 2, toast.ActualHeight / 2));
        top.MouseMove(at);
        top.MouseDown(at, MouseButton.Left);
        top.MouseMove(at + new Avalonia.Vector(20, 20), RawInputModifiers.LeftMouseButton);
        top.MouseUp(at + new Avalonia.Vector(20, 20), MouseButton.Left);
        AppThread.Settle();
    }

    [Theory]
    [InlineData(true)]
    [InlineData(false)]
    public void ADroppedFileStaysForTheAppThatGotIt(bool dropped) => WithPreview(3000, toast =>
    {
        string? file = null;
        ToastWindow.StartDrag = (_, data) =>
        {
            file = ((string[])((System.Windows.DataObject)data).GetData(System.Windows.DataFormats.FileDrop)!)[0];
            return dropped ? System.Windows.DragDropEffects.Copy : System.Windows.DragDropEffects.None;
        };
        AppThread.Wait(500); // it is made while nothing happens
        Drag(toast);
        Assert.NotNull(file);
        toast.Close();
        AppThread.Settle();
        Assert.Equal(dropped, File.Exists(file));
        Assert.True(SpinWait.SpinUntil(() => !File.Exists(file), TimeSpan.FromSeconds(20)));
    });

    [Fact]
    public void ASharedFileIsDeletedLater() => WithPreview(1500, toast =>
    {
        string? file = null;
        ToastWindow.ShareFile = (path, _) => file = path;
        toast.SharePreview();
        for (int i = 0; i < 200 && file is null; i++)
            AppThread.Wait(20);
        Assert.True(File.Exists(file));
        Assert.True(SpinWait.SpinUntil(() => !File.Exists(file), TimeSpan.FromSeconds(20)));
    });
}
