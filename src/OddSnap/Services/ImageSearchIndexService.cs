using System.Drawing;
using System.IO;
using System.Text;
using Microsoft.Data.Sqlite;
using OddSnap.Models;

namespace OddSnap.Services;

public enum ImageSearchOcrState
{
    Pending = 0,
    Indexed = 1,
    RetryableEmpty = 2,
    RetryableError = 3,
    Failed = 4
}

public sealed class ImageSearchIndexRecord
{
    public string FilePath { get; set; } = "";
    public long FileLengthBytes { get; set; }
    public long LastWriteTimeUtcTicks { get; set; }
    public string OcrLanguageTag { get; set; } = "";
    public string OcrEngineId { get; set; } = "";
    public bool OcrCompleted { get; set; }
    public ImageSearchOcrState OcrState { get; set; } = ImageSearchOcrState.Pending;
    public int OcrRetryCount { get; set; }
    public long NextOcrRetryUtcTicks { get; set; }
    public string OcrText { get; set; } = "";
    /// <summary>Whether text was found. The records kept in memory only have this: the text stays in the database.</summary>
    public bool HasText { get; set; }
    public DateTime IndexedAt { get; set; }
    public string? LastError { get; set; }
}

public sealed class ImageSearchRecordDiagnostics
{
    public string FilePath { get; init; } = "";
    public string StatusText { get; init; } = "";
    public string DetailsText { get; init; } = "";
    public string MatchText { get; init; } = "";
}

public static class ImageSearchQueryMatcher
{
    public static IReadOnlyList<T> Rank<T>(IEnumerable<T> items, string query, Func<T, string> searchableTextSelector, Func<T, string> fileNameSelector, Func<T, DateTime> capturedAtSelector, bool exactMatch = false)
    {
        var normalizedQuery = Normalize(query);
        if (string.IsNullOrWhiteSpace(normalizedQuery))
            return items.OrderByDescending(capturedAtSelector).ToList();

        return items
            .Select(item => new { Item = item, Score = ScoreNormalized(normalizedQuery, searchableTextSelector(item), fileNameSelector(item), exactMatch) })
            .Where(x => x.Score > 0)
            .OrderByDescending(x => x.Score)
            .ThenByDescending(x => capturedAtSelector(x.Item))
            .Select(x => x.Item)
            .ToList();
    }

    public static int Score(string query, string searchableText, string fileName, bool exactMatch = false)
    {
        var normalizedQuery = Normalize(query);
        return ScoreNormalized(normalizedQuery, searchableText, fileName, exactMatch);
    }

    public static int ScoreNormalized(string normalizedQuery, string searchableText, string fileName, bool exactMatch = false)
    {
        if (string.IsNullOrWhiteSpace(normalizedQuery))
            return 1;

        var normalizedText = Normalize(searchableText);
        var normalizedFile = Normalize(fileName);
        return ScoreCore(normalizedQuery, normalizedText, normalizedFile, exactMatch);
    }

    public static int ScorePreNormalized(string normalizedQuery, string normalizedSearchText, string normalizedFileName, bool exactMatch = false)
    {
        if (string.IsNullOrWhiteSpace(normalizedQuery))
            return 1;

        return ScoreCore(normalizedQuery, normalizedSearchText, normalizedFileName, exactMatch);
    }

    private static int ScoreCore(string normalizedQuery, string normalizedSearchText, string normalizedFileName, bool exactMatch)
    {
        var queryTokens = Tokenize(normalizedQuery).ToArray();
        if (queryTokens.Length == 0)
            return 1;

        var searchTokens = Tokenize(normalizedSearchText).ToArray();
        var fileTokens = Tokenize(normalizedFileName).ToArray();
        var searchTokenSet = searchTokens.ToHashSet(StringComparer.Ordinal);
        var fileTokenSet = fileTokens.ToHashSet(StringComparer.Ordinal);

        int score = 0;

        if (normalizedFileName == normalizedQuery) score += 1000;
        if (normalizedSearchText == normalizedQuery) score += 900;

        if (ContainsTokenSequence(fileTokens, queryTokens))
            score += 700;
        if (ContainsTokenSequence(searchTokens, queryTokens))
            score += 650;
        if (ContainsTokenPrefixSequence(fileTokens, queryTokens))
            score += 600;
        if (ContainsTokenPrefixSequence(searchTokens, queryTokens))
            score += 560;

        if (exactMatch)
        {
            if (queryTokens.Length == 1)
            {
                var token = queryTokens[0];
                if (fileTokenSet.Contains(token)) score += 120;
                if (searchTokenSet.Contains(token)) score += 100;
            }

            return score;
        }

        foreach (var token in queryTokens)
        {
            if (fileTokenSet.Contains(token) || fileTokens.Any(value => value.StartsWith(token, StringComparison.Ordinal)))
                score += 20;
            if (searchTokenSet.Contains(token) || searchTokens.Any(value => value.StartsWith(token, StringComparison.Ordinal)))
                score += 12;
        }

        var matchedTokens = queryTokens.Count(token =>
            fileTokenSet.Contains(token) ||
            searchTokenSet.Contains(token) ||
            fileTokens.Any(value => value.StartsWith(token, StringComparison.Ordinal)) ||
            searchTokens.Any(value => value.StartsWith(token, StringComparison.Ordinal)));
        var minimumMatchedTokens = queryTokens.Length switch
        {
            <= 1 => 1,
            2 => 2,
            3 => 2,
            _ => queryTokens.Length - 1
        };
        if (matchedTokens < minimumMatchedTokens)
            return 0;

        if (matchedTokens == queryTokens.Length)
            score += 50;
        else
            score += matchedTokens * 8;

        return score;
    }

    public static string Normalize(string input)
    {
        if (string.IsNullOrWhiteSpace(input))
            return "";

        var sb = new StringBuilder(input.Length);
        bool lastWasSpace = false;
        foreach (var ch in input.ToLowerInvariant())
        {
            var normalized = char.IsLetterOrDigit(ch) ? ch : ' ';
            if (normalized == ' ')
            {
                if (lastWasSpace)
                    continue;
                lastWasSpace = true;
                sb.Append(' ');
            }
            else
            {
                lastWasSpace = false;
                sb.Append(normalized);
            }
        }

        return sb.ToString().Trim();
    }

    private static IEnumerable<string> Tokenize(string input) =>
        input.Split(' ', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries).Where(token => token.Length > 0);

    private static bool ContainsTokenSequence(IReadOnlyList<string> haystack, IReadOnlyList<string> needle)
    {
        if (needle.Count == 0 || haystack.Count < needle.Count)
            return false;

        for (int i = 0; i <= haystack.Count - needle.Count; i++)
        {
            bool match = true;
            for (int j = 0; j < needle.Count; j++)
            {
                if (!haystack[i + j].Equals(needle[j], StringComparison.Ordinal))
                {
                    match = false;
                    break;
                }
            }

            if (match)
                return true;
        }

        return false;
    }

    private static bool ContainsTokenPrefixSequence(IReadOnlyList<string> haystack, IReadOnlyList<string> needle)
    {
        if (needle.Count == 0 || haystack.Count < needle.Count)
            return false;

        for (int i = 0; i <= haystack.Count - needle.Count; i++)
        {
            bool match = true;
            for (int j = 0; j < needle.Count; j++)
            {
                if (!haystack[i + j].StartsWith(needle[j], StringComparison.Ordinal))
                {
                    match = false;
                    break;
                }
            }

            if (match)
                return true;
        }

        return false;
    }
}

public sealed partial class ImageSearchIndexService : IDisposable
{
    private const int SearchDatabaseSchemaVersion = 4;
    private const int MaxOcrRetryCount = 4;
    private const int MaxConcurrentIndexTasks = 2;
    private const int RecentEntriesToCheck = 32;
    private static readonly string LegacyAppDataIndexPath = Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "OddSnap", "history", "image_search_index.json");
    private static readonly string LegacyDbPath = Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "OddSnap", "history", "image_search_index.db");
    private static readonly string LegacyHistoryIndexPath = Path.Combine(HistoryService.HistoryDir, "image_search_index.json");

    private readonly string _databasePath;
    private readonly object _gate = new();
    private readonly CancellationTokenSource _lifetimeCts = new();
    private readonly SemaphoreSlim _syncGate = new(1, 1);
    private readonly Dictionary<string, ImageSearchIndexRecord> _records = new(StringComparer.OrdinalIgnoreCase);
    private readonly Dictionary<string, List<string>> _searchResultCache = new(StringComparer.OrdinalIgnoreCase);
    private readonly LinkedList<string> _searchResultCacheOrder = new();
    private readonly Dictionary<string, LinkedListNode<string>> _searchResultCacheNodes = new(StringComparer.OrdinalIgnoreCase);
    private readonly Dictionary<string, Dictionary<string, int>> _textScoreCache = new(StringComparer.OrdinalIgnoreCase);
    private readonly LinkedList<string> _textScoreCacheOrder = new();
    private readonly Dictionary<string, LinkedListNode<string>> _textScoreCacheNodes = new(StringComparer.OrdinalIgnoreCase);
    private IReadOnlyList<HistoryEntry> _pendingEntries = Array.Empty<HistoryEntry>();
    private int _pendingTotal;
    private string? _pendingOcrLanguageTag;
    private bool _syncRequested;
    private bool _syncLoopRunning;
    private bool _disposed;
    private int _disposeResourcesStarted;
    private int _version;
    private volatile string _statusText = "Search index idle";
    private Task? _syncLoopTask;
    private const int MaxSearchCacheEntries = 12;

    public event Action? Changed;
    public event Action<string>? StatusChanged;

    public ImageSearchIndexService() : this(HistoryService.DatabasePath)
    {
    }

    internal ImageSearchIndexService(string databasePath) => _databasePath = databasePath;

    public int Version { get { lock (_gate) return _version; } }
    // Without the lock: the window asks for this all the time, and must not wait for what is being written.
    public string StatusText => _statusText;

    public void Load()
    {
        lock (_gate)
        {
            Directory.CreateDirectory(Path.GetDirectoryName(_databasePath)!);
            EnsureDatabase_NoLock();
            if (!IsDatabaseCurrent_NoLock())
                MigrateDatabase_NoLock();

            // Whether the files are still there is not asked here: Settings waits for this, and history, which
            // everything found is looked up in, has already been checked.
            LoadIndex_NoLock();
            if (_databasePath == HistoryService.DatabasePath)
                CleanupLegacySearchArtifacts_NoLock();
        }

        SetStatus("Search index ready");
    }

    /// <summary>Whether an earlier version read any of the pictures. Doesn't load the index.</summary>
    internal static bool HasOlderReadings(string databasePath)
    {
        if (!File.Exists(databasePath))
            return false;

        using var connection = new SqliteConnection($"Data Source={databasePath};Mode=ReadOnly");
        connection.Open();
        using var command = connection.CreateCommand();
        // An index from before the engine was written down is brought up to date when History opens.
        command.CommandText = "SELECT count(*) FROM pragma_table_info('image_search_records') WHERE name = 'ocrEngineId';";
        if ((long)command.ExecuteScalar()! == 0)
            return false;

        command.CommandText = "SELECT EXISTS(SELECT 1 FROM image_search_records WHERE ocrEngineId <> $engine);";
        command.Parameters.AddWithValue("$engine", OcrService.EngineId);
        return (long)command.ExecuteScalar()! != 0;
    }

    public bool TryGetRecord(string filePath, out ImageSearchIndexRecord record)
    {
        lock (_gate)
            return _records.TryGetValue(filePath, out record!);
    }

    public ImageSearchRecordDiagnostics GetDiagnostics(string filePath, string fallbackFileName, string? query = null, ImageSearchSourceOptions sources = ImageSearchSourceOptions.All, bool exactMatch = false)
    {
        ImageSearchIndexRecord? record;
        lock (_gate)
            _records.TryGetValue(filePath, out record);

        var ocrText = record?.HasText == true ? ReadOcrText(filePath) : "";
        return new ImageSearchRecordDiagnostics
        {
            FilePath = filePath,
            StatusText = record is null ? "Pending index" : GetStatusText(record),
            DetailsText = BuildDiagnosticsText(record, ocrText, fallbackFileName),
            MatchText = string.IsNullOrWhiteSpace(query) ? "" : DescribeMatch(ocrText, fallbackFileName, query!, sources, exactMatch)
        };
    }

    /// <summary>For the cards in History: whether the text was read, and whether there was any.</summary>
    public string GetStatusText(string filePath) =>
        TryGetRecord(filePath, out var record) ? GetStatusText(record) : "Pending index";

    public int CountReadyEntries(IReadOnlyList<HistoryEntry> entries, string? ocrLanguageTag)
    {
        var existingEntries = entries
            .Where(entry => entry.Kind == HistoryKind.Image && File.Exists(entry.FilePath))
            .ToList();

        return existingEntries.Count - FindEntriesToRefresh(existingEntries, ocrLanguageTag).Count;
    }

    public int CountPendingEntries(IReadOnlyList<HistoryEntry> entries, string? ocrLanguageTag)
    {
        var existingEntries = entries
            .Where(entry => entry.Kind == HistoryKind.Image && File.Exists(entry.FilePath))
            .ToList();

        return FindEntriesToRefresh(existingEntries, ocrLanguageTag).Count;
    }

    /// <summary>Forgets what was read and reads it again. Not for the window's own thread: it waits for the database.</summary>
    public void ReindexAll(IReadOnlyList<HistoryEntry> entries, string? ocrLanguageTag)
    {
        if (_disposed)
            return;

        var imageEntries = entries.Where(e => e.Kind == HistoryKind.Image && File.Exists(e.FilePath)).ToList();
        lock (_gate)
        {
            DeleteAllFromDatabase_NoLock(imageEntries.Select(entry => entry.FilePath));
            foreach (var entry in imageEntries)
                _records.Remove(entry.FilePath);

            InvalidateSearchCaches_NoLock();
            _version++;
        }

        SetStatus(imageEntries.Count == 0
            ? "Search index ready"
            : $"Indexing screenshots 0/{imageEntries.Count}");
        NotifyChanged();
        RequestSync(imageEntries, ocrLanguageTag);
    }

    public void ReindexFiles(IReadOnlyList<HistoryEntry> entries, string? ocrLanguageTag)
    {
        if (_disposed || entries.Count == 0)
            return;

        var filteredEntries = entries.Where(e => e.Kind == HistoryKind.Image).ToList();
        if (filteredEntries.Count == 0)
            return;

        lock (_gate)
        {
            foreach (var entry in filteredEntries)
            {
                _records.Remove(entry.FilePath);
                DeleteFromDatabase_NoLock(entry.FilePath);
            }

            InvalidateSearchCaches_NoLock();
            _version++;
        }

        NotifyChanged();
        RequestSync(filteredEntries, ocrLanguageTag);
    }

    /// <param name="onlyChanged">
    /// History has just changed, for a new capture for example. Only the latest entries and those that are not in the
    /// index yet can need anything, so the files of the others, which can be thousands, are left alone.
    /// </param>
    public void RequestSync(IReadOnlyList<HistoryEntry> entries, string? ocrLanguageTag, bool onlyChanged = false)
    {
        if (_disposed)
            return;

        // Checking thousands of files would freeze the window that asked.
        _ = Task.Run(() => QueueSync(entries, ocrLanguageTag, onlyChanged));
    }

    private void QueueSync(IReadOnlyList<HistoryEntry> entries, string? ocrLanguageTag, bool onlyChanged)
    {
        var images = entries.Where(e => e.Kind == HistoryKind.Image).ToList();
        IEnumerable<HistoryEntry> candidates = images;
        if (onlyChanged)
        {
            lock (_gate)
                candidates = SelectChanged(images, _records, ocrLanguageTag, OcrService.EngineId);
        }

        var pendingEntries = candidates
            .Where(e => File.Exists(e.FilePath))
            .OrderByDescending(e => e.CapturedAt)
            .ThenBy(e => e.FilePath, StringComparer.OrdinalIgnoreCase)
            .ToList();

        lock (_gate)
        {
            if (_disposed)
                return;

            // Do not lose a check of everything that is still waiting.
            _pendingEntries = onlyChanged && _syncRequested
                ? pendingEntries.Concat(_pendingEntries).DistinctBy(e => e.FilePath, StringComparer.OrdinalIgnoreCase).ToList()
                : pendingEntries;
            _pendingTotal = onlyChanged ? images.Count : pendingEntries.Count;
            _pendingOcrLanguageTag = ocrLanguageTag;
            _syncRequested = true;
        }

        StartSyncLoopIfNeeded();
    }

    /// <summary>
    /// The entries worth looking at after a change. A picture that was edited moves to the front of history, so the
    /// first ones are always included, even when they are in the index.
    /// </summary>
    internal static List<HistoryEntry> SelectChanged(
        IReadOnlyList<HistoryEntry> images,
        IReadOnlyDictionary<string, ImageSearchIndexRecord> records,
        string? ocrLanguageTag,
        string ocrEngineId) =>
        images.Where((entry, position) =>
            position < RecentEntriesToCheck ||
            !records.TryGetValue(entry.FilePath, out var record) ||
            NeedsReading(record, ocrLanguageTag, ocrEngineId)).ToList();

    public async Task<IReadOnlyList<HistoryEntry>> SearchAsync(IReadOnlyList<HistoryEntry> entries, string query, ImageSearchSourceOptions sources, bool exactMatch = false, CancellationToken cancellationToken = default)
    {
        var normalizedQuery = ImageSearchQueryMatcher.Normalize(query);
        if (string.IsNullOrWhiteSpace(normalizedQuery))
            return entries.OrderByDescending(e => e.CapturedAt).ToList();

        if (sources == ImageSearchSourceOptions.None)
            return entries.OrderByDescending(e => e.CapturedAt).ToList();

        var entryMap = entries.ToDictionary(entry => entry.FilePath, StringComparer.OrdinalIgnoreCase);
        var searchCacheKey = BuildSearchCacheKey(entryMap.Keys, normalizedQuery, sources, exactMatch);
        lock (_gate)
        {
            if (_searchResultCache.TryGetValue(searchCacheKey, out var cachedPaths))
            {
                return cachedPaths
                    .Where(entryMap.ContainsKey)
                    .Select(path => entryMap[path])
                    .ToList();
            }
        }

        var textScores = new Dictionary<string, int>(StringComparer.OrdinalIgnoreCase);
        try
        {
            if (sources.HasFlag(ImageSearchSourceOptions.FileName) || sources.HasFlag(ImageSearchSourceOptions.Ocr))
                textScores = await SearchTextIndexAsync(entryMap.Keys, normalizedQuery, sources, exactMatch, cancellationToken).ConfigureAwait(false);
        }
        catch (SqliteException ex)
        {
            HistoryRepair.RepairNextTime(_databasePath, ex);
            throw;
        }

        var entriesSnapshot = entries as HistoryEntry[] ?? entries.ToArray();
        var ranked = await Task.Run(() =>
        {
            var rankedInner = new List<(HistoryEntry Entry, int Score)>(entriesSnapshot.Length);
            foreach (var entry in entriesSnapshot)
            {
                cancellationToken.ThrowIfCancellationRequested();
                textScores.TryGetValue(entry.FilePath, out var textScore);
                if (textScore > 0)
                    rankedInner.Add((entry, textScore));
            }

            return rankedInner.OrderByDescending(x => x.Score).ThenByDescending(x => x.Entry.CapturedAt).Select(x => x.Entry).ToList();
        }, cancellationToken).ConfigureAwait(false);

        lock (_gate)
            SetCacheEntry_NoLock(searchCacheKey, ranked.Select(entry => entry.FilePath).ToList(), _searchResultCache, _searchResultCacheNodes, _searchResultCacheOrder);

        return ranked;
    }

    public void Dispose()
    {
        Task? syncLoopTask;
        lock (_gate)
        {
            if (_disposed)
                return;

            _disposed = true;
            _syncRequested = false;
            _pendingEntries = Array.Empty<HistoryEntry>();
            _pendingOcrLanguageTag = null;
            syncLoopTask = _syncLoopTask;
        }

        _lifetimeCts.Cancel();

        if (syncLoopTask is null || syncLoopTask.IsCompleted || WaitForSyncLoopToSettle(syncLoopTask, TimeSpan.FromMilliseconds(250)))
        {
            DisposeSyncResources();
            return;
        }

        _ = syncLoopTask.ContinueWith(
            _ => DisposeSyncResources(),
            CancellationToken.None,
            TaskContinuationOptions.ExecuteSynchronously,
            TaskScheduler.Default);
    }

    private static bool WaitForSyncLoopToSettle(Task task, TimeSpan timeout)
    {
        try
        {
            return task.Wait(timeout);
        }
        catch (AggregateException ex)
        {
            var flattened = ex.Flatten();
            if (flattened.InnerExceptions.All(inner => inner is OperationCanceledException))
                return true;

            AppDiagnostics.LogError("image-search.dispose-sync-loop", flattened);
            return true;
        }
    }

    private void DisposeSyncResources()
    {
        if (Interlocked.Exchange(ref _disposeResourcesStarted, 1) != 0)
            return;

        _syncGate.Dispose();
        _lifetimeCts.Dispose();
    }

    public void TrimMemory()
    {
        lock (_gate)
        {
            _vocabulary = null;
            InvalidateSearchCaches_NoLock();
        }
    }
}
