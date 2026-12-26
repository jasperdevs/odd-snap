using System.Drawing;
using System.Windows;
using System.Windows.Forms;
using OddSnap.UI;
using Xunit;

namespace OddSnap.Desktop.Tests;

/// <summary>What the desktop has to be told, or something is missing or in the way without any error.</summary>
public class DesktopTests
{
    [Fact]
    public void TheTrayIconBelongsToTheApplication() => AppThread.Run(() =>
    {
        AppThread.UseLook(mac: false, dark: true);
        var app = Avalonia.Application.Current!;
        using (new UI.TrayIcon())
            Assert.NotEmpty(Assert.Single(Avalonia.Controls.TrayIcon.GetIcons(app)!).Menu!.Items);
        Assert.Empty(Avalonia.Controls.TrayIcon.GetIcons(app)!);
    });

    [Fact]
    public void ThePreviewIsLeftAloneByTheWindowManager() => AppThread.Run(() =>
    {
        AppThread.UseLook(mac: false, dark: true);
        AppThread.Quiet.Free.Clear();
        using var picture = new Bitmap(640, 360);
        ToastWindow? toast = null;
        try
        {
            ToastWindow.Show(ToastSpec.ImagePreview(picture, "", "", null, autoPin: false, transparentShell: false, showOverlayButtons: true) with { SuppressSound = true });
            AppThread.Settle();
            toast = System.Windows.Application.Current!.Windows.OfType<ToastWindow>().Last();
            // Set free before it is shown, or some desktops put it in the middle at the top instead of in its corner.
            // Headless it has no handle, so only that it happened once, for this window, can be told here.
            Assert.Single(AppThread.Quiet.Free);
            var plain = new Window { Width = 100, Height = 100 };
            plain.Show();
            AppThread.Settle();
            Assert.Single(AppThread.Quiet.Free);
            plain.Close();
        }
        finally
        {
            toast?.Close();
            AppThread.Settle();
        }
    });

    [Fact]
    public void WithoutBlendingAWindowIsOnlyWhereItsPictureIs() => AppThread.Run(() =>
    {
        AppThread.Quiet.BlendsWindows = false;
        try
        {
            using var window = new Form { FormBorderStyle = FormBorderStyle.None };
            using var picture = new Bitmap(100, 60);
            using (var graphics = Graphics.FromImage(picture))
            {
                graphics.FillRectangle(Brushes.Red, 10, 5, 30, 20);
                graphics.FillRectangle(Brushes.Red, 50, 5, 20, 20);
            }

            window.ShowPicture(picture, new Rectangle(0, 0, 100, 60));
            Assert.Equal([new Rectangle(10, 5, 30, 20), new Rectangle(50, 5, 20, 20)], AppThread.Quiet.Shapes[window.Handle]);

            // The dimming around a recording would be black.
            window.Opacity = 0.4;
            window.ShowPicture(picture, new Rectangle(0, 0, 100, 60));
            Assert.Empty(AppThread.Quiet.Shapes[window.Handle]);
        }
        finally
        {
            AppThread.Quiet.BlendsWindows = true;
        }
    });
}
