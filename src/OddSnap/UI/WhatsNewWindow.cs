using System.Diagnostics;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using OddSnap.Helpers;
using OddSnap.Models;
using OddSnap.Services;
using Wpf.Ui.Controls;
using Button = Wpf.Ui.Controls.Button;
using Image = System.Windows.Controls.Image;
using TextBlock = System.Windows.Controls.TextBlock;

namespace OddSnap.UI;

/// <summary>
/// A small message in the corner, once after an update. It shows the notes of the release on GitHub (ReleaseNotes). An update
/// without notes shows nothing.
/// </summary>
internal sealed class WhatsNewWindow : Window
{
    private const string Website = "https://getoddsnap.com/";
    private const string Issues = "https://github.com/jasperdevs/odd-snap/issues/new/choose";

    internal WhatsNewWindow(IReadOnlyList<ReleaseNote> notes, SettingsService settings)
    {
        Title = T("What's new in OddSnap");
        Width = Sizes.DialogWidth;
        SizeToContent = SizeToContent.Height;
        ResizeMode = ResizeMode.NoResize;
        ShowInTaskbar = false;
        ShowActivated = false; // it must not take the keyboard from what someone is doing
        Topmost = true;
        WindowStartupLocation = WindowStartupLocation.Manual;
        FontFamily = UiChrome.UiFontFamily;
        OddSnapWindowChrome.Apply(this);
        SetResourceReference(ForegroundProperty, "TextFillColorPrimaryBrush");

        var logo = new Image { Source = AppLogo.Picture, Width = 32, Height = 32, Margin = new Thickness(0, 0, 12, 0) };
        var title = new TextBlock { Text = Title, FontSize = Sizes.Subtitle, FontWeight = FontWeights.SemiBold, TextWrapping = TextWrapping.Wrap, VerticalAlignment = VerticalAlignment.Center };
        AutomationProperties.SetHeadingLevel(title, AutomationHeadingLevel.Level1);
        DockPanel.SetDock(logo, Dock.Left);
        var layout = new StackPanel();
        layout.Children.Add(new DockPanel { Margin = new Thickness(0, 0, 0, 16), Children = { logo, title } });

        var list = new StackPanel { Margin = new Thickness(0, 0, 12, 0) };
        foreach (var note in notes)
        {
            var text = new TextBlock { FontSize = 14, TextWrapping = TextWrapping.Wrap };
            if (note.IsHeading)
            {
                text.Text = note.Text;
                text.FontWeight = FontWeights.SemiBold;
                text.Margin = new Thickness(0, list.Children.Count == 0 ? 0 : 8, 0, 8);
                AutomationProperties.SetHeadingLevel(text, AutomationHeadingLevel.Level2);
                list.Children.Add(text);
                continue;
            }

            if (note.Label.Length > 0)
                text.Inlines.Add(new System.Windows.Documents.Run(note.Label + " ") { FontWeight = FontWeights.SemiBold });
            text.Inlines.Add(new System.Windows.Documents.Run(note.Text));
            var dot = new TextBlock { Text = "•", FontSize = 14, Width = 16 };
            DockPanel.SetDock(dot, Dock.Left);
            list.Children.Add(new DockPanel { Margin = new Thickness(0, 0, 0, 8), Children = { dot, text } });
        }

        layout.Children.Add(new ScrollViewer { MaxHeight = 260, VerticalScrollBarVisibility = ScrollBarVisibility.Auto, Content = list });

        var report = new System.Windows.Documents.Hyperlink(new System.Windows.Documents.Run(T("Report bugs or request features")));
        report.SetResourceReference(System.Windows.Documents.TextElement.ForegroundProperty, "TextFillColorPrimaryBrush");
        report.Click += (_, _) => Open(Issues);
        layout.Children.Add(new TextBlock(report) { FontSize = 14, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(16, 8, 0, 0) });

        var hide = WindowParts.Answer("Don't show again", () =>
        {
            settings.Settings.ShowNewsAfterUpdate = false;
            settings.Save();
            Close();
        });
        var website = WindowParts.Answer("Website", () => { Open(Website); Close(); });
        var close = WindowParts.Answer("Close", Close, does: true, cancels: true);
        hide.Margin = website.Margin = close.Margin = new Thickness(8, 8, 0, 0);
        // Not the row of other windows: these texts are long in some languages, and may need a second line.
        var answers = new WrapPanel { HorizontalAlignment = System.Windows.HorizontalAlignment.Right, Margin = new Thickness(0, 12, 0, 0) };
        foreach (var answer in WindowParts.InOrder(hide, website, close))
            answers.Children.Add(answer);
        layout.Children.Add(answers);

        var content = new Border { Padding = new Thickness(24, 20, 24, 20), Child = layout };
        Content = content;
        LocalizationService.SetIsLeftToRight(list, true); // the notes are in English
        LocalizationService.ApplyTo(this);
        UiScale.ApplyToWindow(this, content, scaleWindowBounds: false);
        SizeChanged += (_, _) => PutInCorner();
        Loaded += (_, _) => PutInCorner();
    }

    /// <summary>
    /// Whether to show it on this start. Someone new has seen nothing older, so nothing is new for them, and a game
    /// is not interrupted: then it comes at the next start. Turned off, a version counts as seen, so turning it on again
    /// does not bring up old news. Otherwise it only counts as seen once its notes are here.
    /// </summary>
    internal static bool IsDue(AppSettings settings, string version, bool isNewHere, bool gameIsOpen)
    {
        if (settings.LastNewsSeen == version)
            return false;

        if (!isNewHere && settings.ShowNewsAfterUpdate)
            return !gameIsOpen;

        settings.LastNewsSeen = version;
        return false;
    }

    private void PutInCorner()
    {
        var area = WindowPlacement.WorkAreaOf(this);
        WindowPlacement.Put(this, area.Right - ActualWidth - 16, area.Bottom - ActualHeight - 16);
    }

    private static void Open(string address)
    {
        try
        {
            using var _ = Process.Start(new ProcessStartInfo(address) { UseShellExecute = true });
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError("whats-new.open", ex);
        }
    }

    private static string T(string text) => LocalizationService.Translate(text);
}
