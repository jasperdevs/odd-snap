using System.Windows;
using System.Windows.Controls;
using OddSnap.Services;
using OddSnap.UI;
using OddSnap.UI.Controls;
using Xunit;

namespace OddSnap.Desktop.Tests;

public class SettingsLookTests
{
    [Theory]
    [InlineData(true, true)]
    [InlineData(true, false)]
    [InlineData(false, true)]
    [InlineData(false, false)]
    public void EveryPageOfTheSettingsOpens(bool mac, bool dark) => AppThread.Run(() =>
    {
        AppThread.UseLook(mac, dark);
        using var settings = AppThread.NewSettings(out var folder);
        using var history = new HistoryService(Path.Combine(folder, "history"));
        using var index = new ImageSearchIndexService(Path.Combine(folder, "history", "history.db"));
        history.Load();
        index.Load();
        var window = new SettingsWindow(settings, history, index);
        window.Show();
        AppThread.Settle();
        string look = (mac ? "mac" : "linux") + (dark ? "-dark" : "-light");
        foreach (var tab in ((Panel)window.FindName("NavItems")!).Children.OfType<RadioButton>().ToList())
        {
            tab.IsChecked = true;
            AppThread.Settle();
            AppThread.Save(window, $"{look}-{tab.Name}");
            Assert.Contains(((Panel)window.FindName("PageHost")!).Children.OfType<FrameworkElement>(), page => page is LazyPage or ScrollViewer && page.IsVisible && page.RenderSize.Height > 100);
        }

        window.Close();
    });

    /// <summary>The hint is written on the box and shown by a text inside it: only one of them is translated.</summary>
    [Theory]
    [InlineData("en", "Find a setting", "Search screenshots", "Search text captures")]
    [InlineData("de", "Einstellung suchen", "Screenshots suchen", "Textaufnahmen suchen")]
    public void SearchHintsAreTranslatedAndFollow(string language, string setting, string pictures, string texts) => AppThread.Run(() =>
    {
        AppThread.UseLook(mac: true, dark: true);
        using var settings = AppThread.NewSettings(out var folder);
        settings.Settings.InterfaceLanguage = language;
        using var history = new HistoryService(Path.Combine(folder, "history"));
        using var index = new ImageSearchIndexService(Path.Combine(folder, "history", "history.db"));
        history.Load();
        index.Load();
        history.SaveOcrEntry("A text");
        var window = new SettingsWindow(settings, history, index);
        try
        {
            window.Show();
            ((RadioButton)window.FindName("HistoryTab")!).IsChecked = true;
            AppThread.Settle();
            Assert.Equal(setting, Shown("SettingsSearchBox"));
            Assert.Equal(pictures, Shown("ImageSearchBox"));

            Inside<ComboBox>(window).First(list => list.Name == "HistoryCategoryCombo").SelectedIndex = 1;
            AppThread.Settle();
            Assert.Equal(texts, Shown("ImageSearchBox"));
        }
        finally
        {
            window.Close();
            LocalizationService.ApplyTo(new TextBlock(), "en");
        }

        string Shown(string name)
        {
            var box = Inside<Wpf.Ui.Controls.TextBox>(window).First(box => box.Name == name);
            var hint = Inside<TextBlock>(box).First(text => text.Name == "Hint").Text;
            Assert.Equal(box.PlaceholderText, hint);
            return hint;
        }
    });

    private static IEnumerable<T> Inside<T>(DependencyObject from) =>
        Enumerable.Range(0, System.Windows.Media.VisualTreeHelper.GetChildrenCount(from)).Select(i => System.Windows.Media.VisualTreeHelper.GetChild(from, i))
            .SelectMany(child => (child is T found ? new[] { found } : []).Concat(Inside<T>(child)));
}
