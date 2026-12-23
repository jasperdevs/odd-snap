using System.Collections;
using System.Reflection;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Threading;
using OddSnap.Models;
using OddSnap.Services;
using OddSnap.UI;
using Xunit;

namespace OddSnap.Tests;

/// <summary>
/// With thousands of items, pressing Select once drew something on every card there was. Now only those near the view
/// exist, and what is selected must not depend on that. Called from the one test that has a Settings window.
/// </summary>
internal static class HistoryCardsCheck
{
    private const int Items = 300;
    private const BindingFlags Any = BindingFlags.Instance | BindingFlags.NonPublic;

    public static void Run(SettingsWindow window, HistoryService history, ImageSearchIndexService index)
    {
        object Get(string name) => (typeof(SettingsWindow).GetProperty(name, Any)?.GetValue(window) ?? typeof(SettingsWindow).GetField(name, Any)?.GetValue(window))!;
        object? Call(string name, params object?[] arguments) => typeof(SettingsWindow).GetMethod(name, Any)!.Invoke(window, arguments);
        IList Saved(string name) => (IList)typeof(HistoryService).GetField(name, Any)!.GetValue(history)!;

        for (int i = 0; i < Items; i++)
        {
            var at = DateTime.Today.AddMinutes(-i);
            Saved("_ocrEntries").Add(new OcrHistoryEntry { Text = $"text {i} " + new string('x', i * 7 % 300), CapturedAt = at });
            Saved("_colorEntries").Add(new ColorHistoryEntry { Hex = i.ToString("X6"), CapturedAt = at });
            Saved("_codeEntries").Add(new CodeHistoryEntry { Text = $"code {i}", Format = "QR_CODE", CapturedAt = at });
            Saved("_entries").Add(new HistoryEntry { Kind = HistoryKind.Sticker, FileName = $"{i}.png", FilePath = $@"Q:\stickers\{i}.png", FileSizeBytes = 1, CapturedAt = at });
        }

        // Looking for updates is not what this is about.
        typeof(SettingsWindow).GetField("_updateCheckInFlight", Any)!.SetValue(window, true);
        window.Width = 1000;
        window.Height = 700;
        window.Show();
        typeof(FrameworkElement).GetProperty("IsLoadedCache", Any)!.SetValue(window, true);
        ((System.Windows.Controls.RadioButton)Get("HistoryTab")).IsChecked = true;
        Call("ApplyMainTabSelection");
        window.UpdateLayout();

        foreach (var (category, list, stackName, page) in new[]
        {
            (1, "TextPanel", "OcrStack", "AppendNextOcrHistoryPage"),
            (3, "ColorsPanel", "ColorStack", "AppendNextColorHistoryPage"),
            (4, "StickersPanel", "StickerStack", "AppendNextStickerHistoryPage"),
            (5, "CodesPanel", "CodeStack", "AppendNextCodeHistoryPage")
        })
        {
            ((System.Windows.Controls.ComboBox)Get("HistoryCategoryCombo")).SelectedIndex = category;
            Call("LoadCurrentHistoryTab", true);
            for (int i = 0; i < Items; i += 18)
                Call(page);
            window.UpdateLayout();

            var view = (ScrollViewer)Get(list);
            var stack = (StackPanel)Get(stackName);
            IEnumerable<UIElement> Everything() => stack.Children.OfType<UIElement>()
                .Concat(stack.Children.OfType<WrapPanel>().SelectMany(wrap => wrap.Children.OfType<UIElement>()))
                .Where(element => typeof(SettingsWindow).GetMethod("HistoryItemOf", BindingFlags.Static | BindingFlags.NonPublic)!.Invoke(null, [element]) is not null);
            List<Border> Cards() => Everything().OfType<Border>().ToList();
            List<UIElement> Shown() => Everything().Where(element =>
            {
                double top = element.TranslatePoint(default, view).Y;
                return top + element.RenderSize.Height > 1 && top < view.ViewportHeight - 1;
            }).ToList();
            List<Border> InView() => Shown().ConvertAll(element => Assert.IsType<Border>(element));
            // What the window does by itself once nothing else is waiting.
            void MakeCards()
            {
                for (int i = 0; i < 80; i++)
                    Call("UpdateHistoryCardsNearView");
            }
            void ScrollTo(double offset)
            {
                Assert.True(view.IsVisible && view.ViewportHeight > 0, $"{list} {view.IsVisible} {window.IsVisible} {window.IsLoaded} {view.ViewportHeight} {view.ActualHeight} {window.ActualHeight} {((FrameworkElement)Get("HistoryPanelPage")).ActualHeight}");
                view.ScrollToVerticalOffset(offset);
                MakeCards();
                Assert.NotEmpty(InView());
                Assert.InRange(Cards().Count, 1, 120);
                Assert.Equal(Items, Everything().Count());
            }
            static void Click(Border card, int category) => card.RaiseEvent(new MouseButtonEventArgs(Mouse.PrimaryDevice, 0, MouseButton.Left)
            {
                RoutedEvent = category == 4 ? UIElement.MouseLeftButtonUpEvent : UIElement.MouseLeftButtonDownEvent
            });
            static Border Badge(Border card) => Descendants(card).OfType<Border>().First(border => border.Tag is UIElement);
            static bool IsPicked(Border card) => ((UIElement)Badge(card).Tag).Visibility == Visibility.Visible;
            int Selected() => (int)Call("GetCurrentSelectedHistoryItemCount")!;

            ScrollTo(0);
            Assert.All(Cards(), card => Assert.NotEqual(Visibility.Visible, Badge(card).Visibility));
            Call("ToggleSelectMode", null, null);
            Assert.All(Cards(), card => Assert.Equal(Visibility.Visible, Badge(card).Visibility));
            Click(InView()[0], category);
            Assert.Equal(1, Selected());

            ScrollTo(view.ScrollableHeight);
            Assert.All(Cards(), card => Assert.False(IsPicked(card)));
            Assert.All(Cards(), card => Assert.Equal(Visibility.Visible, Badge(card).Visibility));
            Click(InView()[^1], category);
            Assert.Equal(2, Selected());

            ScrollTo(0);
            Assert.True(IsPicked(InView()[0]));
            Assert.Single(Cards(), IsPicked);

            Call("ToggleSelectMode", null, null);
            Assert.Equal(0, Selected());
            Assert.All(Cards(), card => Assert.False(IsPicked(card)));
            ScrollTo(view.ScrollableHeight);
            Assert.All(Cards(), card => Assert.False(IsPicked(card)));

            if (category == 4)
                continue;

            // What a search hides is not selected any more, also when it is there again.
            var (query, load, other) = category switch
            {
                1 => ("_ocrSearchQuery", "LoadOcrHistory", "text 123"),
                3 => ("_colorSearchQuery", "LoadColorHistory", "00007B"),
                _ => ("_codeSearchQuery", "LoadCodeHistory", "code 123")
            };
            void Search(string text)
            {
                typeof(SettingsWindow).GetField(query, Any)!.SetValue(window, text);
                Call(load);
                MakeCards();
            }
            Search("");
            Call("ToggleSelectMode", null, null);
            Click(InView()[0], category);
            Assert.Equal(1, Selected());
            Search(other);
            Assert.Single(InView());
            Assert.Equal(0, Selected());
            Search("");
            Assert.Equal(0, Selected());
            Assert.All(Cards(), card => Assert.False(IsPicked(card)));
            Call("ToggleSelectMode", null, null);
            Assert.Equal("", Call("AboutFilesInOtherFolders"));
        }

        CheckPictures(window, history, index);
    }

    /// <summary>Screenshots are loaded while the window does other things, and are found by the index.</summary>
    private static void CheckPictures(SettingsWindow window, HistoryService history, ImageSearchIndexService index)
    {
        object Get(string name) => (typeof(SettingsWindow).GetProperty(name, Any)?.GetValue(window) ?? typeof(SettingsWindow).GetField(name, Any)?.GetValue(window))!;
        object? Call(string name, params object?[] arguments) => typeof(SettingsWindow).GetMethod(name, Any)!.Invoke(window, arguments);

        SynchronizationContext.SetSynchronizationContext(new DispatcherSynchronizationContext(window.Dispatcher));
        var settings = ((SettingsService)Get("_settingsService")).Settings;
        settings.ShowImageSearchBar = true;
        settings.ImageSearchSources = ImageSearchSourceOptions.All;
        settings.AutoIndexImages = false;

        // Where they were saved is a drive that is not there.
        var entries = (List<HistoryEntry>)typeof(HistoryService).GetField("_entries", Any)!.GetValue(history)!;
        for (int i = 0; i < Items; i++)
        {
            var entry = new HistoryEntry { Kind = HistoryKind.Image, FileName = $"shot {i}.png", FilePath = $@"Q:\shots\shot {i}.png", FileSizeBytes = 1, CapturedAt = DateTime.Today.AddMinutes(-i) };
            if (i % 6 == 0)
                entry.UploadError = "failed";
            entries.Add(entry);
            index.UpsertDatabaseRecord_NoLock(new ImageSearchIndexRecord { FilePath = entry.FilePath, OcrText = "hello" });
        }
        typeof(HistoryService).GetMethod("InvalidateFilteredCache", Any)!.Invoke(history, null);

        var stack = (StackPanel)Get("HistoryStack");
        var view = (ScrollViewer)Get("ImagesPanel");
        var search = (System.Windows.Controls.TextBox)Get("ImageSearchBox");
        var filter = (System.Windows.Controls.ComboBox)Get("HistoryUploadFilterCombo");
        IEnumerable<UIElement> Everything() => stack.Children.OfType<WrapPanel>().SelectMany(wrap => wrap.Children.OfType<UIElement>());
        List<Border> Cards() => Everything().OfType<Border>().ToList();
        static string NameOf(Border card) => ((HistoryItemVM)card.Tag).Entry.FileName;
        static bool IsPicked(Border card) => ((HistoryItemVM)card.Tag).SelectionBadge is { Tag: UIElement { Visibility: Visibility.Visible } };
        string[] Picked() => Cards().Where(IsPicked).Select(NameOf).ToArray();
        int Selected() => (int)Call("GetCurrentSelectedHistoryItemCount")!;
        int Listed() => ((IList)Get("_filteredHistoryItems")).Count;
        static void Click(Border card) => card.RaiseEvent(new MouseButtonEventArgs(Mouse.PrimaryDevice, 0, MouseButton.Left) { RoutedEvent = UIElement.MouseLeftButtonUpEvent });
        void WaitUntil(Func<bool> done, string what)
        {
            var giveUp = DateTime.UtcNow.AddSeconds(20);
            while (!done())
            {
                Assert.True(DateTime.UtcNow < giveUp, what);
                Pump();
            }
        }
        // Until the cards near the view are there.
        void Settle()
        {
            Pump();
            WaitUntil(() => !(bool)Get("_historyCardsQueued"), "The cards are not finished.");
            window.UpdateLayout();
        }
        void ScrollTo(double offset)
        {
            view.ScrollToVerticalOffset(offset);
            Settle();
        }
        // Down to the end, however often more is added there. Returns the names of all that could be seen.
        HashSet<string> ScrollThroughEverything()
        {
            var seen = new HashSet<string>();
            ScrollTo(0);
            for (int i = 0; i < 400; i++)
            {
                seen.UnionWith(Cards().Select(NameOf));
                double before = view.VerticalOffset;
                ScrollTo(before + view.ViewportHeight / 2);
                if (view.VerticalOffset <= before)
                    break;
            }
            seen.UnionWith(Cards().Select(NameOf));
            return seen;
        }
        void HistoryChanges(Action change)
        {
            change();
            WaitUntil(() => (bool)Get("_pendingHistoryUiRefresh"), "The change was not noticed.");
            WaitUntil(() => !(bool)Get("_pendingHistoryUiRefresh") && !(bool)Get("_historyRefreshInProgress"), "History was not refreshed.");
            Settle();
        }
        void Search(string text, int found)
        {
            search.Text = text;
            WaitUntil(() => Listed() == found, $"\"{text}\" found {Listed()} and not {found}.");
            Settle();
        }

        ((System.Windows.Controls.ComboBox)Get("HistoryCategoryCombo")).SelectedIndex = 0;
        Call("LoadCurrentHistoryTab", false);
        WaitUntil(() => Cards().Count > 1, "No screenshots are shown.");
        Assert.Equal("\n" + LocalizationService.Translate("Files you saved in other folders stay."), Call("AboutFilesInOtherFolders"));
        history.RecycleClearedFiles = true;
        Assert.Equal("\n" + LocalizationService.Translate("Files you saved in other folders are moved to the Recycle Bin, if their drive has one."), Call("AboutFilesInOtherFolders"));
        history.RecycleClearedFiles = false;

        // What is selected on the screen is what is deleted, also after something else changed history.
        Call("ToggleSelectMode", null, null);
        Click(Cards()[0]);
        HistoryChanges(() => history.SaveColorEntry("112233"));
        Assert.Equal(["shot 0.png"], Picked());
        Click(Cards()[0]);
        Assert.Equal(0, Selected());
        Click(Cards()[1]);
        Assert.Equal(1, Selected());
        Assert.Equal(["shot 1.png"], Picked());

        // A finished upload is shown on its card, which stays selected. The others keep theirs.
        var (other, uploaded) = (Cards()[0], Cards()[1]);
        HistoryChanges(() =>
        {
            var entry = ((HistoryItemVM)uploaded.Tag).Entry;
            entry.UploadUrl = "https://example.com/1";
            history.SaveEntry(entry);
        });
        Assert.Same(other, Cards()[0]);
        Assert.NotSame(uploaded, Cards()[1]);
        Assert.Equal(["shot 1.png"], Picked());

        // Everything can be reached after a search, and what was selected in it is still there.
        Search("shot", Items);
        ScrollTo(3000);
        var middle = Cards()[Cards().Count / 2];
        Click(middle);
        Assert.Equal(2, Selected());
        var name = NameOf(middle);
        Search("", Items);
        Assert.Equal(2, Selected());
        Assert.Equal(Items, ScrollThroughEverything().Count);
        ScrollTo(0);
        Assert.Equal(new[] { "shot 1.png", name }.Order(), Cards().Where(IsPicked).Select(NameOf).Union([name]).Order());

        // What a search hides is not selected any more, also when it is there again.
        Search("shot 299", 1);
        Assert.Equal(0, Selected());
        Click(Assert.Single(Cards()));
        Search("", Items);
        HistoryChanges(() => history.SaveColorEntry("445566"));
        Assert.Equal(1, Selected());
        Assert.Equal(Items, ScrollThroughEverything().Count);
        Assert.Equal(["shot 299.png"], Picked());

        // The same with a filter, which finds few enough to be shown without the list for many.
        void Filter(string tag, int found)
        {
            filter.SelectedItem = filter.Items.OfType<ComboBoxItem>().Single(item => (string)item.Tag == tag);
            WaitUntil(() => Listed() == found, $"{tag} shows {Listed()} and not {found}.");
        }
        Filter("Failed", Items / 6);
        Assert.Equal(0, Selected());
        ScrollTo(0);
        Click(Cards()[0]);
        Assert.Equal(Items / 6, ScrollThroughEverything().Count);
        Filter("All", Items);
        Assert.Equal(1, Selected());
        Assert.Equal(Items, ScrollThroughEverything().Count);

        Call("ToggleSelectMode", null, null);
        Assert.Equal(0, Selected());
        ScrollTo(0);
        Assert.Empty(Picked());
    }

    private static void Pump()
    {
        var frame = new DispatcherFrame();
        // Not when nothing else is waiting: without a screen, animations are drawn again and again.
        var timer = new DispatcherTimer(DispatcherPriority.Normal) { Interval = TimeSpan.FromMilliseconds(10) };
        timer.Tick += (_, _) =>
        {
            timer.Stop();
            frame.Continue = false;
        };
        timer.Start();
        Dispatcher.PushFrame(frame);
    }

    private static IEnumerable<DependencyObject> Descendants(DependencyObject parent)
    {
        for (int i = 0; i < VisualTreeHelper.GetChildrenCount(parent); i++)
        {
            var child = VisualTreeHelper.GetChild(parent, i);
            yield return child;
            foreach (var further in Descendants(child))
                yield return further;
        }
    }
}
