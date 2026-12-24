using System.Drawing;
using System.Reflection;
using System.Windows;
using OddSnap.Models;
using OddSnap.Services;
using OddSnap.UI;
using Xunit;

namespace OddSnap.Desktop.Tests;

/// <summary>Every window but Settings opens in the look of both systems.</summary>
public class WindowLookTests
{
    public static TheoryData<string, bool, bool> All()
    {
        var all = new TheoryData<string, bool, bool>();
        foreach (var name in (string[])["Setup", "Tutorial", "Text", "Resize", "Shrink", "Backdrop", "Pinned", "Toast", "ToastPicture", "Toolbar", "News", "Question", "Recent", "Sticker", "Recording", "Sizes"])
            foreach (var mac in (bool[])[true, false])
                foreach (var dark in (bool[])[true, false])
                    all.Add(name, mac, dark);
        return all;
    }

    [Theory]
    [MemberData(nameof(All))]
    public void Opens(string name, bool mac, bool dark) => AppThread.Run(() =>
    {
        AppThread.UseLook(mac, dark);
        using var settings = AppThread.NewSettings(out var folder);
        var window = name == "Sizes" ? OpenBoard(mac ? "a Mac" : "Linux") : Open(name, settings, folder);
        AppThread.Settle();
        AppThread.Save(window, $"{(mac ? "mac" : "linux")}-{(dark ? "dark" : "light")}-{name}");
        Assert.True(window.IsVisible);
        Assert.InRange(window.ActualWidth, 40, 1920);
        Assert.InRange(window.ActualHeight, 30, 1080);
        window.Close();
        AppThread.Settle();
    });

    private static Window OpenBoard(string system)
    {
        var board = new OddSnap.Tests.SizeBoard(system);
        board.Show();
        return board;
    }

    private static Window Open(string name, SettingsService settings, string folder)
    {
        var window = name switch
        {
            "Setup" => new SetupWizard(settings),
            "Tutorial" => new TutorialWindow(settings.Settings),
            "Text" => new OcrResultWindow("The quick brown fox\njumps over the lazy dog.", settings),
            "Resize" => new ResizeWindow(new System.Drawing.Size(1280, 720)),
            "Shrink" => new ShrinkWindow(SavePicture(folder), recording: false),
            "Backdrop" => new BackdropWindow(Picture(), settings.Settings.Backdrop, "Save"),
            "Pinned" => new PinnedCaptureWindow(Picture(), null),
            "Toast" => Toast(ToastSpec.Standard("Copied to clipboard", "1280 × 720") with { SuppressSound = true }),
            "ToastPicture" => Toast(ToastSpec.InlinePreview(Picture(), "Saved", "Screenshot 2026-01-01.png") with { SuppressSound = true }),
            "Toolbar" => new CaptureToolbarWindow(settings.Settings),
            "News" => new WhatsNewWindow([new ReleaseNote("New", IsHeading: true), new ReleaseNote("OddSnap runs on macOS and Linux."), new ReleaseNote("Fixed", IsHeading: true), new ReleaseNote("Menus open where the pointer is.")], settings),
            "Question" => (Window)Activator.CreateInstance(typeof(ThemedConfirmDialog), BindingFlags.Instance | BindingFlags.NonPublic, null, ["Clear history?", "All captures are removed from the history.", "Clear all", "Cancel", true], null)!,
            "Recent" => new RecentCapturesWindow(() => Task.FromResult<IReadOnlyList<HistoryEntry>>([])),
            "Sticker" => new StickerEditorWindow(StickerDocument.FromSticker(Picture()), SavePicture(folder)),
            "Recording" => new RecordingEditorWindow(SavePicture(folder), new RecordingInfo(TimeSpan.FromSeconds(12), new System.Drawing.Size(640, 360), 30, HasSound: false), settings.Settings),
            _ => throw new ArgumentOutOfRangeException(nameof(name), name, null)
        };
        if (!window.IsVisible)
            window.Show();
        return window;
    }

    private static ToastWindow Toast(ToastSpec spec)
    {
        ToastWindow.Show(spec);
        return System.Windows.Application.Current!.Windows.OfType<ToastWindow>().Last();
    }

    private static string SavePicture(string folder)
    {
        var path = System.IO.Path.Combine(folder, "picture.png");
        using var picture = Picture();
        picture.Save(path);
        return path;
    }

    private static Bitmap Picture()
    {
        var picture = new Bitmap(640, 360);
        using var graphics = Graphics.FromImage(picture);
        graphics.Clear(Color.SteelBlue);
        using var yellow = new SolidBrush(Color.Gold);
        graphics.FillEllipse(yellow, 220, 80, 200, 200);
        return picture;
    }
}
