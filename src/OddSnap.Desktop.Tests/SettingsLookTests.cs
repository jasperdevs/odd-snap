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
}
