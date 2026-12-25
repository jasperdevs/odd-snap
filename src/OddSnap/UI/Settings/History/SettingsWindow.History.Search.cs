using System.IO;
using System.Linq;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using OddSnap.Helpers;
using OddSnap.Models;
using OddSnap.Services;

namespace OddSnap.UI;

public partial class SettingsWindow
{
    private void RefreshImageSearchTexts()
    {
        RefreshImageSearchTexts(_allHistoryItems);
    }

    private void RefreshImageSearchTexts(IEnumerable<HistoryItemVM> items)
    {
        foreach (var item in items)
        {
            // The others are looked up when they get their card.
            item.SearchMetadataHydrated = false;
            if (item.Card is null && _settingsService.Settings.ShowImageSearchDiagnostics)
                continue;

            HydrateHistoryItemSearchMetadata(item);
            RefreshHistoryCardTextMetadata(item);
        }

        UpdateImageSearchPlaceholderText();
    }

    private void ApplyImageSearchFilter()
    {
        if (HistoryCategoryCombo.SelectedIndex != 0)
            return;

        var sources = _settingsService.Settings.ImageSearchSources;
        var exactMatch = _settingsService.Settings.ImageSearchExactMatch;

        if (!_settingsService.Settings.ShowImageSearchBar)
        {
            CancelImageSearchWork();
            ApplyImmediateImageFilter("", sources, exactMatch);
            return;
        }

        var query = _imageSearchQuery.Trim();
        CancelImageSearchWork();
        if (string.IsNullOrWhiteSpace(query) || sources == ImageSearchSourceOptions.None)
        {
            EnsureMaterializedImageHistoryItems(_historyRenderCount <= 0 ? ImageHistoryPageSize : _historyRenderCount);
            ApplyImmediateImageFilter(query, sources, exactMatch);
            SetImageSearchLoading(false, forceIndexed: true);
            return;
        }

        // The index answers within a few frames. Keep the current list until then instead of drawing twice.
        SetImageSearchLoading(true, forceIndexed: true);
        _searchFilterCts = new CancellationTokenSource();
        _ = ApplyIndexedImageSearchAsync(++_searchFilterVersion, query, sources, _searchFilterCts.Token);
    }

    private void ApplyImmediateImageFilter(string query, ImageSearchSourceOptions sources, bool exactMatch)
    {
        var filteredItems = ApplyHistoryUploadFilter(RankLocalImageItems(query, sources, exactMatch)).ToList();
        ShowFilteredHistoryItems(filteredItems, string.IsNullOrWhiteSpace(query)
            ? Math.Max(_historyRenderCount, ImageHistoryPageSize)
            : HistoryAppendPageSize);

        long visibleBytes = 0;
        foreach (var item in _filteredHistoryItems)
            visibleBytes += GetHistoryItemFileSize(item);

        var uploadFilterActive = IsHistoryUploadFilterActive();
        var searchEnabled = sources != ImageSearchSourceOptions.None;
        var usingSearch = searchEnabled && !string.IsNullOrWhiteSpace(query);
        var usingSearchAndUploadFilter = usingSearch && uploadFilterActive;
        var sizeStr = FormatStorageSize(visibleBytes);
        var totalCount = _allImageHistoryEntries.Count;
        if (usingSearch)
        {
            HistoryCountText.Text = FormatImageSearchMatchCountText(_filteredHistoryItems.Count, sizeStr);
        }
        else if (uploadFilterActive)
        {
            HistoryCountText.Text = FormatImageUploadFilterCountText(_filteredHistoryItems.Count, totalCount, sizeStr);
        }
        else
        {
            var loadedCount = _filteredHistoryItems.Count;
            var loadedPrefix = totalCount > loadedCount
                ? string.Format(LocalizationService.Translate("{0} of {1} captures loaded"), loadedCount, totalCount)
                : SingularIfOne(loadedCount, string.Format(LocalizationService.Translate("{0} captures"), loadedCount));
            HistoryCountText.Text = loadedPrefix + " · " + sizeStr;
        }

        if (_filteredHistoryItems.Count == 0)
        {
            if (!searchEnabled && !string.IsNullOrWhiteSpace(query))
                ShowHistoryEmptyState("Search sources are off", "Enable file name or OCR search to use this query.");
            else if (usingSearchAndUploadFilter)
                ShowHistoryEmptyState("No screenshots match this search and filter", "Search and upload filters matched 0 saved screenshots.");
            else if (usingSearch)
                ShowHistoryEmptyState("No screenshots match your search", "Search matched 0 saved screenshots.");
            else if (uploadFilterActive)
                ShowHistoryEmptyState("No screenshots match this filter", "Filter matched 0 saved screenshots.");
            else
                ShowHistoryEmptyState("No captures yet", "Screenshots will appear here after capture.");
        }
        else
        {
            HideHistoryEmptyState();
        }

        UpdateImageSearchStatus();
        UpdateImageSearchActionButtons();
        UpdateHistoryActionButtons();
    }

    /// <summary>The service counts in English: "Indexing screenshots 12/80".</summary>
    private static string DescribeIndexing(string status)
    {
        const string start = "Indexing screenshots";
        return status.StartsWith(start, StringComparison.OrdinalIgnoreCase)
            ? LocalizationService.Translate(start) + status[start.Length..]
            : status;
    }

    /// <summary>
    /// The first of them get their cards. An unchanged list keeps the cards it has, which can be fewer than are
    /// wanted now: a search shows the first page of the same list.
    /// </summary>
    private void ShowFilteredHistoryItems(List<HistoryItemVM> items, int count)
    {
        bool isSame = _useVirtualizedImageHistory == ShouldUseVirtualizedImageHistory(items) && HasSameHistorySequence(_filteredHistoryItems, items);
        _filteredHistoryItems = items;
        ForgetHiddenSelection();
        _historyRenderCount = Math.Min(isSame && !_useVirtualizedImageHistory ? Math.Max(count, _historyItems.Count) : count, items.Count);
        if (!isSame || !_useVirtualizedImageHistory && _historyRenderCount > _historyItems.Count)
            RenderHistoryItems();
        else if (_useVirtualizedImageHistory)
            UpdateVirtualizedHistoryViewport();
    }

    private List<HistoryItemVM> RankLocalImageItems(string query, ImageSearchSourceOptions sources, bool exactMatch)
    {
        var normalizedQuery = ImageSearchQueryMatcher.Normalize(query);
        if (string.IsNullOrWhiteSpace(normalizedQuery))
        {
            if (IsHistoryUploadFilterActive())
                EnsureAllImageHistoryItemsMaterialized();
            else
                EnsureMaterializedImageHistoryItems(_historyRenderCount <= 0 ? ImageHistoryPageSize : _historyRenderCount);
            var fullList = _allHistoryItems.ToList();
            RememberImmediateSearch(normalizedQuery, sources, exactMatch, fullList);
            return fullList;
        }

        var allowFileName = sources.HasFlag(ImageSearchSourceOptions.FileName);
        var allowOcr = sources.HasFlag(ImageSearchSourceOptions.Ocr);
        if (!allowFileName && !allowOcr)
        {
            EnsureMaterializedImageHistoryItems(_historyRenderCount <= 0 ? ImageHistoryPageSize : _historyRenderCount);
            var fullList = _allHistoryItems.ToList();
            RememberImmediateSearch(normalizedQuery, sources, exactMatch, fullList);
            return fullList;
        }

        EnsureAllImageHistoryItemsMaterialized();
        IEnumerable<HistoryItemVM> candidateItems = _allHistoryItems;
        if (CanReuseImmediateSearchScope(normalizedQuery, sources, exactMatch))
            candidateItems = _lastImmediateSearchResults;

        if (allowOcr && candidateItems.Count() < HistoryVirtualizationThreshold)
            HydrateHistoryItemsForSearch(candidateItems);

        var rankedItems = candidateItems
            .Select(item => new
            {
                Item = item,
                Score = ScoreLocalImageItem(
                    normalizedQuery,
                    item,
                    allowFileName,
                    allowOcr && item.SearchMetadataHydrated,
                    exactMatch)
            })
            .Where(x => x.Score > 0)
            .OrderByDescending(x => x.Score)
            .ThenByDescending(x => x.Item.Entry.CapturedAt)
            .Select(x => x.Item)
            .ToList();

        RememberImmediateSearch(normalizedQuery, sources, exactMatch, rankedItems);
        return rankedItems;
    }

    private static int ScoreLocalImageItem(string normalizedQuery, HistoryItemVM item, bool allowFileName, bool allowOcr, bool exactMatch)
    {
        if (string.IsNullOrWhiteSpace(normalizedQuery))
            return 1;

        var searchableText = allowOcr ? item.NormalizedSearchText : "";
        var fileName = allowFileName ? item.NormalizedFileNameSearchText : "";
        return ImageSearchQueryMatcher.ScorePreNormalized(normalizedQuery, searchableText, fileName, exactMatch);
    }

    private async Task ApplyIndexedImageSearchAsync(int version, string query, ImageSearchSourceOptions sources, CancellationToken cancellationToken)
    {
        bool searchFailed = false;
        try
        {
            var exactMatch = _settingsService.Settings.ImageSearchExactMatch;
            if (string.IsNullOrWhiteSpace(query) || sources == ImageSearchSourceOptions.None)
                return;

            var entries = _historyService.ImageEntries;
            var searchStarted = System.Diagnostics.Stopwatch.StartNew();
            var rankedEntries = await Task.Run(
                () => _imageSearchIndexService.SearchAsync(
                    entries,
                    query,
                    sources,
                    exactMatch,
                    cancellationToken),
                cancellationToken);

            if (_isClosed || !IsLoaded || version != _searchFilterVersion || cancellationToken.IsCancellationRequested)
                return;

            long indexMs = searchStarted.ElapsedMilliseconds;
            searchStarted.Restart();
            EnsureAllImageHistoryItemsMaterialized();
            var filtered = new List<HistoryItemVM>(rankedEntries.Count);
            foreach (var entry in rankedEntries)
            {
                cancellationToken.ThrowIfCancellationRequested();
                if (!_allHistoryItemsByPath.TryGetValue(entry.FilePath, out var vm))
                    continue;

                filtered.Add(vm);
            }

            if (_isClosed || !IsLoaded || version != _searchFilterVersion || cancellationToken.IsCancellationRequested)
                return;

            var filteredItems = ApplyHistoryUploadFilter(filtered).ToList();
            var uploadFilterActive = IsHistoryUploadFilterActive();
            long visibleBytes = 0;
            foreach (var item in filteredItems)
                visibleBytes += GetHistoryItemFileSize(item);

            ShowFilteredHistoryItems(filteredItems, HistoryAppendPageSize);

            var sizeStr = FormatStorageSize(visibleBytes);
            HistoryCountText.Text = FormatImageSearchMatchCountText(_filteredHistoryItems.Count, sizeStr);

            if (_filteredHistoryItems.Count == 0 && uploadFilterActive)
                ShowHistoryEmptyState("No screenshots match this search and filter", "Search and upload filters matched 0 saved screenshots.");
            else if (_filteredHistoryItems.Count == 0)
                ShowHistoryEmptyState("No screenshots match your search", "Search matched 0 saved screenshots.");
            else
                HideHistoryEmptyState();

            UpdateImageSearchStatus();
            SetImageSearchLoading(false, forceIndexed: true);
            UpdateImageSearchActionButtons();
            UpdateHistoryActionButtons();
            // What was typed is not written down, only how long it was.
            AppDiagnostics.LogInfo(
                "history.search-images",
                $"letters={query.Length} found={filteredItems.Count}/{entries.Count} indexMs={indexMs} elapsedMs={searchStarted.ElapsedMilliseconds}");
        }
        catch (OperationCanceledException)
        {
        }
        catch (Exception ex)
        {
            searchFailed = true;
            AppDiagnostics.LogError("settings.image-search", ex);
        }
        finally
        {
            if (!_isClosed && IsLoaded && version == _searchFilterVersion)
                SetImageSearchLoading(false, forceIndexed: true);

            if (!_isClosed && IsLoaded && version == _searchFilterVersion && searchFailed)
                HistorySearchStatusText.Text = LocalizationService.Translate("Search failed");
        }
    }

    private static string FormatImageSearchMatchCountText(int matchedCount, string sizeText)
        => SingularIfOne(matchedCount, string.Format(LocalizationService.Translate("{0} captures"), matchedCount)) + " · " + sizeText;

    private static string FormatImageUploadFilterCountText(int filteredCount, int totalCount, string sizeText)
    {
        return string.Format(LocalizationService.Translate("{0} of {1} captures shown by filter"), filteredCount, totalCount)
            + " · " + sizeText;
    }

    private static bool HasSameHistorySequence(IReadOnlyList<HistoryItemVM> left, IReadOnlyList<HistoryItemVM> right)
    {
        if (ReferenceEquals(left, right))
            return true;
        if (left.Count != right.Count)
            return false;

        for (int i = 0; i < left.Count; i++)
        {
            if (!left[i].Entry.FilePath.Equals(right[i].Entry.FilePath, StringComparison.OrdinalIgnoreCase))
                return false;
        }

        return true;
    }

    private void UpdateImageSearchStatus()
    {
        if (HistoryCategoryCombo.SelectedIndex != 0)
        {
            HistorySearchStatusText.Text = "";
            return;
        }

        if (!_settingsService.Settings.ShowImageSearchBar)
        {
            HistorySearchStatusText.Text = "";
            return;
        }

        var status = _imageSearchIndexService.StatusText;
        if (status.StartsWith("Indexing screenshots", StringComparison.OrdinalIgnoreCase))
        {
            HistorySearchStatusText.Text = DescribeIndexing(status);
            return;
        }

        if (_settingsService.Settings.ImageSearchExactMatch)
        {
            HistorySearchStatusText.Text = "";
            return;
        }

        var sources = _settingsService.Settings.ImageSearchSources;
        if (sources == ImageSearchSourceOptions.None)
        {
            HistorySearchStatusText.Text = LocalizationService.Translate("Search off");
            return;
        }

        if (string.IsNullOrWhiteSpace(_imageSearchQuery))
        {
            HistorySearchStatusText.Text = "";
            return;
        }

        HistorySearchStatusText.Text = "";
    }

    private void SetImageSearchLoading(bool isLoading, bool forceIndexed = false)
    {
        ImageSearchLoadingBar.Visibility = isLoading ? Visibility.Visible : Visibility.Collapsed;
        if (HistoryCategoryCombo.SelectedIndex == 0)
            UpdateImageSearchStatus();
    }

    private void CancelImageSearchWork()
    {
        _imageSearchDebounceTimer.Stop();
        _searchFilterCts?.Cancel();
        _searchFilterCts?.Dispose();
        _searchFilterCts = null;
        if (HistoryPanelPage.Page is not null) // nothing is shown on a page that was never built
            SetImageSearchLoading(false, forceIndexed: true);
    }

    private bool CanReuseImmediateSearchScope(string normalizedQuery, ImageSearchSourceOptions sources, bool exactMatch)
    {
        return !string.IsNullOrWhiteSpace(_lastImmediateSearchQuery) &&
               sources == _lastImmediateSearchSources &&
               exactMatch == _lastImmediateSearchExactMatch &&
               normalizedQuery.StartsWith(_lastImmediateSearchQuery, StringComparison.Ordinal);
    }

    private void RememberImmediateSearch(string normalizedQuery, ImageSearchSourceOptions sources, bool exactMatch, List<HistoryItemVM> results)
    {
        _lastImmediateSearchQuery = normalizedQuery;
        _lastImmediateSearchSources = sources;
        _lastImmediateSearchExactMatch = exactMatch;
        _lastImmediateSearchResults = results;
    }

    private void UpdateImageSearchUi()
    {
        var isImages = HistoryCategoryCombo.SelectedIndex == 0;
        var isText = HistoryCategoryCombo.SelectedIndex == 1;
        var isColors = HistoryCategoryCombo.SelectedIndex == 3;
        var isCodes = HistoryCategoryCombo.SelectedIndex == 5;
        var showSearch = (isImages && _settingsService.Settings.ShowImageSearchBar) ||
                         isText ||
                         isColors ||
                         isCodes;
        ImageSearchRow.Visibility = showSearch ? Visibility.Visible : Visibility.Collapsed;
        ImageSearchFiltersBtn.Visibility = isImages ? Visibility.Visible : Visibility.Collapsed;
        if (!isImages)
            ImageSearchLoadingBar.Visibility = Visibility.Collapsed;
        if (showSearch)
        {
            if (isImages)
                LoadImageSearchSources();

            var expectedText = isImages
                ? _imageSearchQuery
                : isText
                    ? _ocrSearchQuery
                    : isColors
                        ? _colorSearchQuery
                        : _codeSearchQuery;
            if (!string.Equals(ImageSearchBox.Text, expectedText, StringComparison.Ordinal))
            {
                _suppressHistorySearchBoxTextEvents = true;
                try { ImageSearchBox.Text = expectedText; }
                finally { _suppressHistorySearchBoxTextEvents = false; }
            }

            UpdateImageSearchPlaceholderText();
        }
        else
        {
            if (isImages)
                CancelImageSearchWork();
            HistorySearchStatusText.Text = "";
        }

        UpdateImageSearchActionButtons();
        UpdateImageSearchPlaceholderText();
        UpdateHistoryActionButtons();
    }

}
