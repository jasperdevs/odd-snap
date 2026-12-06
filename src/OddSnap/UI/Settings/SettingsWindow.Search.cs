using System.Reflection;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Threading;
using OddSnap.Models;
using OddSnap.Services;

namespace OddSnap.UI;

// Settings search: indexes every setting on every page and tab, and jumps straight to it.
public partial class SettingsWindow
{
    /// <param name="Tab">Navigation item of the page.</param>
    /// <param name="Target">The setting's own card, so the jump lands on it and not on its group.</param>
    private sealed record SearchEntry(
        System.Windows.Controls.RadioButton Tab,
        string PageTitle,
        FrameworkElement Target,
        string Title,
        string Description,
        string Section)
    {
        // Found by its English wording and by the current language, whichever is typed.
        private readonly string[] _titles = Variants(Title);
        private readonly string[] _details = [.. Variants(Description), .. Variants(Section), .. Variants(PageTitle)];

        public string DisplayTitle => LocalizationService.Translate(LocalizationService.ToSourceKey(Title));
        public int Score(string query) => SettingsSearchMatcher.Score(query, _titles, _details);

        private static string[] Variants(string text)
        {
            if (string.IsNullOrWhiteSpace(text))
                return [];

            var source = LocalizationService.ToSourceKey(text);
            return [.. new[] { text, source, LocalizationService.Translate(source) }.Where(value => value.Length > 0).Distinct()];
        }
    }

    private List<SearchEntry>? _searchIndex;
    private Border? _flashedCard;
    private DispatcherTimer? _flashTimer;

    private void InitializeSidebarIdentity()
    {
        var info = Assembly.GetExecutingAssembly()
            .GetCustomAttribute<AssemblyInformationalVersionAttribute>()?.InformationalVersion;
        if (!string.IsNullOrEmpty(info))
        {
            int plus = info.IndexOf('+');
            if (plus > 0) info = info[..plus];
            SidebarVersionText.Text = "v" + info;
        }
        SidebarLogo.Source = ThemedLogo.Square(30);

        // Close the results popup when the user clicks anywhere outside it.
        PreviewMouseDown += (_, e) =>
        {
            if (!SettingsSearchPopup.IsOpen)
                return;
            if (e.OriginalSource is DependencyObject d && IsWithinSearchUi(d))
                return;
            SettingsSearchPopup.IsOpen = false;
        };
    }

    private bool IsWithinSearchUi(DependencyObject d)
    {
        try
        {
            if (d is Visual or System.Windows.Media.Media3D.Visual3D)
                return SettingsSearchBox.IsAncestorOf(d) || ReferenceEquals(d, SettingsSearchBox)
                    || SettingsSearchResults.IsAncestorOf(d) || ReferenceEquals(d, SettingsSearchResults);
        }
        catch
        {
            // Different visual tree roots throw; treat as outside.
        }
        return false;
    }

    // ─── Index ───────────────────────────────────────────────────────

    private void InvalidateSearchIndex() => _searchIndex = null;

    private List<SearchEntry> BuildSearchIndex()
    {
        var index = new List<SearchEntry>(160);
        var titleStyle = TryFindResource("SettingTitle") as Style;
        var descriptionStyle = TryFindResource("SettingDescription") as Style;
        var sectionStyle = TryFindResource("SectionLabel") as Style;

        foreach (var (tab, page, panel) in EnumerateSearchPages())
        {
            string section = "";
            index.Add(new SearchEntry(tab, page, panel, page, "", ""));
            foreach (var text in EnumerateLogicalDescendants(panel).OfType<TextBlock>())
            {
                var value = GetText(text);
                if (value.Length == 0)
                    continue;

                if (ReferenceEquals(text.Style, sectionStyle))
                {
                    section = value;
                }
                else if (ReferenceEquals(text.Style, titleStyle))
                {
                    var description = (text.Parent as System.Windows.Controls.Panel)?.Children.OfType<TextBlock>()
                        .FirstOrDefault(sibling => ReferenceEquals(sibling.Style, descriptionStyle));
                    index.Add(new SearchEntry(tab, page, FindSettingCard(text), value, description is null ? "" : GetText(description), section));
                }
            }
        }

        // Tool rows are built in code, each tagged with its tool.
        var tools = ToolDef.AllToolbarItems().Concat(ToolDef.HotkeyOnlyActions).ToDictionary(tool => tool.Id, StringComparer.OrdinalIgnoreCase);
        foreach (var row in new[] { ToolbarPinnedList, ToolbarMoreList, OtherShortcutsList }.SelectMany(list => list.Children.OfType<Border>()))
        {
            if (row.Tag is string id && tools.TryGetValue(id, out var tool))
                index.Add(new SearchEntry(HotkeysTab, "Tools", row, tool.Label, "Keyboard shortcuts", "Toolbar"));
        }

        return index;
    }

    /// <summary>Text of a block, including one made of runs and links.</summary>
    private static string GetText(TextBlock block)
        => (string.IsNullOrEmpty(block.Text)
            ? new System.Windows.Documents.TextRange(block.ContentStart, block.ContentEnd).Text
            : block.Text).Trim();

    private FrameworkElement FindSettingCard(FrameworkElement element)
    {
        var cardStyle = TryFindResource("SettingCard") as Style;
        for (DependencyObject? current = element; current is not null; current = LogicalTreeHelper.GetParent(current))
        {
            if (current is Wpf.Ui.Controls.CardAction action)
                return action;
            if (current is Border border && ReferenceEquals(border.Style, cardStyle))
                return border;
        }

        return element;
    }

    private IEnumerable<(System.Windows.Controls.RadioButton Tab, string Page, FrameworkElement Panel)> EnumerateSearchPages()
    {
        yield return (SettingsTab, "General", SettingsPanel);
        yield return (ToastTab, "Toast", ToastPanel);
        yield return (HotkeysTab, "Tools", HotkeysPanel);
        yield return (CaptureTab, "Capture", CapturePanel);
        yield return (RecordingTab, "Recording", RecordingPanel);
        yield return (OcrTab, "OCR", OcrPanel);
        yield return (StickersTab, "Stickers", StickerSettingsPanel);
        yield return (HistoryTab, "History", HistorySettingsView);
        yield return (UploadsTab, "Uploads", UploadsPanel);
        yield return (AboutTab, "About", AboutPanel);
    }

    private static IEnumerable<DependencyObject> EnumerateLogicalDescendants(DependencyObject root)
    {
        foreach (var child in LogicalTreeHelper.GetChildren(root))
        {
            if (child is not DependencyObject d)
                continue;
            yield return d;
            foreach (var g in EnumerateLogicalDescendants(d))
                yield return g;
        }
    }

    // ─── Search box ──────────────────────────────────────────────────

    private void SettingsSearchBox_TextChanged(object sender, TextChangedEventArgs e)
    {
        var query = SettingsSearchBox.Text?.Trim() ?? "";

        if (query.Length < 2)
        {
            SettingsSearchPopup.IsOpen = false;
            return;
        }

        _searchIndex ??= BuildSearchIndex();

        var matches = _searchIndex
            .Where(entry => !IsHiddenRow(entry))
            .Select(entry => (Entry: entry, Score: entry.Score(query)))
            .Where(match => match.Score > 0)
            .OrderByDescending(match => match.Score)
            .Select(match => match.Entry)
            .DistinctBy(entry => (entry.Title, entry.PageTitle))
            .Take(8)
            .ToList();

        SettingsSearchResults.Items.Clear();
        foreach (var m in matches)
            SettingsSearchResults.Items.Add(CreateSearchResultItem(m));

        if (matches.Count == 0)
        {
            var none = new TextBlock
            {
                Text = LocalizationService.Translate(_settingsService.Settings.InterfaceLanguage, "No matching settings"),
                FontSize = 12,
                Margin = new Thickness(10, 8, 10, 8),
            };
            none.SetResourceReference(TextBlock.ForegroundProperty, "ThemeMutedBrush");
            SettingsSearchResults.Items.Add(new ListBoxItem { Content = none, IsEnabled = false });
        }

        SettingsSearchPopup.IsOpen = true;
    }

    private ListBoxItem CreateSearchResultItem(SearchEntry entry)
    {
        var title = new TextBlock
        {
            Text = entry.DisplayTitle,
            FontSize = 14,
            TextTrimming = TextTrimming.CharacterEllipsis,
            FontFamily = new System.Windows.Media.FontFamily(LocalizationService.UiFontStack()),
        };
        title.SetResourceReference(TextBlock.ForegroundProperty, "ThemeTextPrimaryBrush");

        var page = new TextBlock
        {
            Text = entry.Section.Length == 0 || entry.Title == entry.PageTitle
                ? LocalizationService.Translate(entry.PageTitle)
                : $"{LocalizationService.Translate(entry.PageTitle)} > {LocalizationService.Translate(LocalizationService.ToSourceKey(entry.Section))}",
            FontSize = 12,
            Margin = new Thickness(0, 1, 0, 0),
            FontFamily = new System.Windows.Media.FontFamily(LocalizationService.UiFontStack()),
        };
        page.SetResourceReference(TextBlock.ForegroundProperty, "ThemeTextSecondaryBrush");

        var panel = new StackPanel();
        panel.Children.Add(title);
        panel.Children.Add(page);

        var item = new ListBoxItem { Content = panel, Tag = entry };
        System.Windows.Automation.AutomationProperties.SetName(item, $"{title.Text}, {page.Text}");
        return item;
    }

    private void SettingsSearchBox_PreviewKeyDown(object sender, System.Windows.Input.KeyEventArgs e)
    {
        switch (e.Key)
        {
            case Key.Escape:
                SettingsSearchBox.Text = "";
                SettingsSearchPopup.IsOpen = false;
                e.Handled = true;
                break;
            case Key.Down when SettingsSearchPopup.IsOpen && SettingsSearchResults.Items.Count > 0:
                SettingsSearchResults.SelectedIndex = 0;
                ((ListBoxItem)SettingsSearchResults.Items[0]).Focus();
                e.Handled = true;
                break;
            case Key.Enter when SettingsSearchPopup.IsOpen:
                if (SettingsSearchResults.Items.Count > 0 &&
                    SettingsSearchResults.Items[0] is ListBoxItem { Tag: SearchEntry first })
                    NavigateToSearchResult(first);
                e.Handled = true;
                break;
        }
    }

    private void SettingsSearchResults_MouseUp(object sender, MouseButtonEventArgs e)
    {
        if (e.OriginalSource is DependencyObject src &&
            ItemsControl.ContainerFromElement(SettingsSearchResults, src) is ListBoxItem { Tag: SearchEntry entry })
            NavigateToSearchResult(entry);
    }

    private void SettingsSearchResults_PreviewKeyDown(object sender, System.Windows.Input.KeyEventArgs e)
    {
        switch (e.Key)
        {
            case Key.Enter when SettingsSearchResults.SelectedItem is ListBoxItem { Tag: SearchEntry entry }:
                NavigateToSearchResult(entry);
                e.Handled = true;
                break;
            case Key.Escape:
                SettingsSearchPopup.IsOpen = false;
                SettingsSearchBox.Focus();
                e.Handled = true;
                break;
        }
    }

    // ─── Navigation + highlight ──────────────────────────────────────

    private void NavigateToSearchResult(SearchEntry entry)
    {
        SettingsSearchPopup.IsOpen = false;
        SettingsSearchBox.Text = "";

        SelectMainTab(entry.Tab);
        RevealTarget(entry.Target);
        // Let the newly visible panel lay out before scrolling to the target.
        Dispatcher.BeginInvoke(DispatcherPriority.ContextIdle, () =>
        {
            entry.Target.BringIntoView();
            if (entry.Target is Border card)
                FlashCard(card);
            // Continue from the setting with the keyboard, not from the search box.
            if (entry.Target is not ScrollViewer)
                entry.Target.MoveFocus(new TraversalRequest(FocusNavigationDirection.First));
        });
    }

    /// <summary>Opens the tab or expander a setting is inside of.</summary>
    private void RevealTarget(DependencyObject target)
    {
        for (DependencyObject? current = target; current is not null; current = LogicalTreeHelper.GetParent(current))
        {
            if (ReferenceEquals(current, HistorySettingsView))
                HistorySettingsSubTab.IsChecked = true;
            else if (ReferenceEquals(current, AiRedirectUploadsPanel))
                UploadAiRedirectsSubTab.IsChecked = true;
            else if (ReferenceEquals(current, ImageUploadsPanel))
                UploadImagesSubTab.IsChecked = true;
            else if (current is Expander expander)
                expander.IsExpanded = true;
        }
    }

    /// <summary>
    /// True for a row that does not apply right now, such as JPG quality while saving as PNG. Tabs and
    /// pages are hidden too when they are not open, but a result can open those.
    /// </summary>
    private bool IsHiddenRow(SearchEntry entry)
    {
        for (DependencyObject? current = entry.Target; current is not null; current = LogicalTreeHelper.GetParent(current))
        {
            if (current is ScrollViewer || ReferenceEquals(current, AiRedirectUploadsPanel) || ReferenceEquals(current, ImageUploadsPanel))
                return false;
            if (current is UIElement { Visibility: not Visibility.Visible })
                return true;
        }

        return false;
    }

    private void FlashCard(Border card)
    {
        // Restore any previous flash before starting a new one.
        _flashTimer?.Stop();
        _flashedCard?.ClearValue(Border.BackgroundProperty);
        _flashedCard?.ClearValue(Border.BorderBrushProperty);

        _flashedCard = card;
        card.SetResourceReference(Border.BorderBrushProperty, "AccentFillColorDefaultBrush");

        _flashTimer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(1200) };
        _flashTimer.Tick += (_, _) =>
        {
            _flashTimer!.Stop();
            _flashedCard?.ClearValue(Border.BackgroundProperty);
            _flashedCard?.ClearValue(Border.BorderBrushProperty);
            _flashedCard = null;
        };
        _flashTimer.Start();
    }
}
