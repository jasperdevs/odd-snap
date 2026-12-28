using System.IO;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using OddSnap.Services;
using OddSnap.UI;
using Xunit;

namespace OddSnap.Desktop.Tests;

/// <summary>The cards of History are made in code, so their texts are easily left in English.</summary>
public sealed class HistoryLanguageTests
{
    [Fact]
    public void ColorsAndCodesAreTranslated() => AppThread.Run(() =>
    {
        AppThread.UseLook(mac: true, dark: false);
        using var settings = AppThread.NewSettings(out var folder);
        settings.Settings.InterfaceLanguage = "de";
        using var history = new HistoryService(Path.Combine(folder, "history"));
        using var index = new ImageSearchIndexService(Path.Combine(folder, "history", "history.db"));
        history.Load();
        index.Load();
        history.SaveColorEntry("12AB34");
        history.SaveColorEntry("nothing");
        history.SaveCodeEntry("12345", "QR_CODE");
        var window = new SettingsWindow(settings, history, index);
        try
        {
            window.Show();
            AppThread.Settle();
            ((RadioButton)window.FindName("HistoryTab")!).IsChecked = true;
            AppThread.Settle();
            var texts = new HashSet<string>();
            foreach (int colorsThenCodes in (int[])[3, 5])
            {
                Inside<ComboBox>(window).First(list => list.Name == "HistoryCategoryCombo").SelectedIndex = colorsThenCodes;
                // The cards that can be seen are made a moment later.
                for (int i = 0; i < 100 && !Inside<Border>(window).Any(card => card.DataContext is ColorHistoryEntry or CodeHistoryEntry && AutomationProperties.GetName(card) is { Length: > 0 }); i++)
                    AppThread.Wait(20);
                AppThread.Settle();
                foreach (var element in Inside<FrameworkElement>(window))
                {
                    texts.Add(AutomationProperties.GetName(element) ?? "");
                    texts.Add(element.ToolTip as string ?? "");
                    texts.Add((element as TextBlock)?.Text ?? "");
                }
            }

            Assert.Contains("Verlaufseintrag: #12AB34", texts);
            Assert.Contains("Vorschau: #12AB34", texts);
            Assert.Contains("Vorschau: ungültige Farbe", texts);
            Assert.Contains(texts, text => text.StartsWith("Ungültige Farbe · ", StringComparison.Ordinal));
            Assert.Contains("QR-Code: Text", texts);
            Assert.Contains(texts, text => text.StartsWith("QR-Code · ", StringComparison.Ordinal));
            Assert.DoesNotContain(texts, text => text.Contains("Color ", StringComparison.Ordinal) || text.Contains("Invalid", StringComparison.Ordinal) || text.Contains("QR Code", StringComparison.Ordinal));
            Assert.StartsWith("Audiodateien (*.wav;", SettingsWindow.AudioFileFilter);
            Assert.EndsWith("|Alle Dateien (*.*)|*.*", SettingsWindow.AudioFileFilter);
        }
        finally
        {
            window.Close();
            LocalizationService.ApplyCurrentCulture("en");
        }
    });

    private static IEnumerable<T> Inside<T>(DependencyObject from) =>
        Enumerable.Range(0, System.Windows.Media.VisualTreeHelper.GetChildrenCount(from)).Select(i => System.Windows.Media.VisualTreeHelper.GetChild(from, i))
            .SelectMany(child => (child is T found ? new[] { found } : []).Concat(Inside<T>(child)));
}
