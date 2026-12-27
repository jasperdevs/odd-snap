using System.Drawing;
using System.Windows.Controls;
using Avalonia.Headless;
using Avalonia.Input;
using OddSnap.Helpers;
using OddSnap.Services;
using OddSnap.UI;
using Xunit;
using Image = System.Windows.Controls.Image;
using RadioButton = System.Windows.Controls.RadioButton;

namespace OddSnap.Desktop.Tests;

/// <summary>Captures dragged into other apps, and looked through.</summary>
public class RecentCapturesTests
{
    private static string SavePicture(string folder, string name)
    {
        var path = Path.Combine(folder, name);
        using var picture = new Bitmap(320, 180);
        using (var graphics = Graphics.FromImage(picture))
            graphics.Clear(Color.SteelBlue);
        picture.Save(path);
        return path;
    }

    private static void Drag(System.Windows.FrameworkElement element, double by)
    {
        var (top, at) = AppThread.Place(element, null);
        top.MouseMove(at);
        top.MouseDown(at, MouseButton.Left);
        top.MouseMove(new(at.X + by / 2, at.Y), RawInputModifiers.LeftMouseButton);
        top.MouseMove(new(at.X + by, at.Y), RawInputModifiers.LeftMouseButton);
        top.MouseUp(new(at.X + by, at.Y), MouseButton.Left);
        AppThread.Settle();
    }

    [Theory]
    [InlineData(true)]
    [InlineData(false)]
    public void ARecentCaptureIsDraggedOutAsItsFile(bool mac) => AppThread.Run(() =>
    {
        AppThread.UseLook(mac, dark: true);
        using var settings = AppThread.NewSettings(out var folder);
        var entries = new[] { "one.png", "two.png" }.Select(name => new HistoryEntry { FileName = name, FilePath = SavePicture(folder, name) }).ToArray();
        var dragged = new List<string>();
        var before = FileDrag.Start;
        FileDrag.Start = (_, path) => dragged.Add(path);
        var window = new RecentCapturesWindow(() => Task.FromResult<IReadOnlyList<HistoryEntry>>(entries));
        try
        {
            window.Show();
            AppThread.Settle();
            // They don't wait for their pictures, which are read in the background.
            var names = AppThread.Inside<TextBlock>(window).Where(text => text.Text is "one.png" or "two.png").ToArray();
            Assert.Equal(2, names.Length);

            Drag(names[1], 3);
            Assert.Empty(dragged); // still a click

            Drag(names[1], 60);
            Assert.Equal([entries[1].FilePath], dragged);
            Assert.True(window.IsVisible);

            Drag(names[0], 60);
            Assert.Equal([entries[1].FilePath, entries[0].FilePath], dragged);

            var row = AppThread.Inside<ListBoxItem>(window).First();
            Drag(AppThread.Inside<Wpf.Ui.Controls.Button>(row).First(), 60);
            Assert.Equal(2, dragged.Count);

            File.Delete(entries[0].FilePath);
            Drag(names[0], 60);
            Assert.Equal(2, dragged.Count);
            var seen = AppThread.Inside<TextBlock>(window).Select(text => text.Text).ToList();
            Assert.True(seen.Contains("This capture is no longer on disk."), OddSnap.Services.LocalizationService.CurrentLanguageCode + ": " + string.Join(" | ", seen));
        }
        finally
        {
            FileDrag.Start = before;
            window.Close();
        }
    });

    [Fact]
    public void RecentCapturesReadTheirSavedThumbnails() => AppThread.Run(() =>
    {
        AppThread.UseLook(mac: false, dark: true);
        using var settings = AppThread.NewSettings(out var folder);
        var entries = new[] { "one.png", "gone.png", "two.png" }.Select(name => new HistoryEntry { FileName = name, FilePath = SavePicture(folder, name) }).ToArray();
        File.Delete(entries[1].FilePath);
        string[] Saved(HistoryEntry entry) => Directory.Exists(HistoryService.ImageThumbnailDir)
            ? Directory.GetFiles(HistoryService.ImageThumbnailDir, HistoryEntryUtilities.GetStablePathKey(entry.FilePath) + "*")
            : [];

        bool[] Open()
        {
            var window = new RecentCapturesWindow(() => Task.FromResult<IReadOnlyList<HistoryEntry>>(entries));
            try
            {
                window.Show();
                bool[] shown = [];
                for (int i = 0; i < 500 && !(shown is [true, _, true] && Saved(entries[0]).Length + Saved(entries[2]).Length == 2); i++)
                {
                    Thread.Sleep(10);
                    AppThread.Settle();
                    shown = AppThread.Inside<ListBoxItem>(window).Select(row => AppThread.Inside<Image>(row).First().Source is not null).ToArray();
                }
                return shown;
            }
            finally
            {
                window.Close();
            }
        }

        try
        {
            // The first time from the pictures themselves.
            Assert.Equal([true, false, true], Open());
            Assert.Empty(Saved(entries[1]));

            // Then nothing opens the whole picture, so it doesn't matter that it can't be read.
            using var locked = File.Open(entries[0].FilePath, FileMode.Open, FileAccess.Read, FileShare.None);
            Assert.Equal([true, false, true], Open());
        }
        finally
        {
            foreach (var file in entries.SelectMany(Saved))
                File.Delete(file);
        }
    });

    [Theory]
    [InlineData(true)]
    [InlineData(false)]
    public void TheSearchBarStaysWhileHistoryScrolls(bool mac) => AppThread.Run(() =>
    {
        AppThread.UseLook(mac, dark: true);
        using var settings = AppThread.NewSettings(out var folder);
        using var history = new HistoryService(Path.Combine(folder, "history"));
        using var index = new ImageSearchIndexService(Path.Combine(folder, "history", "history.db"));
        history.Load();
        index.Load();
        for (int i = 0; i < 40; i++)
            history.TrackExistingCapture(SavePicture(folder, $"{i}.png"), 320, 180);
        var window = new SettingsWindow(settings, history, index);
        try
        {
            window.Show();
            AppThread.Settle();
            ((RadioButton)window.FindName("HistoryTab")!).IsChecked = true;
            AppThread.Settle();
            // It is read in the background.
            ScrollViewer? list = null;
            for (int i = 0; i < 500 && list is not { ScrollableHeight: >= 200 }; i++)
            {
                Thread.Sleep(20);
                AppThread.Settle();
                list = AppThread.Inside<ScrollViewer>(window).FirstOrDefault(part => part.Name == "ImagesPanel");
            }
            Assert.True(list is { ScrollableHeight: >= 200 });

            AppThread.Wheel(list, -3);
            AppThread.Settle();
            Assert.True(list.VerticalOffset > 18);
            Assert.Contains(AppThread.Inside<Wpf.Ui.Controls.TextBox>(window), box => box.Name == "ImageSearchBox");
            AppThread.Save(window, (mac ? "mac" : "linux") + "-HistoryScrolled");
        }
        finally
        {
            window.Close();
            AppThread.Settle();
        }
    });
}
