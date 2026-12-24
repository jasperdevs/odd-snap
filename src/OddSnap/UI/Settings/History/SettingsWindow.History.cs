using System.Drawing;
using System.IO;
using System.Linq;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using OddSnap.Helpers;
using OddSnap.Models;
using OddSnap.Services;
using Image = System.Windows.Controls.Image;
using WpfPoint = System.Windows.Point;

namespace OddSnap.UI;

public partial class SettingsWindow
{
    private bool _selectMode;
    private List<HistoryItemVM> _historyItems = new();
    private List<HistoryItemVM> _filteredHistoryItems = new();
    private List<HistoryItemVM> _gifItems = new();
    private List<HistoryItemVM> _stickerItems = new();
    private IReadOnlyList<HistoryEntry> _allImageHistoryEntries = Array.Empty<HistoryEntry>();
    private List<HistoryItemVM> _allHistoryItems = new();
    private Dictionary<string, HistoryItemVM> _allHistoryItemsByPath = new(StringComparer.OrdinalIgnoreCase);
    private List<HistoryItemVM> _allGifItems = new();
    private List<HistoryItemVM> _allStickerItems = new();
    // By path, because the items are made again when history changes.
    private readonly HashSet<string> _selectedFiles = new(StringComparer.OrdinalIgnoreCase);
    private List<HistoryItemVM> _filteredGifItems = new();
    private List<HistoryItemVM> _filteredStickerItems = new();
    private bool _mediaHistoryCacheReady;
    private string? _mediaHistoryCacheKey;
    private bool _stickerHistoryCacheReady;
    private string? _stickerHistoryCacheKey;
    private string _imageSearchQuery = "";
    private bool _suppressImageSearchSourceEvents;
    private CancellationTokenSource? _searchFilterCts;
    private int _searchFilterVersion;
    private string _lastImmediateSearchQuery = "";
    private ImageSearchSourceOptions _lastImmediateSearchSources = ImageSearchSourceOptions.None;
    private bool _lastImmediateSearchExactMatch;
    private List<HistoryItemVM> _lastImmediateSearchResults = new();
    private int _historyRenderCount;
    private int _gifRenderCount;
    private int _stickerRenderCount;
    private bool _imageSearchRowAutoHidden;
    private bool _suppressHistorySearchBoxTextEvents;
    private const int HistoryInitialPageSize = 18;
    private const int ImageHistoryPageSize = HistoryInitialPageSize;
    private const int HistoryAppendPageSize = 18;
    private const int HistoryLookaheadCount = 6;
    private const int TextHistorySearchCacheLimit = 10_000;
    private const int HistoryVirtualizationThreshold = 120;
    private const double HistoryCardMargin = 3d;
    private const double HistoryCardPreferredWidth = 168d;
    private const double HistoryCardMinWidth = 148d;
    private const double HistoryCardMaxWidth = 220d;
    private const double HistoryCardHorizontalGap = HistoryCardMargin * 2d;
    private const double HistoryCardFullWidth = HistoryCardPreferredWidth + HistoryCardHorizontalGap;
    private const double HistoryCardImageAspectRatio = 100d / HistoryCardPreferredWidth;
    private const double HistoryVirtualRowHeight = 156d;
    private const int HistoryVirtualRowBuffer = 3;
    private const int HistoryPrefetchRowBuffer = 2;
    private const int HistoryPrefetchLimit = 24;
    private bool _useVirtualizedImageHistory;
    private bool _imageHistoryLoadFailed;
    private int _virtualizedHistoryColumns = 1;
    private int _virtualizedHistoryStartIndex = -1;
    private int _virtualizedHistoryEndIndex = -1;
    private Border? _historyTopSpacer;
    private Border? _historyBottomSpacer;
    private WrapPanel? _historyVirtualizedPanel;
    private readonly Dictionary<OcrHistoryEntry, string> _ocrSearchTextCache = new();
    private readonly Dictionary<ColorHistoryEntry, string> _colorSearchTextCache = new();
    private readonly Dictionary<CodeHistoryEntry, string> _codeSearchTextCache = new();

    // Only for a list that is complete. Without a search or filter it grows while scrolling, below its dates.
    private bool ShouldUseVirtualizedImageHistory(IReadOnlyCollection<HistoryItemVM> items)
        => items.Count >= HistoryVirtualizationThreshold && !IsBrowsingImageHistory();

    private bool IsBrowsingImageHistory()
        => !IsHistoryUploadFilterActive() &&
           (!_settingsService.Settings.ShowImageSearchBar ||
            string.IsNullOrWhiteSpace(_imageSearchQuery) ||
            _settingsService.Settings.ImageSearchSources == ImageSearchSourceOptions.None);

    private void ShowHistoryEmptyState(string title, string detail, bool showRetry = false)
    {
        // Translate here rather than at each call site: every caller passes a
        // plain English literal, and this is the single choke point.
        title = LocalizationService.Translate(title);
        detail = LocalizationService.Translate(detail);
        HistoryEmptyTitle.Text = title;
        HistoryEmptyTitle.ToolTip = title;
        AutomationProperties.SetHelpText(HistoryEmptyTitle, title);
        HistoryEmptyLabel.Text = detail;
        HistoryEmptyLabel.ToolTip = detail;
        AutomationProperties.SetHelpText(HistoryEmptyLabel, detail);
        HistoryEmptyRetryButton.Visibility = showRetry ? Visibility.Visible : Visibility.Collapsed;
        HistoryEmptyText.Visibility = Visibility.Visible;
    }
    private void HideHistoryEmptyState()
    {
        HistoryEmptyRetryButton.Visibility = Visibility.Collapsed;
        HistoryEmptyText.Visibility = Visibility.Collapsed;
    }

    private void HistoryEmptyRetryButton_Click(object sender, RoutedEventArgs e)
    {
        if (_historyLoadInProgress)
            return;

        _ = LoadHistoryAsync();
    }

    private bool TryRefreshLoadedImageHistoryIncrementally()
    {
        if (!_historyImageCacheReady || _historyLoadInProgress || _pendingHistoryDiskRefresh)
            return false;

        // As many as before: a list that a search has completed does not become shorter.
        RefreshMaterializedImageHistory(_historyService.ImageEntries, Math.Max(ImageHistoryPageSize, _allHistoryItems.Count));
        ApplyImageSearchFilter();

        return true;
    }

    private HistoryItemVM CreateHistoryItemViewModel(HistoryEntry entry, bool hydrateSearchMetadata)
    {
        var vm = new HistoryItemVM();
        UpdateHistoryItemViewModel(vm, entry, hydrateSearchMetadata);
        return vm;
    }

    private void UpdateHistoryItemViewModel(HistoryItemVM vm, HistoryEntry entry, bool hydrateSearchMetadata)
    {
        vm.Entry = entry;
        vm.ShownEntry = HistoryEntryUtilities.CloneEntry(entry);
        vm.FileLength = null;
        vm.ThumbPath = entry.FilePath;
        vm.Dimensions = entry.Width > 0 ? $"{entry.Width} x {entry.Height}" : "";
        vm.TimeAgo = FormatTimeAgo(entry.CapturedAt);
        vm.FileNameSearchText = Path.GetFileNameWithoutExtension(entry.FileName);
        vm.NormalizedFileNameSearchText = ImageSearchQueryMatcher.Normalize(vm.FileNameSearchText);
        if (hydrateSearchMetadata)
            HydrateHistoryItemSearchMetadata(vm);
        else
        {
            vm.SearchText = vm.FileNameSearchText;
            vm.NormalizedSearchText = vm.NormalizedFileNameSearchText;
            vm.ImageSearchStatusText = "";
            vm.ImageSearchDiagnosticsText = "";
            vm.ImageSearchMatchText = "";
            vm.SearchMetadataHydrated = false;
        }
        vm.OcrSearchText = "";
        vm.SemanticSearchText = "";

        if (vm.ThumbnailLoaded && IsStaleHistoryPlaceholder(vm.ThumbnailSource, entry.Kind))
        {
            vm.ThumbnailLoaded = false;
            vm.ThumbnailSource = null;
        }
        if ((vm.ThumbnailSource is null || !vm.ThumbnailLoaded) &&
            TryGetThumbFromCache(entry.FilePath, out var cachedThumb))
        {
            vm.ThumbnailSource = cachedThumb;
            vm.ThumbnailLoaded = true;
        }
    }

    private void HydrateHistoryItemSearchMetadata(HistoryItemVM vm)
    {
        if (_settingsService.Settings.ShowImageSearchBar && !_settingsService.Settings.ShowImageSearchDiagnostics)
        {
            vm.ImageSearchStatusText = _imageSearchIndexService.GetStatusText(vm.Entry.FilePath);
            vm.ImageSearchDiagnosticsText = "";
            vm.ImageSearchMatchText = "";
        }
        else if (_settingsService.Settings.ShowImageSearchBar)
        {
            var diagnostics = _imageSearchIndexService.GetDiagnostics(
                vm.Entry.FilePath,
                vm.Entry.FileName,
                _imageSearchQuery,
                _settingsService.Settings.ImageSearchSources,
                _settingsService.Settings.ImageSearchExactMatch);
            vm.ImageSearchStatusText = diagnostics.StatusText;
            vm.ImageSearchDiagnosticsText = diagnostics.DetailsText;
            vm.ImageSearchMatchText = diagnostics.MatchText;
        }
        else
        {
            vm.ImageSearchStatusText = "";
            vm.ImageSearchDiagnosticsText = "";
            vm.ImageSearchMatchText = "";
        }

        vm.SearchMetadataHydrated = true;
    }

    private void HydrateHistoryItemSearchMetadataIfNeeded(HistoryItemVM vm)
    {
        if (!vm.SearchMetadataHydrated)
            HydrateHistoryItemSearchMetadata(vm);
    }

    private void HydrateHistoryItemsForSearch(IEnumerable<HistoryItemVM> items)
    {
        foreach (var item in items)
            HydrateHistoryItemSearchMetadataIfNeeded(item);
    }

    private void ResetMaterializedImageHistory()
    {
        _allHistoryItems.Clear();
        _allHistoryItemsByPath.Clear();
        _lastImmediateSearchQuery = "";
        _lastImmediateSearchResults = new List<HistoryItemVM>();
    }

    /// <summary>
    /// One item for each file, for as long as it is in history: the cards on the screen, what a search found and the
    /// whole list must not each have their own. Only a card that shows something else by now is made again.
    /// </summary>
    private void RefreshMaterializedImageHistory(IReadOnlyList<HistoryEntry> entries, int count)
    {
        var known = _allHistoryItemsByPath.ToList();
        ResetMaterializedImageHistory();
        _allImageHistoryEntries = entries;
        var paths = entries.Select(entry => entry.FilePath).ToHashSet(StringComparer.OrdinalIgnoreCase);
        foreach (var (path, vm) in known)
        {
            if (paths.Contains(path))
                _allHistoryItemsByPath[path] = vm;
        }

        // What is selected stays in the list, however far down it is.
        for (int i = entries.Count - 1; i >= count && _selectedFiles.Count > 0; i--)
        {
            if (_selectedFiles.Contains(entries[i].FilePath))
                count = i + 1;
        }

        EnsureMaterializedImageHistoryItems(count);
    }

    private void BringHistoryItemUpToDate(HistoryItemVM vm, HistoryEntry entry)
    {
        // The entry itself is changed when an upload is done, so it is compared with what it was.
        if (ReferenceEquals(vm.Entry, entry) && HistoryEntryUtilities.IsSame(vm.ShownEntry, entry))
            return;

        if (vm.Card is { } card)
        {
            if (_useVirtualizedImageHistory)
            {
                _virtualizedHistoryStartIndex = -1;
                _ = TryPostToSettingsDispatcher(UpdateVirtualizedHistoryViewport, System.Windows.Threading.DispatcherPriority.Render, "settings.history-cards-post");
            }
            else if (VisualTreeHelper.GetParent(card) is System.Windows.Controls.Panel)
            {
                Replace(card, new HistoryCardSpace(vm, card.DesiredSize));
                QueueHistoryCardsNearView();
            }

            ReleaseHistoryCard(vm);
        }

        UpdateHistoryItemViewModel(vm, entry, hydrateSearchMetadata: false);
    }

    private void InvalidateHistoryCategoryCaches()
    {
        _mediaHistoryCacheReady = false;
        _mediaHistoryCacheKey = null;
        _stickerHistoryCacheReady = false;
        _stickerHistoryCacheKey = null;
    }

    private void EnsureMaterializedImageHistoryItems(int count)
    {
        if (_allImageHistoryEntries.Count == 0)
            return;

        var sw = System.Diagnostics.Stopwatch.StartNew();
        var startingCount = _allHistoryItems.Count;
        var targetCount = Math.Clamp(count, 0, _allImageHistoryEntries.Count);
        for (var i = _allHistoryItems.Count; i < targetCount; i++)
        {
            var entry = _allImageHistoryEntries[i];
            if (_allHistoryItemsByPath.TryGetValue(entry.FilePath, out var existing))
            {
                BringHistoryItemUpToDate(existing, entry);
                _allHistoryItems.Add(existing);
                continue;
            }

            var vm = CreateHistoryItemViewModel(entry, hydrateSearchMetadata: false);
            _allHistoryItems.Add(vm);
            _allHistoryItemsByPath[entry.FilePath] = vm;
        }

        sw.Stop();
        if (_allHistoryItems.Count != startingCount)
        {
            AppDiagnostics.LogInfo(
                "history.materialize-images",
                $"added={_allHistoryItems.Count - startingCount} loaded={_allHistoryItems.Count}/{_allImageHistoryEntries.Count} elapsedMs={sw.ElapsedMilliseconds}");
        }
    }

    private void EnsureAllImageHistoryItemsMaterialized()
    {
        EnsureMaterializedImageHistoryItems(_allImageHistoryEntries.Count);
    }

    private async Task LoadHistoryAsync()
    {
        var loadSw = System.Diagnostics.Stopwatch.StartNew();
        _historyLoadCts?.Cancel();
        _historyLoadCts?.Dispose();
        _historyLoadCts = new CancellationTokenSource();
        var cancellationToken = _historyLoadCts.Token;
        var version = ++_historyLoadVersion;
        _historyLoadInProgress = true;
        _imageHistoryLoadFailed = false;
        _deferHistoryMonitor = true;
        HistoryStack.Children.Clear();
        ReleaseHistoryCards(_historyItems);
        _historyItems = new List<HistoryItemVM>();
        _filteredHistoryItems = new List<HistoryItemVM>(); // otherwise an unchanged list is not drawn again
        HideHistoryEmptyState();
        HistoryCountText.Text = LocalizationService.Translate("Loading captures...");
        _imageSearchRowAutoHidden = false;
        _lastImmediateSearchQuery = "";
        _lastImmediateSearchSources = ImageSearchSourceOptions.None;
        _lastImmediateSearchExactMatch = false;
        _lastImmediateSearchResults = new List<HistoryItemVM>();

        try
        {
            await Task.Yield();
            cancellationToken.ThrowIfCancellationRequested();
            var entries = _historyService.ImageEntries;
            _historyRenderCount = Math.Min(ImageHistoryPageSize, entries.Count);
            RefreshMaterializedImageHistory(entries, _historyRenderCount);
            cancellationToken.ThrowIfCancellationRequested();
            var providerFilterReset = RefreshHistoryUploadProviderFilterItems(entries);
            if (providerFilterReset)
                EnsureAllImageHistoryItemsMaterialized();

            cancellationToken.ThrowIfCancellationRequested();
            ApplyImageSearchFilter();
            _historyImageCacheReady = true;
            PrimeHistoryFingerprint();
            UpdateHistoryActionButtons();
            if (_settingsService.Settings.AutoIndexImages)
            {
                _ = TryPostToSettingsDispatcher(() =>
                {
                    try
                    {
                        if (!_isClosed && IsLoaded && HistoryTab.IsChecked == true && HistoryCategoryCombo.SelectedIndex == 0)
                            // Opening Settings has all of them looked at already.
                            _imageSearchIndexService.RequestSync(entries, _settingsService.Settings.OcrLanguageTag, onlyChanged: true);
                    }
                    catch (Exception ex)
                    {
                        AppDiagnostics.LogError("settings.image-search-request", ex);
                    }
                }, System.Windows.Threading.DispatcherPriority.Background, "settings.image-search-request-post");
            }
        }
        catch (OperationCanceledException)
        {
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError("settings.history-load", ex);
            _imageHistoryLoadFailed = true;
            HistoryStack.Children.Clear();
            _allImageHistoryEntries = Array.Empty<HistoryEntry>();
            _allHistoryItems.Clear();
            _allHistoryItemsByPath.Clear();
            _filteredHistoryItems.Clear();
            _historyItems.Clear();
            ShowHistoryEmptyState("Couldn't load captures", "Retry loading history. If it still fails, check the app log.", showRetry: true);
            HistoryCountText.Text = LocalizationService.Translate("History unavailable");
            UpdateHistoryActionButtons();
        }
        finally
        {
            loadSw.Stop();
            AppDiagnostics.LogInfo(
                "history.load-images",
                $"loaded={_allHistoryItems.Count}/{_allImageHistoryEntries.Count} elapsedMs={loadSw.ElapsedMilliseconds}");
            // So the first letter typed into the search box is answered as fast as the ones after it.
            if (_settingsService.Settings.ShowImageSearchBar)
                _ = Task.Run(_imageSearchIndexService.WarmSearch);
            if (version == _historyLoadVersion)
            {
                _historyLoadInProgress = false;
                _deferHistoryMonitor = false;
                if (IsLoaded)
                {
                    UpdateHistoryMonitorState();
                    if (_pendingHistoryDiskRefresh || _pendingHistoryUiRefresh)
                    {
                        _historyRefreshTimer.Stop();
                        _historyRefreshTimer.Start();
                    }
                }
            }
        }
    }

    private void RenderHistoryItems()
    {
        var sw = System.Diagnostics.Stopwatch.StartNew();
        _useVirtualizedImageHistory = ShouldUseVirtualizedImageHistory(_filteredHistoryItems);
        if (_useVirtualizedImageHistory)
        {
            RenderVirtualizedHistoryItems(resetScrollPosition: true);
            LocalizeHistoryContent();
            return;
        }

        HistoryStack.Children.Clear();
        ReleaseHistoryCards(_historyItems);
        _historyItems = _filteredHistoryItems.GetRange(0, _historyRenderCount);
        AppendGroupedHistoryItems(HistoryStack, _historyItems);
        UpdateHistoryCardsNearView();
        var renderLookahead = Math.Min(HistoryLookaheadCount, _allHistoryItems.Count - _historyRenderCount);
        PrimeHistoryThumbnailLoads(_historyItems, _allHistoryItems, _historyRenderCount, Math.Max(0, renderLookahead));
        sw.Stop();
        AppDiagnostics.LogInfo(
            "history.render-images",
            $"rendered={_historyItems.Count} filtered={_filteredHistoryItems.Count} elapsedMs={sw.ElapsedMilliseconds}");
        LocalizeHistoryContent();
    }

    /// <summary>
    /// Localizes the history panel after its cards are built. The cards are
    /// created asynchronously, long after the settings window's own
    /// <see cref="LocalizationService.ApplyTo"/> ran, so without this the first
    /// visit to the tab shows English labels that only turn Chinese after the
    /// user switches tabs and back.
    /// </summary>
    private void LocalizeHistoryContent()
    {
        // Cards are built in the current language; only text from styles and templates needs the walk.
        if (_settingsService is null || !IsLoaded || LocalizationService.CurrentLanguageCode == LocalizationService.DefaultLanguageCode)
            return;

        LocalizationService.ApplyTo(
            HistoryPanelPage.Visibility == Visibility.Visible ? HistoryPanel : (DependencyObject)HistoryStack,
            _settingsService.Settings.InterfaceLanguage);
    }

    private void AppendNextImageHistoryPage()
    {
        if (_historyRenderCount >= _allImageHistoryEntries.Count)
            return;

        var sw = System.Diagnostics.Stopwatch.StartNew();
        var previousCount = _historyItems.Count;
        _historyRenderCount = Math.Min(previousCount + ImageHistoryPageSize, _allImageHistoryEntries.Count);
        EnsureMaterializedImageHistoryItems(_historyRenderCount);

        // After a search or filter the whole list is known already, and only its cards are missing.
        if (_filteredHistoryItems.Count < _historyRenderCount)
            _filteredHistoryItems.AddRange(_allHistoryItems.GetRange(_filteredHistoryItems.Count, _historyRenderCount - _filteredHistoryItems.Count));
        var appended = _filteredHistoryItems.GetRange(previousCount, _historyRenderCount - previousCount);

        _historyItems.AddRange(appended);
        AppendGroupedHistoryItems(HistoryStack, appended);
        QueueHistoryCardsNearView();
        var lookaheadCount = Math.Min(HistoryLookaheadCount, _allHistoryItems.Count - _historyRenderCount);
        PrimeHistoryThumbnailLoads(appended, _allHistoryItems, _historyRenderCount, Math.Max(0, lookaheadCount));
        UpdateLoadedImageHistoryCountText();

        sw.Stop();
        AppDiagnostics.LogInfo(
            "history.append-images",
            $"appended={appended.Count} loaded={_historyRenderCount}/{_allImageHistoryEntries.Count} elapsedMs={sw.ElapsedMilliseconds}");
    }

    private void UpdateLoadedImageHistoryCountText()
    {
        var loadedCount = _filteredHistoryItems.Count;
        var totalCount = _allImageHistoryEntries.Count;
        long visibleBytes = 0;
        foreach (var item in _filteredHistoryItems)
            visibleBytes += GetHistoryItemFileSize(item);

        var loadedPrefix = totalCount > loadedCount
            ? string.Format(LocalizationService.Translate("{0} of {1} captures loaded"), loadedCount, totalCount)
            : SingularIfOne(loadedCount, string.Format(LocalizationService.Translate("{0} captures"), loadedCount));
        HistoryCountText.Text = loadedPrefix + " · " + FormatStorageSize(visibleBytes);
    }

    private void RenderVirtualizedHistoryItems(bool resetScrollPosition)
    {
        EnsureHistoryVirtualizedElements();
        _virtualizedHistoryStartIndex = -1;
        _virtualizedHistoryEndIndex = -1;

        if (resetScrollPosition)
            ImagesPanel.ScrollToVerticalOffset(0);

        UpdateVirtualizedHistoryViewport();
    }

    private void EnsureHistoryVirtualizedElements()
    {
        if (_historyTopSpacer is not null &&
            _historyBottomSpacer is not null &&
            _historyVirtualizedPanel is not null &&
            HistoryStack.Children.Count == 3 &&
            ReferenceEquals(HistoryStack.Children[0], _historyTopSpacer) &&
            ReferenceEquals(HistoryStack.Children[1], _historyVirtualizedPanel) &&
            ReferenceEquals(HistoryStack.Children[2], _historyBottomSpacer))
            return;

        _historyTopSpacer = new Border { Height = 0 };
        _historyVirtualizedPanel = new WrapPanel();
        _historyBottomSpacer = new Border { Height = 0 };

        HistoryStack.Children.Clear();
        HistoryStack.Children.Add(_historyTopSpacer);
        HistoryStack.Children.Add(_historyVirtualizedPanel);
        HistoryStack.Children.Add(_historyBottomSpacer);
    }

    private void UpdateVirtualizedHistoryViewport()
    {
        if (!_useVirtualizedImageHistory || _historyVirtualizedPanel is null || _historyTopSpacer is null || _historyBottomSpacer is null)
            return;

        var totalCount = _filteredHistoryItems.Count;
        if (totalCount == 0)
        {
            ReleaseHistoryCards(_historyItems);
            _historyVirtualizedPanel.Children.Clear();
            _historyTopSpacer.Height = 0;
            _historyBottomSpacer.Height = 0;
            _historyItems.Clear();
            UpdateHistoryActionButtons();
            return;
        }

        var availableWidth = ImagesPanel.ViewportWidth > 0 ? ImagesPanel.ViewportWidth : ImagesPanel.ActualWidth;
        var columns = Math.Max(1, (int)Math.Floor(Math.Max(HistoryCardFullWidth, availableWidth - 6) / HistoryCardFullWidth));
        _virtualizedHistoryColumns = columns;

        var totalRows = (int)Math.Ceiling(totalCount / (double)columns);
        var viewportHeight = ImagesPanel.ViewportHeight > 0 ? ImagesPanel.ViewportHeight : 600d;
        var visibleRows = Math.Max(1, (int)Math.Ceiling(viewportHeight / HistoryVirtualRowHeight));
        var firstVisibleRow = Math.Max(0, (int)Math.Floor(ImagesPanel.VerticalOffset / HistoryVirtualRowHeight));
        var startRow = Math.Max(0, firstVisibleRow - HistoryVirtualRowBuffer);
        var endRowExclusive = Math.Min(totalRows, firstVisibleRow + visibleRows + HistoryVirtualRowBuffer);
        var startIndex = Math.Min(totalCount, startRow * columns);
        var endIndex = Math.Min(totalCount, endRowExclusive * columns);

        if (startIndex == _virtualizedHistoryStartIndex && endIndex == _virtualizedHistoryEndIndex)
            return;

        _virtualizedHistoryStartIndex = startIndex;
        _virtualizedHistoryEndIndex = endIndex;
        _historyTopSpacer.Height = startRow * HistoryVirtualRowHeight;
        _historyBottomSpacer.Height = Math.Max(0, (totalRows - endRowExclusive) * HistoryVirtualRowHeight);

        var visibleCount = endIndex - startIndex;
        var previousVisibleItems = _historyItems;
        var visibleItems = _filteredHistoryItems.GetRange(startIndex, visibleCount);
        ReleaseHistoryCards(previousVisibleItems, visibleItems);
        _historyItems = visibleItems;

        // Cards that left were detached above. Keep the rest where they are and only add what scrolled in.
        var children = _historyVirtualizedPanel.Children;
        for (int i = 0; i < visibleItems.Count; i++)
        {
            if (i < children.Count && visibleItems[i].Card is { } card && ReferenceEquals(children[i], card))
                continue;

            children.Insert(Math.Min(i, children.Count), GetOrCreateHistoryCard(visibleItems[i]));
        }

        if (children.Count > visibleItems.Count)
            children.RemoveRange(visibleItems.Count, children.Count - visibleItems.Count);

        var prefetchAfter = Math.Min(columns * HistoryPrefetchRowBuffer, _filteredHistoryItems.Count - endIndex);
        PrimeHistoryThumbnailLoads(visibleItems, _filteredHistoryItems, endIndex, Math.Max(0, prefetchAfter));
        UpdateHistoryActionButtons();
    }

    private static void PrimeHistoryThumbnailLoads(IEnumerable<HistoryItemVM> items)
    {
        int queued = 0;
        foreach (var item in items)
        {
            if (queued >= HistoryPrefetchLimit)
                break;

            if (item.ThumbnailLoaded && item.ThumbnailSource != null)
                continue;

            queued++;
            PrimeThumbLoad(item);
        }
    }

    private static void PrimeHistoryThumbnailLoads(
        IReadOnlyList<HistoryItemVM> primary,
        IReadOnlyList<HistoryItemVM> secondary,
        int secondaryStart,
        int secondaryCount)
    {
        int queued = 0;
        var seen = secondaryCount > 0 ? new HashSet<string>(StringComparer.OrdinalIgnoreCase) : null;

        for (int i = 0; i < primary.Count; i++)
        {
            if (queued >= HistoryPrefetchLimit)
                return;

            var item = primary[i];
            seen?.Add(item.Entry.FilePath);

            if (item.ThumbnailLoaded && item.ThumbnailSource != null)
                continue;

            queued++;
            PrimeThumbLoad(item);
        }

        if (seen is null || secondaryCount <= 0)
            return;

        var end = secondaryStart + secondaryCount;
        for (int i = secondaryStart; i < end; i++)
        {
            if (queued >= HistoryPrefetchLimit)
                return;

            var item = secondary[i];
            if (!seen.Add(item.Entry.FilePath))
                continue;

            if (item.ThumbnailLoaded && item.ThumbnailSource != null)
                continue;

            queued++;
            PrimeThumbLoad(item);
        }
    }

    private Border CreateHistoryCard(HistoryItemVM vm)
    {
        if (_settingsService.Settings.ShowImageSearchDiagnostics || ShouldShowHistoryCardStatus(vm.ImageSearchStatusText))
            HydrateHistoryItemSearchMetadataIfNeeded(vm);

        var shell = BuildMediaCardShell(vm, () =>
        {
            try
            {
                if (!string.IsNullOrWhiteSpace(vm.Entry.UploadUrl))
                {
                    ClipboardService.CopyTextToClipboard(vm.Entry.UploadUrl);
                    ToastWindow.Show("Upload link copied", vm.Entry.UploadUrl);
                    return;
                }
                if (!File.Exists(vm.Entry.FilePath))
                {
                    ShowHistoryFileMissingError(vm.Entry.FilePath);
                    return;
                }

                using var bmp = BitmapPerf.LoadDetached(vm.Entry.FilePath);
                Services.ClipboardService.CopyToClipboard(bmp);
                ToastWindow.Show(
                    LocalizationService.Translate("Copied"),
                    string.Format(LocalizationService.Translate("{0} screenshot copied"), vm.Dimensions));
            }
            catch (Exception ex)
            {
                var recovery = !string.IsNullOrWhiteSpace(vm.Entry.UploadUrl)
                    ? LocalizationService.Translate("Open History and copy the visible upload link manually.")
                    : LocalizationService.Translate("Try again from Settings -> History, or open the saved screenshot manually.");
                ToastWindow.ShowError(
                    LocalizationService.Translate("Copy failed"),
                    LocalizationService.Translate("OddSnap could not copy this history item.") + " " + recovery + "\n" + ex.Message,
                    vm.Entry.FilePath);
            }
        });

        if (!string.IsNullOrEmpty(vm.Entry.UploadProvider))
        {
            var badge = CreateProviderBadge(vm.Entry.UploadProvider);
            if (badge != null) shell.ImageContainer.Children.Add(badge);
        }

        var fileNameBlock = new TextBlock
        {
            Text = vm.Entry.FileName,
            FontSize = 12,
            FontFamily = UiChrome.UiFontFamily,
            TextTrimming = TextTrimming.CharacterEllipsis
        };
        vm.FileNameTextBlock = fileNameBlock;
        shell.InfoPanel.Children.Add(fileNameBlock);

        var visibleStatus = ShouldShowHistoryCardStatus(vm.ImageSearchStatusText) ? vm.ImageSearchStatusText : "";
        var timeAndStatus = string.IsNullOrWhiteSpace(visibleStatus)
            ? vm.TimeAgo
            : $"{vm.TimeAgo} · {visibleStatus}";
        var timeStatusBlock = new TextBlock
        {
            Text = timeAndStatus,
            FontSize = 12,
            FontFamily = UiChrome.UiFontFamily,
            Foreground = Theme.Brush(Theme.TextSecondary),
            TextTrimming = TextTrimming.CharacterEllipsis
        };
        vm.TimeStatusTextBlock = timeStatusBlock;
        shell.InfoPanel.Children.Add(timeStatusBlock);

        AddUploadInfo(shell.InfoPanel, vm.Entry);
        if (_settingsService.Settings.ShowImageSearchDiagnostics)
        {
            if (!string.IsNullOrWhiteSpace(vm.ImageSearchMatchText))
            {
                var matchBlock = new TextBlock
                {
                    Text = vm.ImageSearchMatchText,
                    FontSize = 12,
                    FontFamily = UiChrome.UiFontFamily,
                    Foreground = Theme.Brush(Theme.TextSecondary),
                    TextTrimming = TextTrimming.CharacterEllipsis
                };
                vm.ImageSearchMatchTextBlock = matchBlock;
                shell.InfoPanel.Children.Add(matchBlock);
            }

            if (!string.IsNullOrWhiteSpace(vm.ImageSearchDiagnosticsText))
                shell.Card.ToolTip = vm.ImageSearchDiagnosticsText;
        }
        else
        {
            vm.ImageSearchMatchTextBlock = null;
        }

        RefreshHistoryCardTextMetadata(vm);
        return shell.Card;
    }

    private Border GetOrCreateHistoryCard(HistoryItemVM vm)
    {
        if (vm.Card is Border existing)
        {
            DetachElementFromParent(existing);
            existing.Width = HistoryCardPreferredWidth;
            if (_settingsService.Settings.ShowImageSearchDiagnostics || ShouldShowHistoryCardStatus(vm.ImageSearchStatusText))
                HydrateHistoryItemSearchMetadataIfNeeded(vm);
            RefreshHistoryCardTextMetadata(vm);
            UpdateCardSelection(vm);
            RefreshCardThumbnail(vm);
            return existing;
        }

        return CreateHistoryCard(vm);
    }

    private static void ReleaseHistoryCards(IEnumerable<HistoryItemVM> items, IReadOnlyCollection<HistoryItemVM>? keep = null)
    {
        HashSet<HistoryItemVM>? keepSet = keep is null ? null : new HashSet<HistoryItemVM>(keep);
        foreach (var item in items)
        {
            if (keepSet?.Contains(item) == true)
                continue;

            ReleaseHistoryCard(item);
        }
    }

    private static void ReleaseHistoryCard(HistoryItemVM vm)
    {
        if (vm.Card is FrameworkElement card)
            DetachElementFromParent(card);

        if (vm.ThumbnailImage is not null)
            vm.ThumbnailImage.Source = null;

        vm.Card = null;
        vm.ThumbnailImage = null;
        // The cache has the last ones. Kept here, every picture ever scrolled past would stay in memory.
        vm.ThumbnailSource = null;
        vm.ThumbnailLoaded = false;
        vm.SelectionBadge = null;
        vm.FileNameTextBlock = null;
        vm.TimeStatusTextBlock = null;
        vm.ImageSearchMatchTextBlock = null;
    }

    private static void PruneHistoryCache<TKey, TValue>(
        Dictionary<TKey, TValue> cache,
        IReadOnlyList<TKey> currentEntries,
        int maxEntries)
        where TKey : notnull
    {
        if (cache.Count == 0)
            return;

        var current = currentEntries.ToHashSet();
        foreach (var key in cache.Keys.Where(key => !current.Contains(key)).ToList())
            cache.Remove(key);

        if (cache.Count <= maxEntries)
            return;

        var keep = currentEntries.Take(maxEntries).ToHashSet();
        foreach (var key in cache.Keys.Where(key => !keep.Contains(key)).ToList())
            cache.Remove(key);

        if (cache.Count <= maxEntries)
            return;

        foreach (var key in cache.Keys.Take(cache.Count - maxEntries).ToList())
            cache.Remove(key);
    }

    private void ReleaseHistoryUiState()
    {
        ReleaseHistoryCards(_historyItems);
        ReleaseHistoryCards(_gifItems);
        ReleaseHistoryCards(_stickerItems);
        ReleaseHistoryCards(_allHistoryItems);
        ReleaseHistoryCards(_allGifItems);
        ReleaseHistoryCards(_allStickerItems);
        HistoryStack.Children.Clear();
        GifStack.Children.Clear();
        StickerStack.Children.Clear();
        OcrStack.Children.Clear();
        ColorStack.Children.Clear();
        CodeStack.Children.Clear();

        _historyItems.Clear();
        _filteredHistoryItems.Clear();
        _gifItems.Clear();
        _stickerItems.Clear();
        _allHistoryItems.Clear();
        _allHistoryItemsByPath.Clear();
        _allGifItems.Clear();
        _allStickerItems.Clear();
        _filteredGifItems.Clear();
        _filteredStickerItems.Clear();
        _filteredOcrEntries.Clear();
        _filteredColorEntries.Clear();
        _filteredCodeEntries.Clear();
        _lastImmediateSearchResults.Clear();
        _ocrHistoryCardCache.Clear();
        _colorHistoryCardCache.Clear();
        _codeHistoryCardCache.Clear();
        _codePreviewCache.Clear();
        _selectedFiles.Clear();
        _selectedEntries.Clear();
        _expandedOcrEntries.Clear();
        _ocrSearchTextCache.Clear();
        _colorSearchTextCache.Clear();
        _codeSearchTextCache.Clear();
        _ocrRenderCount = 0;
        _colorRenderCount = 0;
        _codeRenderCount = 0;
        _ocrLastRenderedDate = null;
        _colorLastRenderedDate = null;
        _codeLastRenderedDate = null;
    }

    private void RefreshHistoryCardTextMetadata(HistoryItemVM vm)
    {
        if (vm.FileNameTextBlock != null)
        {
            vm.FileNameTextBlock.Text = vm.Entry.FileName;
            vm.FileNameTextBlock.ToolTip = vm.Entry.FileName;
            AutomationProperties.SetName(vm.FileNameTextBlock, LocalizationService.Translate("History file name"));
            AutomationProperties.SetHelpText(vm.FileNameTextBlock, vm.Entry.FileName);
        }

        if (vm.TimeStatusTextBlock != null)
        {
            var visibleStatus = ShouldShowHistoryCardStatus(vm.ImageSearchStatusText) ? vm.ImageSearchStatusText : "";
            var timeAndStatus = string.IsNullOrWhiteSpace(visibleStatus)
                ? vm.TimeAgo
                : $"{vm.TimeAgo} · {visibleStatus}";
            vm.TimeStatusTextBlock.Text = timeAndStatus;
            vm.TimeStatusTextBlock.ToolTip = timeAndStatus;
            AutomationProperties.SetName(vm.TimeStatusTextBlock, LocalizationService.Translate(string.IsNullOrWhiteSpace(visibleStatus)
                ? "History capture time"
                : "History capture time and search status"));
            AutomationProperties.SetHelpText(vm.TimeStatusTextBlock, timeAndStatus);
        }

        if (vm.ImageSearchMatchTextBlock != null)
        {
            vm.ImageSearchMatchTextBlock.Text = vm.ImageSearchMatchText;
            vm.ImageSearchMatchTextBlock.ToolTip = vm.ImageSearchMatchText;
            AutomationProperties.SetName(vm.ImageSearchMatchTextBlock, LocalizationService.Translate("Image search match"));
            AutomationProperties.SetHelpText(vm.ImageSearchMatchTextBlock, vm.ImageSearchMatchText);
        }

        if (vm.Card != null)
        {
            vm.Card.ToolTip = _settingsService.Settings.ShowImageSearchDiagnostics && !string.IsNullOrWhiteSpace(vm.ImageSearchDiagnosticsText)
                ? vm.ImageSearchDiagnosticsText
                : string.Format(LocalizationService.Translate("Open this {0} history item"), LocalizationService.Translate(GetHistoryKindLabel(vm.Entry.Kind)));
        }
    }

    private static void RefreshCardThumbnail(HistoryItemVM vm)
    {
        if (vm.ThumbnailImage is not Image image)
            return;

        if (vm.ThumbnailLoaded && IsStaleHistoryPlaceholder(vm.ThumbnailSource, vm.Entry.Kind))
        {
            vm.ThumbnailLoaded = false;
            vm.ThumbnailSource = null;
        }

        if ((vm.ThumbnailSource is null || !vm.ThumbnailLoaded) &&
            TryGetThumbFromCache(vm.Entry.FilePath, out var cachedThumb))
        {
            vm.ThumbnailSource = cachedThumb;
            vm.ThumbnailLoaded = true;
        }

        image.Source = vm.ThumbnailSource ?? GetHistoryPlaceholder(vm.Entry.Kind);
        image.Opacity = 1;

        if (!vm.ThumbnailLoaded || vm.ThumbnailSource is null || IsStaleHistoryPlaceholder(vm.ThumbnailSource, vm.Entry.Kind))
            LoadThumbAsync(image, vm);
    }

    private static bool ShouldShowHistoryCardStatus(string? status)
    {
        if (string.IsNullOrWhiteSpace(status))
            return false;

        return status.Equals("OCR ready", StringComparison.OrdinalIgnoreCase) ||
               status.Equals("Indexed", StringComparison.OrdinalIgnoreCase) ||
               status.Equals("No text", StringComparison.OrdinalIgnoreCase) ||
               status.Equals("OCR error", StringComparison.OrdinalIgnoreCase) ||
               status.Equals("OCR failed", StringComparison.OrdinalIgnoreCase);
    }

    private void UpdateCardSelection(HistoryItemVM vm)
    {
        if (vm.Card is null)
            return;

        vm.Card.SetResourceReference(Border.BorderBrushProperty,
            IsSelected(vm) ? "AccentFillColorDefaultBrush" : "CardStrokeColorDefaultBrush");

        if (vm.SelectionBadge != null)
        {
            vm.SelectionBadge.Visibility = _selectMode || IsSelected(vm) ? Visibility.Visible : Visibility.Collapsed;
            if (vm.SelectionBadge is Border badge)
                ApplySelectionBadgeState(badge, IsSelected(vm));
            UpdateSelectionBadgeAccessibility(vm.SelectionBadge, IsSelected(vm));
            if (vm.SelectionBadge is FrameworkElement { Tag: UIElement check })
                check.Visibility = IsSelected(vm) ? Visibility.Visible : Visibility.Hidden;
        }
    }

    private void ToggleSelectMode(object sender, RoutedEventArgs e)
    {
        _selectMode = !_selectMode;
        UpdateSelectModeControls();
        RefreshVisibleCardSelections();
        UpdateImageSearchActionButtons();
    }

    private void UpdateSelectModeControls()
    {
        if (!_selectMode)
            ClearHistorySelections();
        SelectBtn.Content = LocalizationService.Translate(_selectMode ? "Done" : "Select");
        UpdateHistoryActionButtons();
    }

    private void UpdateHistoryActionButtons()
    {
        if (!IsLoaded)
            return;

        var visibleCount = GetCurrentVisibleHistoryItemCount();
        var totalCount = GetCurrentTotalHistoryItemCount();
        var selectedCount = GetCurrentSelectedHistoryItemCount();
        var historyUnavailable = HistoryCategoryCombo.SelectedIndex == 0 && _imageHistoryLoadFailed;
        var categoryLabel = GetCurrentHistoryCategoryLabel(2);
        var totalCategoryLabel = GetCurrentHistoryCategoryLabel(totalCount);
        var selectedCategoryLabel = GetCurrentHistoryCategoryLabel(selectedCount);

        SelectBtn.IsEnabled = !historyUnavailable && (visibleCount > 0 || _selectMode);
        DeleteAllBtn.IsEnabled = !historyUnavailable && totalCount > 0;
        // Like File Explorer: while selecting, the bar offers "Delete selected" instead of "Clear all".
        DeleteAllBtn.Visibility = _selectMode ? Visibility.Collapsed : Visibility.Visible;
        DeleteSelectedBtn.Visibility = _selectMode ? Visibility.Visible : Visibility.Collapsed;
        DeleteSelectedBtn.IsEnabled = !historyUnavailable && _selectMode && selectedCount > 0;
        DeleteSelectedBtn.Content = selectedCount > 0
            ? string.Format(LocalizationService.Translate("Delete selected ({0})"), selectedCount)
            : LocalizationService.Translate("Delete selected");

        var selectHelp = _selectMode
            ? string.Format(LocalizationService.Translate("Finish selecting {0}"), categoryLabel)
            : string.Format(LocalizationService.Translate("Select {0}"), categoryLabel);
        var selectName = selectHelp;
        var deleteAllHelp = totalCount > 0
            ? string.Format(LocalizationService.Translate("Delete all {0} {1} in the current history category"), totalCount, totalCategoryLabel)
            : string.Format(LocalizationService.Translate("No {0} to delete in the current category"), categoryLabel);
        var deleteAllName = totalCount > 0
            ? string.Format(LocalizationService.Translate("Delete all {0} {1}"), totalCount, totalCategoryLabel)
            : string.Format(LocalizationService.Translate("Clear {0}"), categoryLabel);
        var deleteSelectedHelp = selectedCount > 0
            ? string.Format(LocalizationService.Translate("Delete {0} selected {1}"), selectedCount, selectedCategoryLabel)
            : string.Format(LocalizationService.Translate("Select {0} before deleting selected items"), categoryLabel);
        var deleteSelectedName = selectedCount > 0
            ? string.Format(LocalizationService.Translate("Delete {0} selected {1}"), selectedCount, selectedCategoryLabel)
            : string.Format(LocalizationService.Translate("Delete selected {0}"), categoryLabel);

        SelectBtn.ToolTip = selectHelp;
        DeleteAllBtn.ToolTip = deleteAllHelp;
        DeleteSelectedBtn.ToolTip = deleteSelectedHelp;
        AutomationProperties.SetName(SelectBtn, selectName);
        AutomationProperties.SetName(DeleteAllBtn, deleteAllName);
        AutomationProperties.SetName(DeleteSelectedBtn, deleteSelectedName);
        AutomationProperties.SetHelpText(SelectBtn, selectHelp);
        AutomationProperties.SetHelpText(DeleteAllBtn, deleteAllHelp);
        AutomationProperties.SetHelpText(DeleteSelectedBtn, deleteSelectedHelp);
    }

    private string GetCurrentHistoryCategoryLabel(int count)
        => HistoryCategoryCombo.SelectedIndex switch
        {
            // Each word is returned already translated - callers embed it in
            // a format string, never concatenate English grammar around it.
            0 => LocalizationService.Translate(count == 1 ? "screenshot" : "screenshots"),
            1 => LocalizationService.Translate(count == 1 ? "text capture" : "text captures"),
            2 => LocalizationService.Translate(count == 1 ? "video/GIF" : "videos/GIFs"),
            3 => LocalizationService.Translate(count == 1 ? "color" : "colors"),
            4 => LocalizationService.Translate(count == 1 ? "sticker" : "stickers"),
            5 => LocalizationService.Translate(count == 1 ? "QR/barcode scan" : "QR/barcode scans"),
            _ => LocalizationService.Translate(count == 1 ? "history item" : "history items")
        };

    private int GetCurrentVisibleHistoryItemCount()
    {
        return HistoryCategoryCombo.SelectedIndex switch
        {
            0 => _filteredHistoryItems.Count,
            1 => _filteredOcrEntries.Count,
            2 => _filteredGifItems.Count,
            3 => _filteredColorEntries.Count,
            4 => _filteredStickerItems.Count,
            5 => _filteredCodeEntries.Count,
            _ => 0
        };
    }

    private int GetCurrentTotalHistoryItemCount()
    {
        return HistoryCategoryCombo.SelectedIndex switch
        {
            0 => _allImageHistoryEntries.Count > 0 ? _allImageHistoryEntries.Count : _historyService.ImageEntries.Count,
            1 => _historyService.OcrEntries.Count,
            2 => _allGifItems.Count > 0 ? _allGifItems.Count : _historyService.MediaEntries.Count,
            3 => _historyService.ColorEntries.Count,
            4 => _allStickerItems.Count > 0 ? _allStickerItems.Count : _historyService.StickerEntries.Count,
            5 => _historyService.CodeEntries.Count,
            _ => 0
        };
    }

    private int GetCurrentSelectedHistoryItemCount()
    {
        return HistoryCategoryCombo.SelectedIndex switch
        {
            0 or 2 or 4 => GetCurrentHistorySelectionItems().Count(IsSelected),
            1 => _filteredOcrEntries.Count(_selectedEntries.Contains),
            3 => _filteredColorEntries.Count(_selectedEntries.Contains),
            5 => _filteredCodeEntries.Count(_selectedEntries.Contains),
            _ => 0
        };
    }

    /// <summary>In every category: what was picked in one of the others must not still be there the next time.</summary>
    private void ClearHistorySelections()
    {
        var selected = _allHistoryItemsByPath.Values.Concat(_allGifItems).Concat(_allStickerItems).Where(IsSelected).ToList();
        _selectedFiles.Clear();
        selected.ForEach(UpdateCardSelection);

        _selectedEntries.Clear();
        foreach (var card in GetTextHistoryCards())
            RefreshSelectableCardSelection(card);
    }

    /// <summary>
    /// After every search and filter: what is not in the list any more cannot be seen, so it is not selected either.
    /// "Delete selected" and its number are only about what is there.
    /// </summary>
    private void ForgetHiddenSelection()
    {
        switch (HistoryCategoryCombo.SelectedIndex)
        {
            case 0 or 2 or 4: _selectedFiles.IntersectWith(GetCurrentHistorySelectionItems().Select(item => item.Entry.FilePath)); break;
            case 1: _selectedEntries.IntersectWith(_filteredOcrEntries); break;
            case 3: _selectedEntries.IntersectWith(_filteredColorEntries); break;
            case 5: _selectedEntries.IntersectWith(_filteredCodeEntries); break;
        }
    }

    private bool IsSelected(HistoryItemVM vm) => _selectedFiles.Contains(vm.Entry.FilePath);

    /// <summary>Only the cards near the view are there. The others look right when they are made.</summary>
    private void RefreshVisibleCardSelections()
    {
        foreach (var item in _allHistoryItemsByPath.Values.Concat(_allGifItems).Concat(_allStickerItems))
            UpdateCardSelection(item);

        foreach (var card in GetTextHistoryCards())
            RefreshSelectableCardSelection(card);
    }

    private IEnumerable<HistoryItemVM> GetCurrentHistorySelectionItems()
    {
        return HistoryCategoryCombo.SelectedIndex switch
        {
            0 => _filteredHistoryItems,
            2 => _filteredGifItems,
            4 => _filteredStickerItems,
            _ => Enumerable.Empty<HistoryItemVM>()
        };
    }

    private IEnumerable<Border> GetTextHistoryCards()
        => _ocrHistoryCardCache.Values.Concat(_colorHistoryCardCache.Values).Concat(_codeHistoryCardCache.Values);

    private void RefreshSelectableCardSelection(Border card)
    {
        if (card.Child is Grid root &&
            root.Children.OfType<Border>().FirstOrDefault(candidate => candidate.Tag is UIElement) is { } badge)
            UpdateSelectableCardSelection(card, badge, _selectedEntries.Contains(card.DataContext));
    }

    private void DeleteAllClick(object sender, RoutedEventArgs e)
    {
        try
        {
            var totalCount = GetCurrentTotalHistoryItemCount();
            var tab = GetCurrentHistoryCategoryLabel(totalCount);
            if (totalCount <= 0)
            {
                SetHistoryDeleteStatus(string.Format(LocalizationService.Translate("No {0} to delete."), tab));
                UpdateHistoryActionButtons();
                return;
            }

            if (!ConfirmDeleteAllStep(1, totalCount, tab)) return;
            if (!ConfirmDeleteAllStep(2, totalCount, tab)) return;
            if (!ConfirmDeleteAllStep(3, totalCount, tab)) return;

            CancelImageSearchWork();
            if (HistoryCategoryCombo.SelectedIndex == 0) _historyService.ClearImages();
            else if (HistoryCategoryCombo.SelectedIndex == 2) _historyService.ClearMedia();
            else if (HistoryCategoryCombo.SelectedIndex == 1) _historyService.ClearOcr();
            else if (HistoryCategoryCombo.SelectedIndex == 3) _historyService.ClearColors();
            else if (HistoryCategoryCombo.SelectedIndex == 5) _historyService.ClearCodes();
            else _historyService.ClearStickers();

            _selectMode = false;
            UpdateSelectModeControls();

            SetHistoryDeleteStatus(string.Empty);
            LoadCurrentHistoryTab();
            UpdateImageSearchActionButtons();
            UpdateHistoryActionButtons();
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError("settings.history-delete-all", ex);
            SetHistoryDeleteStatus(string.Format(LocalizationService.Translate("Delete failed for {0}. Refresh History and try again."), GetCurrentHistoryCategoryLabel(2)));
            ToastWindow.ShowError(
                LocalizationService.Translate("Delete failed"),
                string.Format(LocalizationService.Translate("OddSnap could not finish deleting {0}. Refresh History and try again."), GetCurrentHistoryCategoryLabel(2)) + "\n" + ex.Message);
        }
    }

    private void DeleteSelectedClick(object sender, RoutedEventArgs e)
    {
        try
        {
            var selectedCount = GetCurrentSelectedHistoryItemCount();
            var selectedLabel = GetCurrentHistoryCategoryLabel(selectedCount);
            if (selectedCount <= 0)
            {
                SetHistoryDeleteStatus(string.Format(LocalizationService.Translate("Select {0} to delete."), GetCurrentHistoryCategoryLabel(2)));
                UpdateHistoryActionButtons();
                return;
            }

            if (!ConfirmDeleteSelected(selectedCount, selectedLabel))
                return;

            CancelImageSearchWork();
            if (HistoryCategoryCombo.SelectedIndex == 0)
            {
                var toDelete = _filteredHistoryItems.Where(IsSelected).Select(i => i.Entry).ToList();
                _historyService.DeleteEntries(toDelete);
            }
            else if (HistoryCategoryCombo.SelectedIndex == 2)
            {
                DeleteMediaItems(_filteredGifItems.Where(IsSelected));
            }
            else if (HistoryCategoryCombo.SelectedIndex == 1)
            {
                _historyService.DeleteOcrEntries(_filteredOcrEntries.Where(_selectedEntries.Contains).ToList());
            }
            else if (HistoryCategoryCombo.SelectedIndex == 3)
            {
                _historyService.DeleteColorEntries(_filteredColorEntries.Where(_selectedEntries.Contains).ToList());
            }
            else if (HistoryCategoryCombo.SelectedIndex == 4)
            {
                var toDelete = _filteredStickerItems.Where(IsSelected).Select(i => i.Entry).ToList();
                _historyService.DeleteEntries(toDelete);
            }
            else if (HistoryCategoryCombo.SelectedIndex == 5)
            {
                _historyService.DeleteCodeEntries(_filteredCodeEntries.Where(_selectedEntries.Contains).ToList());
            }

            // Not earlier: this forgets what was selected.
            _selectMode = false;
            UpdateSelectModeControls();

            SetHistoryDeleteStatus(string.Empty);
            LoadCurrentHistoryTab();
            UpdateImageSearchActionButtons();
            UpdateHistoryActionButtons();
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError("settings.history-delete-selected", ex);
            SetHistoryDeleteStatus(string.Format(LocalizationService.Translate("Delete failed for selected {0}. Refresh History and try again."), GetCurrentHistoryCategoryLabel(2)));
            ToastWindow.ShowError(
                LocalizationService.Translate("Delete failed"),
                string.Format(LocalizationService.Translate("OddSnap could not finish deleting the selected {0}. Refresh History and try again."), GetCurrentHistoryCategoryLabel(2)) + "\n" + ex.Message);
        }
    }

    private void SetHistoryDeleteStatus(string message)
    {
        HistorySearchStatusText.Text = message;
    }

    private bool ConfirmDeleteAllStep(int step, int totalCount, string categoryLabel)
    {
        if (ThemedConfirmDialog.Confirm(this, BuildDeleteAllConfirmationTitle(step, totalCount, categoryLabel), BuildDeleteAllConfirmationMessage(step, totalCount, categoryLabel) + AboutFilesInOtherFolders(), "Delete", "Cancel"))
            return true;

        UpdateHistoryActionButtons();
        return false;
    }

    /// <summary>"Clear all" only deletes the files that history has for itself.</summary>
    private string AboutFilesInOtherFolders()
    {
        bool any = HistoryCategoryCombo.SelectedIndex switch
        {
            0 => _historyService.HasFilesInOtherFolders(_historyService.ImageEntries),
            2 => _historyService.HasFilesInOtherFolders(_historyService.MediaEntries),
            4 => _historyService.HasFilesInOtherFolders(_historyService.StickerEntries),
            _ => false
        };
        return !any ? ""
            : "\n" + (_historyService.RecycleClearedFiles
                ? LocalizationService.Translate("Files you saved in other folders are moved to the Recycle Bin, if their drive has one.")
                : LocalizationService.Translate("Files you saved in other folders stay."));
    }

    private bool ConfirmDeleteSelected(int selectedCount, string categoryLabel)
    {
        if (ThemedConfirmDialog.Confirm(
                this,
                string.Format(LocalizationService.Translate("Delete {0} selected {1}"), selectedCount, categoryLabel),
                HistoryCategoryCombo.SelectedIndex is 0 or 2 or 4
                    ? LocalizationService.Translate("The files are moved to the Recycle Bin, if their drive has one.")
                    : string.Format(LocalizationService.Translate("Delete {0} selected {1}? This cannot be undone."), selectedCount, categoryLabel),
                LocalizationService.Translate("Delete"),
                LocalizationService.Translate("Cancel")))
            return true;

        UpdateHistoryActionButtons();
        return false;
    }

    private static string BuildDeleteAllConfirmationTitle(int step, int totalCount, string categoryLabel)
    {
        return string.Format(LocalizationService.Translate("Delete {0} {1} ({2}/3)"), totalCount, categoryLabel, step);
    }

    private static string BuildDeleteAllConfirmationMessage(int step, int totalCount, string categoryLabel)
        => step switch
        {
            1 => string.Format(LocalizationService.Translate("Delete all {0} {1} in this history tab?"), totalCount, categoryLabel),
            2 => string.Format(LocalizationService.Translate("Really delete all {0} {1}?"), totalCount, categoryLabel),
            3 => string.Format(LocalizationService.Translate("This cannot be undone. Delete all {0} {1}?"), totalCount, categoryLabel),
            _ => string.Format(LocalizationService.Translate("Delete all {0} {1}?"), totalCount, categoryLabel)
        };

    private void LoadStickerHistory()
    {
        var sw = System.Diagnostics.Stopwatch.StartNew();
        var entries = _historyService.StickerEntries;
        var cacheKey = BuildStickerHistoryCacheKey(entries);
        var cacheHit = _stickerHistoryCacheReady && string.Equals(_stickerHistoryCacheKey, cacheKey, StringComparison.Ordinal);
        if (!cacheHit)
        {
            _allStickerItems = entries.Select(e => new HistoryItemVM
            {
                Entry = e,
                ThumbPath = e.FilePath,
                Dimensions = e.Width > 0 ? $"{e.Width} x {e.Height}" : "",
                TimeAgo = FormatTimeAgo(e.CapturedAt)
            }).ToList();
            _stickerHistoryCacheReady = true;
            _stickerHistoryCacheKey = cacheKey;
        }

        RefreshHistoryUploadProviderFilterItems(_allStickerItems);
        _filteredStickerItems = ApplyHistoryUploadFilter(_allStickerItems).ToList();
        ForgetHiddenSelection();
        _stickerRenderCount = CountToShow(StickersPanel, _stickerRenderCount, _filteredStickerItems.Count, UploadFilterText());
        long visibleBytes = 0;
        foreach (var item in _filteredStickerItems)
            visibleBytes += GetHistoryItemFileSize(item);
        var sizeStr = FormatStorageSize(visibleBytes);
        HistoryCountText.Text = FormatFileBackedHistoryCountText(
            _filteredStickerItems.Count,
            entries.Count,
            "sticker",
            "stickers",
            sizeStr,
            IsHistoryUploadFilterActive());
        if (_filteredStickerItems.Count == 0)
        {
            if (entries.Count == 0)
                ShowHistoryEmptyState(
                    LocalizationService.Translate("No stickers yet"),
                    LocalizationService.Translate("Sticker captures will appear here."));
            else
                ShowHistoryEmptyState(
                    LocalizationService.Translate("No stickers match the upload filter"),
                    LocalizationService.Translate("Upload filters matched 0 saved stickers."));
        }
        else
        {
            HideHistoryEmptyState();
        }
        RenderStickerItems();
        UpdateHistoryActionButtons();
        LocalizeHistoryContent();
        sw.Stop();
        AppDiagnostics.LogInfo(
            "history.load-stickers",
            $"items={_allStickerItems.Count} rendered={_stickerRenderCount} cacheHit={cacheHit} elapsedMs={sw.ElapsedMilliseconds}");
    }

    private static string BuildStickerHistoryCacheKey(IEnumerable<HistoryEntry> entries)
    {
        var hash = new HashCode();
        foreach (var entry in entries)
        {
            hash.Add(entry.FilePath, StringComparer.OrdinalIgnoreCase);
            hash.Add(entry.FileSizeBytes);
            hash.Add(entry.CapturedAt);
            hash.Add(entry.Kind);
            hash.Add(entry.UploadUrl, StringComparer.OrdinalIgnoreCase);
            hash.Add(entry.UploadProvider, StringComparer.OrdinalIgnoreCase);
            hash.Add(entry.UploadError, StringComparer.OrdinalIgnoreCase);
        }

        return hash.ToHashCode().ToString("X8");
    }

    private void RenderStickerItems()
    {
        StickerStack.Children.Clear();
        ReleaseHistoryCards(_stickerItems);
        _stickerItems = _filteredStickerItems.Take(_stickerRenderCount).ToList();
        AppendGroupedHistoryItems(StickerStack, _stickerItems);
        UpdateHistoryCardsNearView();
        PrimeHistoryThumbnailLoads(_stickerItems);
    }

    private void StickerPanel_ScrollChanged(object sender, ScrollChangedEventArgs e)
    {
        QueueHistoryCardsNearView();
        if (e.VerticalOffset + e.ViewportHeight < e.ExtentHeight - 420)
            return;

        AppendNextStickerHistoryPage();
    }

    private void AppendNextStickerHistoryPage()
    {
        if (_stickerRenderCount >= _filteredStickerItems.Count)
            return;

        var previousCount = _stickerRenderCount;
        _stickerRenderCount = Math.Min(_stickerRenderCount + HistoryAppendPageSize, _filteredStickerItems.Count);
        var appendCount = _stickerRenderCount - previousCount;
        if (appendCount <= 0)
            return;
        var appended = _filteredStickerItems.GetRange(previousCount, appendCount);

        _stickerItems.AddRange(appended);
        AppendGroupedHistoryItems(StickerStack, appended);
        QueueHistoryCardsNearView();
        var lookahead = Math.Min(HistoryLookaheadCount, _filteredStickerItems.Count - _stickerRenderCount);
        PrimeHistoryThumbnailLoads(appended, _filteredStickerItems, _stickerRenderCount, Math.Max(0, lookahead));
    }

    /// <summary>Only leaves room for the cards. Those near the view are made afterwards.</summary>
    private void AppendGroupedHistoryItems(System.Windows.Controls.Panel target, IEnumerable<HistoryItemVM> items)
    {
        WrapPanel? currentWrap = target.Children.Count > 0 ? target.Children[target.Children.Count - 1] as WrapPanel : null;
        DateTime? currentDate = currentWrap?.Tag is DateTime tagDate ? tagDate : null;

        var updatedWraps = new HashSet<WrapPanel>();
        foreach (var item in items)
        {
            var itemDate = item.Entry.CapturedAt.Date;
            if (currentWrap is null || currentDate != itemDate)
            {
                if (target.Children.Count > 0)
                {
                    target.Children.Add(new Border
                    {
                        Height = 1,
                        Background = Theme.Brush(Theme.BorderSubtle),
                        Margin = new Thickness(0, 16, 0, 0)
                    });
                }

                target.Children.Add(new TextBlock
                {
                    Text = FormatHistoryGroupLabel(itemDate),
                    FontSize = 14,
                    FontWeight = FontWeights.SemiBold,
                    FontFamily = UiChrome.UiFontFamily,
                    Foreground = Theme.Brush(Theme.TextPrimary),
                    Margin = new Thickness(0, 12, 0, 8)
                });

                currentWrap = CreateHistoryWrapPanel(itemDate);
                target.Children.Add(currentWrap);
                currentDate = itemDate;
            }

            currentWrap.Children.Add(new HistoryCardSpace(item, new System.Windows.Size(HistoryCardFullWidth, EstimatedPictureCardHeight + HistoryCardHorizontalGap)));
            updatedWraps.Add(currentWrap);
        }

        foreach (var wrap in updatedWraps)
            UpdateHistoryWrapPanelCardWidths(wrap);
    }

    private WrapPanel CreateHistoryWrapPanel(DateTime itemDate)
    {
        var wrap = new WrapPanel
        {
            Tag = itemDate,
            // The cards have room around them. This lines the outer ones up with the rest of the page.
            Margin = new Thickness(-HistoryCardMargin, 0, -HistoryCardMargin, 0),
            HorizontalAlignment = System.Windows.HorizontalAlignment.Stretch
        };
        wrap.Loaded += (_, _) => UpdateHistoryWrapPanelCardWidths(wrap);
        wrap.SizeChanged += (_, _) => UpdateHistoryWrapPanelCardWidths(wrap);
        return wrap;
    }

    private static void UpdateHistoryWrapPanelCardWidths(WrapPanel wrap)
    {
        var availableWidth = wrap.ActualWidth;
        if (double.IsNaN(availableWidth) || double.IsInfinity(availableWidth) || availableWidth <= 0)
            return;

        var minimumOuterWidth = HistoryCardMinWidth + HistoryCardHorizontalGap;
        var maxColumns = Math.Max(1, (int)Math.Floor(availableWidth / minimumOuterWidth));
        var columns = Math.Max(1, (int)Math.Round(availableWidth / HistoryCardFullWidth));
        columns = Math.Min(columns, maxColumns);

        var targetWidth = Math.Floor(availableWidth / columns) - HistoryCardHorizontalGap;
        if (availableWidth >= minimumOuterWidth)
            targetWidth = Math.Clamp(targetWidth, HistoryCardMinWidth, HistoryCardMaxWidth);
        else
            targetWidth = Math.Max(0, availableWidth - HistoryCardHorizontalGap);

        for (int i = 0; i < wrap.Children.Count; i++)
        {
            if (wrap.Children[i] is HistoryCardSpace space)
                space.Resize(targetWidth);
            else if (wrap.Children[i] is Border { Tag: HistoryItemVM } card && Math.Abs(card.Width - targetWidth) > 0.5)
                card.Width = targetWidth;
        }
    }

    private static double GetHistoryCardImageHeight(double cardWidth)
    {
        if (double.IsNaN(cardWidth) || double.IsInfinity(cardWidth) || cardWidth <= 0)
            return Math.Round(HistoryCardPreferredWidth * HistoryCardImageAspectRatio);

        return Math.Clamp(
            Math.Round(cardWidth * HistoryCardImageAspectRatio),
            88d,
            132d);
    }

    private static string FormatHistoryGroupLabel(DateTime date) =>
        date == DateTime.Today ? LocalizationService.Translate("Today")
        : date == DateTime.Today.AddDays(-1) ? LocalizationService.Translate("Yesterday")
        : date.ToString("MMMM d, yyyy", LocalizationService.CurrentCulture);

    private static void ShowHistoryFileMissingError(string? filePath = null)
    {
        var fileName = string.IsNullOrWhiteSpace(filePath) ? "" : Path.GetFileName(filePath);
        var detail = string.IsNullOrWhiteSpace(fileName)
            ? LocalizationService.Translate("The saved file is no longer on disk.")
            : string.Format(LocalizationService.Translate("The saved file is no longer on disk: {0}"), fileName);
        ToastWindow.ShowError(
            LocalizationService.Translate("File missing"),
            detail + "\n" + LocalizationService.Translate("Restore the file or capture it again from History."),
            filePath);
    }

    private static long TryGetFileLength(string filePath)
    {
        try { return new FileInfo(filePath).Length; }
        catch { return 0; }
    }

    // Asked for all of them again with every page that is added, so the disk is only asked once.
    private static long GetHistoryItemFileSize(HistoryItemVM item) =>
        item.Entry.FileSizeBytes > 0 ? item.Entry.FileSizeBytes : item.FileLength ??= TryGetFileLength(item.Entry.FilePath);

    /// <summary>"1 capture" in English. The other languages have one text for every number.</summary>
    internal static string SingularIfOne(int count, string text) =>
        count == 1 && LocalizationService.CurrentLanguageCode == LocalizationService.DefaultLanguageCode ? text.TrimEnd('s') : text;

    private static string FormatFileBackedHistoryCountText(
        int visibleCount,
        int totalCount,
        string singularLabel,
        string pluralLabel,
        string sizeText,
        bool filterActive)
    {
        // Callers pass the English singular/plural nouns; translate here, the
        // single entry point, so the count line is never a mix of languages.
        var singular = LocalizationService.Translate(singularLabel);
        var plural = LocalizationService.Translate(pluralLabel);

        if (filterActive)
        {
            var totalLabel = totalCount == 1 ? singular : plural;
            return string.Format(LocalizationService.Translate("{0} of {1} {2} shown by filter"), visibleCount, totalCount, totalLabel) + " · " + sizeText;
        }

        var visibleLabel = visibleCount == 1 ? singular : plural;
        return $"{visibleCount} {visibleLabel} · {sizeText}";
    }
}
