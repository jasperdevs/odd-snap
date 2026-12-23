using System.Diagnostics;
using System.IO;
using System.Text.RegularExpressions;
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
/// A small message in the corner, once after an update. It has the same notes as the release on GitHub, which come from
/// docs/CHANGELOG.md. An update without notes shows nothing.
/// </summary>
internal sealed partial class WhatsNewWindow : Window
{
    private const string Website = "https://getoddsnap.com/";
    private const string Issues = "https://github.com/jasperdevs/odd-snap/issues/new/choose";

    internal WhatsNewWindow(IReadOnlyList<string> notes, SettingsService settings)
    {
        Title = T("What's new in OddSnap");
        Width = 440;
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
        var title = new TextBlock { Text = Title, FontSize = 18, FontWeight = FontWeights.SemiBold, TextWrapping = TextWrapping.Wrap, VerticalAlignment = VerticalAlignment.Center };
        AutomationProperties.SetHeadingLevel(title, AutomationHeadingLevel.Level1);
        DockPanel.SetDock(logo, Dock.Left);
        var layout = new StackPanel();
        layout.Children.Add(new DockPanel { Margin = new Thickness(0, 0, 0, 14), Children = { logo, title } });

        var list = new StackPanel { Margin = new Thickness(0, 0, 12, 0) };
        foreach (var note in notes)
        {
            var dot = new TextBlock { Text = "•", FontSize = 14, Width = 16 };
            DockPanel.SetDock(dot, Dock.Left);
            list.Children.Add(new DockPanel
            {
                Margin = new Thickness(0, 0, 0, 6),
                Children = { dot, new TextBlock { Text = note, FontSize = 14, TextWrapping = TextWrapping.Wrap } },
            });
        }

        layout.Children.Add(new ScrollViewer { MaxHeight = 260, VerticalScrollBarVisibility = ScrollBarVisibility.Auto, Content = list });

        var report = new System.Windows.Documents.Hyperlink(new System.Windows.Documents.Run(T("Report bugs or request features")));
        report.SetResourceReference(System.Windows.Documents.TextElement.ForegroundProperty, "TextFillColorPrimaryBrush");
        report.Click += (_, _) => Open(Issues);
        layout.Children.Add(new TextBlock(report) { FontSize = 14, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(16, 6, 0, 0) });

        var hide = new Button { Content = T("Don't show again"), Margin = new Thickness(8, 8, 0, 0) };
        hide.Click += (_, _) =>
        {
            settings.Settings.ShowNewsAfterUpdate = false;
            settings.Save();
            Close();
        };
        var website = new Button { Content = T("Website"), MinWidth = 84, Margin = new Thickness(8, 8, 0, 0) };
        website.Click += (_, _) => { Open(Website); Close(); };
        var close = new Button { Content = T("Close"), Appearance = ControlAppearance.Primary, MinWidth = 84, IsCancel = true, Margin = new Thickness(8, 8, 0, 0) };
        close.Click += (_, _) => Close();
        layout.Children.Add(new WrapPanel
        {
            HorizontalAlignment = System.Windows.HorizontalAlignment.Right,
            Margin = new Thickness(0, 6, 0, 0),
            Children = { hide, website, close },
        });

        var content = new Border { Padding = new Thickness(20), Child = layout };
        Content = content;
        UiScale.ApplyToWindow(this, content, scaleWindowBounds: false);
        SizeChanged += (_, _) => PutInCorner();
        Loaded += (_, _) => PutInCorner();
    }

    /// <summary>The notes that came with this version, one for each line, without the marks that GitHub turns into links and code.</summary>
    internal static IReadOnlyList<string> ReadNotes()
    {
        using var stream = typeof(WhatsNewWindow).Assembly.GetManifestResourceStream("CHANGELOG.md");
        if (stream is null)
            return [];

        using var reader = new StreamReader(stream);
        return ParseNotes(reader.ReadToEnd());
    }

    internal static IReadOnlyList<string> ParseNotes(string text) =>
        [.. text.Split('\n').Select(line => line.Trim()).Where(line => line.StartsWith("- ", StringComparison.Ordinal))
            .Select(line => Link().Replace(line[2..], "$1").Replace("`", "").Replace("**", ""))];

    /// <summary>
    /// Whether to show it on this start. Someone new has seen nothing older, so nothing is new for them, and a game
    /// is not interrupted: then it comes at the next start. Turned off, a version counts as seen, so turning it on again
    /// does not bring up old news.
    /// </summary>
    internal static bool IsDue(AppSettings settings, string version, bool isNewHere, bool gameIsOpen)
    {
        if (settings.LastNewsSeen == version || (!isNewHere && gameIsOpen && settings.ShowNewsAfterUpdate))
            return false;

        settings.LastNewsSeen = version;
        return !isNewHere && settings.ShowNewsAfterUpdate;
    }

    [GeneratedRegex(@"\[([^\]]+)\]\([^)]+\)")]
    private static partial Regex Link();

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
