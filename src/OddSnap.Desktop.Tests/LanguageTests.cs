using System.IO;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using OddSnap.Services;
using OddSnap.UI;
using Xunit;

namespace OddSnap.Desktop.Tests;

/// <summary>Every page and window in every language: nothing may be cut off.</summary>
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
                    cut.AddRange(Cut(window).Select(text => $"{language} {page} {text}"));
                }
            }
        }
        finally
        {
            window.Close();
            LocalizationService.ApplyTo(new TextBlock(), "en");
        }
        Assert.True(cut.Count == 0, string.Join(Environment.NewLine, cut));
    });

    [Theory]
    [InlineData(0.8)]
    [InlineData(1)]
    [InlineData(1.4)]
    public void EveryWindowFitsAtEveryScale(double scale) => AppThread.Run(() =>
    {
        AppThread.UseLook(mac: false, dark: false);
        using var settings = AppThread.NewSettings(out var folder);
        settings.Settings.UiScale = scale;
        var cut = new List<string>();
        try
        {
            UiScale.Set(scale);
            foreach (var language in LocalizationService.Languages.Select(l => l.Code).Where(code => code != "auto"))
            {
                LocalizationService.ApplyCurrentCulture(language);
                foreach (var name in (string[])["Setup", "Tutorial", "Text", "Resize", "Shrink", "Backdrop", "News", "Question", "Recent", "Sticker", "Recording"])
                {
                    var window = WindowLookTests.Open(name, settings, folder);
                    AppThread.Settle();
                    cut.AddRange(Cut(window).Select(text => $"{language} {name} {text}"));
                    for (int page = 2; window is SetupWizard && page <= 4; page++)
                    {
                        ((Button)window.FindName("NextBtn")!).RaiseEvent(new RoutedEventArgs(System.Windows.Controls.Primitives.ButtonBase.ClickEvent));
                        AppThread.Settle();
                        cut.AddRange(Cut(window).Select(text => $"{language} {name} {page} {text}"));
                    }

                    window.Close();
                }
            }
        }
        finally
        {
            UiScale.Set(1);
            LocalizationService.ApplyCurrentCulture("en");
        }
        Assert.True(cut.Count == 0, string.Join(Environment.NewLine, cut));
    });

    private static IEnumerable<string> Cut(Window window)
    {
        foreach (var text in AppThread.Inside<TextBlock>(window))
        {
            if (text.IsVisible && text.Text.Length > 1 && !Path.IsPathRooted(text.Text) && !IsDeviceName(text) && Missing(text) is > 1 and var missing)
                yield return $"{missing:0} \"{text.Text}\"";
        }
    }

    /// <summary>What this computer calls its microphones, speakers and cameras can have any length, and ends in "…".</summary>
    private static bool IsDeviceName(TextBlock text)
    {
        for (var parent = VisualTreeHelper.GetParent(text); parent is not null; parent = VisualTreeHelper.GetParent(parent))
        {
            if (parent is ComboBox box)
                return box.Name is "MicDeviceCombo" or "DesktopAudioDeviceCombo" or "WebcamDeviceCombo";
        }
        return false;
    }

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
            Point start = text.TranslatePoint(default, parent), end = text.TranslatePoint(new Point(text.ActualWidth, text.ActualHeight), parent);
            most = Math.Max(most, Math.Max(-Math.Min(start.X, end.X), Math.Max(start.X, end.X) - parent.ActualWidth));
            if (VisualTreeHelper.GetParent(parent) is not ScrollViewer) // the rest is there after scrolling
                most = Math.Max(most, Math.Max(-start.Y, end.Y - parent.ActualHeight));
        }
        return most;
    }
}
