using System.IO;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using OddSnap.Services;
using OddSnap.UI;
using Xunit;

namespace OddSnap.Desktop.Tests;

/// <summary>Every page in every language: nothing may be cut off at the side.</summary>
public sealed class LanguageTests
{
    private static readonly string[] Pages = ["SettingsTab", "ToastTab", "HotkeysTab", "CaptureTab", "RecordingTab", "OcrTab", "StickersTab", "HistoryTab", "UploadsTab", "AboutTab"];

    [Fact]
    public void EveryTextFits() => AppThread.Run(() =>
    {
        AppThread.UseLook(mac: false, dark: false); // its texts have the least room, and it is four times as fast as the look of a Mac
        using var settings = AppThread.NewSettings(out var folder);
        using var history = new HistoryService(Path.Combine(folder, "history"));
        using var index = new ImageSearchIndexService(Path.Combine(folder, "history", "history.db"));
        history.Load();
        index.Load();
        var window = new SettingsWindow(settings, history, index);
        var cut = new List<string>();
        try
        {
            window.Show();
            AppThread.Settle();
            foreach (var language in LocalizationService.Languages.Select(l => l.Code).Where(code => code != "auto"))
            {
                settings.Settings.InterfaceLanguage = language;
                LocalizationService.ApplyTo(window, language);
                foreach (var page in Pages)
                {
                    ((RadioButton)window.FindName(page)!).IsChecked = true;
                    AppThread.Settle();
                    foreach (var text in AppThread.Inside<TextBlock>(window))
                    {
                        if (text.IsVisible && text.Text.Length > 1 && Missing(text) is > 1 and var missing)
                            cut.Add($"{language} {page} {missing:0} \"{text.Text}\"");
                    }
                }
            }
        }
        finally
        {
            window.Close();
            LocalizationService.ApplyTo(new TextBlock(), "en");
        }
        Assert.Empty(cut);
    });

    /// <summary>How much of the text is outside of what it is in.</summary>
    private static double Missing(TextBlock text)
    {
        double most = 0;
        if (text.TextWrapping == TextWrapping.NoWrap)
        {
            var whole = new TextBlock { Text = text.Text, FontSize = text.FontSize, FontFamily = text.FontFamily, FontWeight = text.FontWeight, FontStyle = text.FontStyle, FlowDirection = text.FlowDirection };
            whole.Measure(new Size(double.PositiveInfinity, double.PositiveInfinity));
            most = whole.DesiredSize.Width - text.ActualWidth;
        }
        for (var parent = VisualTreeHelper.GetParent(text) as FrameworkElement; parent is not null and not ScrollViewer; parent = VisualTreeHelper.GetParent(parent) as FrameworkElement)
        {
            if (parent is Canvas || parent.ActualWidth == 0)
                break;
            double left = text.TranslatePoint(default, parent).X, right = text.TranslatePoint(new Point(text.ActualWidth, 0), parent).X;
            most = Math.Max(most, Math.Max(-Math.Min(left, right), Math.Max(left, right) - parent.ActualWidth));
        }
        return most;
    }
}
