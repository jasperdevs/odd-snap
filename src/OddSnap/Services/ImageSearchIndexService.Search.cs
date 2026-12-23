using System.IO;
using System.Text;
using Microsoft.Data.Sqlite;
using OddSnap.Models;

namespace OddSnap.Services;

public sealed partial class ImageSearchIndexService
{
    private async Task<Dictionary<string, int>> SearchTextIndexAsync(IEnumerable<string> allowedPaths, string normalizedQuery, ImageSearchSourceOptions sources, bool exactMatch, CancellationToken cancellationToken)
    {
        var textCacheKey = BuildTextScoreCacheKey(allowedPaths, normalizedQuery, sources, exactMatch);
        lock (_gate)
        {
            if (_textScoreCache.TryGetValue(textCacheKey, out var cached))
                return new Dictionary<string, int>(cached, StringComparer.OrdinalIgnoreCase);
        }

        return await Task.Run(() =>
        {
            var allowed = allowedPaths.ToHashSet(StringComparer.OrdinalIgnoreCase);
            var results = new Dictionary<string, int>(StringComparer.OrdinalIgnoreCase);
            using var connection = OpenConnection();
            bool useFileName = sources.HasFlag(ImageSearchSourceOptions.FileName), useText = sources.HasFlag(ImageSearchSourceOptions.Ocr);

            // Which pictures have the words next to each other, in this order. The index knows that: reading the
            // whole text of every match to look for them took three times as long as the search itself.
            var together = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
            if (useText)
            {
                using var phrase = connection.CreateCommand();
                phrase.CommandText = "SELECT filePath FROM image_search_fts WHERE image_search_fts MATCH $query LIMIT 5000;";
                phrase.Parameters.AddWithValue("$query", BuildPhraseQuery(normalizedQuery, exactMatch));
                try
                {
                    using var found = phrase.ExecuteReader();
                    while (found.Read())
                        together.Add(found.GetString(0));
                }
                catch (SqliteException ex)
                {
                    // Then the order is only what the index makes of it.
                    AppDiagnostics.LogWarning("history.search-phrase", ex.Message);
                }
            }

            cancellationToken.ThrowIfCancellationRequested();
            using var command = connection.CreateCommand();
            command.CommandText = """
                SELECT filePath, fileName, bm25(image_search_fts, 2.0, 1.2) AS rank
                FROM image_search_fts
                WHERE image_search_fts MATCH $query
                ORDER BY rank
                LIMIT 5000;
                """;
            command.Parameters.AddWithValue("$query", BuildFtsQuery(normalizedQuery, sources, exactMatch, GetVocabulary(connection)));

            using var reader = command.ExecuteReader();
            while (reader.Read())
            {
                cancellationToken.ThrowIfCancellationRequested();
                var filePath = reader.GetString(0);
                if (!allowed.Contains(filePath))
                    continue;

                var fileName = reader.IsDBNull(1) ? "" : reader.GetString(1);
                var ftsRank = reader.IsDBNull(2) ? 0d : reader.GetDouble(2);
                // The index has matched and ranked it. Put matching names first, then the words next to each other.
                var score = 1 + ConvertFtsRankToScore(ftsRank, exactMatch);
                if (useFileName)
                    score += ImageSearchQueryMatcher.ScoreNormalized(normalizedQuery, "", fileName, exactMatch);
                if (together.Contains(filePath))
                    score += 650;
                results[filePath] = score;
            }

            lock (_gate)
                SetCacheEntry_NoLock(textCacheKey, new Dictionary<string, int>(results, StringComparer.OrdinalIgnoreCase), _textScoreCache, _textScoreCacheNodes, _textScoreCacheOrder);

            return results;
        }, cancellationToken).ConfigureAwait(false);
    }

    /// <summary>A word in the index, in how many pictures it is, and what it looks like when lookalike letters are the same.</summary>
    internal readonly record struct KnownWord(string Text, int Pictures)
    {
        public string Look { get; } = FoldLookalikes(Text);
    }

    /// <summary>
    /// Every word has to match, in any order, and the last letters may still be missing. Text that was misread
    /// ("rn" as "m", "l" as "1") is found too, and so are the closest words when hardly any picture has the word as typed.
    /// Pictures with the words as typed still come first.
    /// </summary>
    internal static string BuildFtsQuery(string normalizedQuery, ImageSearchSourceOptions sources, bool exactMatch, IReadOnlyList<KnownWord> vocabulary)
    {
        var columns = string.Join(' ', new[]
        {
            sources.HasFlag(ImageSearchSourceOptions.FileName) ? "fileName" : "",
            sources.HasFlag(ImageSearchSourceOptions.Ocr) ? "ocrText" : ""
        }.Where(column => column.Length > 0));

        if (exactMatch)
            return $"{{{columns}}} : \"{normalizedQuery}\"";

        var words = normalizedQuery.Split(' ', StringSplitOptions.RemoveEmptyEntries).Select(word =>
        {
            var similar = FindMisreadWords(word, vocabulary);
            if (vocabulary.Where(known => known.Text.StartsWith(word, StringComparison.Ordinal)).Sum(known => known.Pictures) < FewPictures)
                similar = similar.Union(FindSimilarWords(word, vocabulary)).ToList();
            return similar.Count == 0
                ? $"\"{word}\"*"
                : $"({string.Join(" OR ", similar.Prepend(word).Select(value => $"\"{value}\"*"))})";
        });
        return $"{{{columns}}} : ({string.Join(" AND ", words)})";
    }

    /// <summary>The words as typed, next to each other in the text of a picture. The last one may still be unfinished.</summary>
    internal static string BuildPhraseQuery(string normalizedQuery, bool exactMatch) =>
        $"{{ocrText}} : \"{normalizedQuery}\"{(exactMatch ? "" : "*")}";

    // A typo can be in a screenshot too, so one or two pictures with the word don't prove it was typed right.
    private const int FewPictures = 3;

    /// <summary>Letters that text recognition mixes up become one letter.</summary>
    internal static string FoldLookalikes(string word) =>
        word.Replace("rn", "m").Replace("vv", "w").Replace('0', 'o').Replace('1', 'l').Replace('i', 'l').Replace('5', 's');

    /// <summary>Words that look like the typed one, or start like it. They are the same word, read wrong.</summary>
    private static List<string> FindMisreadWords(string word, IReadOnlyList<KnownWord> vocabulary)
    {
        if (word.Length < 3)
            return [];

        // A zero with a line through it is often read as an "e". Only for numbers: "feel" is not "fool".
        bool number = word.Any(char.IsDigit);
        var look = Fold(FoldLookalikes(word));
        return vocabulary
            .Where(known => Fold(known.Look).StartsWith(look, StringComparison.Ordinal) &&
                            !known.Text.StartsWith(word, StringComparison.Ordinal) &&
                            // "100" is not "look", and "look" is not "100".
                            known.Text.Take(word.Length).Any(number ? char.IsDigit : char.IsLetter))
            .OrderByDescending(known => known.Pictures)
            .Take(16)
            .Select(known => known.Text)
            .ToList();

        string Fold(string value) => number ? value.Replace('e', 'o') : value;
    }

    /// <summary>
    /// One typo is forgiven from four letters, two from eight, also while the end is still missing. Numbers have to be right.
    /// </summary>
    private static List<string> FindSimilarWords(string word, IReadOnlyList<KnownWord> vocabulary)
    {
        if (word.Length < 4 || word.Any(char.IsDigit))
            return [];

        int allowed = word.Length >= 8 ? 2 : 1;
        return vocabulary
            .Where(known => known.Text.Length >= word.Length - allowed && !known.Text.StartsWith(word, StringComparison.Ordinal))
            .Select(known => (Word: known, Distance: TypoDistance(word, known.Text, allowed, unfinished: true)))
            .Where(candidate => candidate.Distance <= allowed)
            .OrderBy(candidate => candidate.Distance)
            .ThenBy(candidate => Math.Abs(candidate.Word.Text.Length - word.Length))
            .ThenByDescending(candidate => candidate.Word.Pictures)
            .Take(8)
            .Select(candidate => candidate.Word.Text)
            .ToList();
    }

    /// <summary>Letters added, left out, replaced or swapped with their neighbor. Stops counting past the limit.</summary>
    /// <param name="unfinished">Compare with the start of the second word, wherever it fits best.</param>
    internal static int TypoDistance(string a, string b, int limit, bool unfinished = false)
    {
        // Nothing after this can be part of the best start.
        if (unfinished && b.Length > a.Length + limit)
            b = b[..(a.Length + limit)];
        int width = b.Length + 1;
        Span<int> rows = width <= 128 ? stackalloc int[3 * width] : new int[3 * width];
        var beforePrevious = rows[..width];
        var previous = rows.Slice(width, width);
        var current = rows[(2 * width)..];
        for (int j = 0; j <= b.Length; j++)
            previous[j] = j;

        for (int i = 1; i <= a.Length; i++)
        {
            current[0] = i;
            int best = i;
            for (int j = 1; j <= b.Length; j++)
            {
                int cost = a[i - 1] == b[j - 1] ? 0 : 1;
                int value = Math.Min(Math.Min(current[j - 1] + 1, previous[j] + 1), previous[j - 1] + cost);
                if (i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1])
                    value = Math.Min(value, beforePrevious[j - 2] + 1);
                current[j] = value;
                best = Math.Min(best, value);
            }

            if (best > limit)
                return limit + 1;
            var spare = beforePrevious;
            beforePrevious = previous;
            previous = current;
            current = spare;
        }

        if (!unfinished)
            return previous[b.Length];
        int closest = previous[0];
        foreach (int value in previous)
            closest = Math.Min(closest, value);
        return closest;
    }

    /// <summary>
    /// Does one search that finds nothing, in no pictures. The first search opens the index, reads its words and
    /// gets the code for all of it ready, which took a third of a second: this way that is over before someone types.
    /// </summary>
    public void WarmSearch()
    {
        try
        {
            SearchAsync([], "a", ImageSearchSourceOptions.All).GetAwaiter().GetResult();
        }
        catch (Exception ex) when (ex is SqliteException or IOException or ObjectDisposedException or InvalidOperationException or OperationCanceledException)
        {
            AppDiagnostics.LogWarning("history.search-warm", ex.Message);
        }
    }

    private (int Version, IReadOnlyList<KnownWord> Words)? _vocabulary;

    /// <summary>Every word in the index, reread only after it changed.</summary>
    private IReadOnlyList<KnownWord> GetVocabulary(SqliteConnection connection)
    {
        int version;
        lock (_gate)
        {
            version = _version;
            if (_vocabulary is { } cached && cached.Version == version)
                return cached.Words;
        }

        var words = new List<KnownWord>();
        using var command = connection.CreateCommand();
        command.CommandText = """
            CREATE VIRTUAL TABLE IF NOT EXISTS temp.image_search_words USING fts5vocab('main', 'image_search_fts', 'row');
            SELECT term, doc FROM temp.image_search_words WHERE length(term) < 32;
            """;
        using (var reader = command.ExecuteReader())
        {
            while (reader.Read())
                words.Add(new KnownWord(reader.GetString(0), reader.GetInt32(1)));
        }

        lock (_gate)
            _vocabulary = (version, words);
        return words;
    }

    private static int ConvertFtsRankToScore(double ftsRank, bool exactMatch)
    {
        if (double.IsNaN(ftsRank) || double.IsInfinity(ftsRank))
            return 0;

        var score = (int)Math.Round(Math.Max(0, -ftsRank) * (exactMatch ? 120 : 80));
        return Math.Clamp(score, 0, exactMatch ? 1800 : 1200);
    }

    private string BuildSearchCacheKey(IEnumerable<string> allowedPaths, string normalizedQuery, ImageSearchSourceOptions sources, bool exactMatch)
    {
        var scopeKey = BuildAllowedPathsKey(allowedPaths);
        lock (_gate)
            return $"{_version}|{(int)sources}|{(exactMatch ? 1 : 0)}|{scopeKey}|{normalizedQuery}";
    }

    private string BuildTextScoreCacheKey(IEnumerable<string> allowedPaths, string normalizedQuery, ImageSearchSourceOptions sources, bool exactMatch)
    {
        var scopeKey = BuildAllowedPathsKey(allowedPaths);
        lock (_gate)
            return $"{_version}|text|{(int)sources}|{(exactMatch ? 1 : 0)}|{scopeKey}|{normalizedQuery}";
    }

    private static string BuildAllowedPathsKey(IEnumerable<string> allowedPaths)
    {
        var hash = new HashCode();
        int count = 0;
        foreach (var path in allowedPaths)
        {
            hash.Add(path, StringComparer.OrdinalIgnoreCase);
            count++;
        }

        return $"{count}:{hash.ToHashCode():X8}";
    }

    private static string GetStatusText(ImageSearchIndexRecord record) => record.OcrState switch
    {
        ImageSearchOcrState.Pending => "Pending index",
        ImageSearchOcrState.Indexed when !record.HasText => "No text",
        ImageSearchOcrState.Indexed => "OCR ready",
        ImageSearchOcrState.RetryableEmpty => "Indexing OCR",
        ImageSearchOcrState.RetryableError => "OCR error",
        ImageSearchOcrState.Failed => "OCR failed",
        _ => "Indexed"
    };

    private static string BuildDiagnosticsText(ImageSearchIndexRecord? record, string ocrText, string fallbackFileName)
    {
        if (record is null)
            return $"Status: Pending index\nFile: {fallbackFileName}";

        var parts = new List<string>
        {
            $"Status: {GetStatusText(record)}",
            $"Indexed: {record.IndexedAt.ToLocalTime():g}"
        };

        if (record.OcrRetryCount > 0)
            parts.Add($"OCR retries: {record.OcrRetryCount}");
        if (record.NextOcrRetryUtcTicks > 0)
            parts.Add($"Next retry: {new DateTime(record.NextOcrRetryUtcTicks, DateTimeKind.Utc).ToLocalTime():g}");
        if (!string.IsNullOrWhiteSpace(ocrText))
            parts.Add($"OCR: {TrimForDiagnostics(ocrText)}");
        if (!string.IsNullOrWhiteSpace(record.LastError))
            parts.Add($"Last error: {TrimForDiagnostics(record.LastError)}");

        return string.Join("\n", parts);
    }

    private static string DescribeMatch(string ocrText, string fallbackFileName, string query, ImageSearchSourceOptions sources, bool exactMatch)
    {
        var normalizedQuery = ImageSearchQueryMatcher.Normalize(query);
        if (string.IsNullOrWhiteSpace(normalizedQuery))
            return "";

        var matchedSources = new List<string>(3);
        var normalizedFileName = ImageSearchQueryMatcher.Normalize(Path.GetFileNameWithoutExtension(fallbackFileName));
        var normalizedOcr = ImageSearchQueryMatcher.Normalize(ocrText);

        if (sources.HasFlag(ImageSearchSourceOptions.FileName) &&
            ImageSearchQueryMatcher.ScorePreNormalized(normalizedQuery, "", normalizedFileName, exactMatch) > 0)
            matchedSources.Add("file name");

        if (sources.HasFlag(ImageSearchSourceOptions.Ocr) &&
            ImageSearchQueryMatcher.ScorePreNormalized(normalizedQuery, normalizedOcr, "", exactMatch) > 0)
            matchedSources.Add("OCR");

        return matchedSources.Count == 0 ? "" : $"Match: {string.Join(" + ", matchedSources)}";
    }

    private static string TrimForDiagnostics(string value)
    {
        var trimmed = value.Trim();
        return trimmed.Length <= 220 ? trimmed : $"{trimmed[..217]}...";
    }

    private void InvalidateSearchCaches_NoLock()
    {
        _searchResultCache.Clear();
        _searchResultCacheNodes.Clear();
        _searchResultCacheOrder.Clear();
        _textScoreCache.Clear();
        _textScoreCacheNodes.Clear();
        _textScoreCacheOrder.Clear();
    }

    private static void SetCacheEntry_NoLock<T>(
        string key,
        T value,
        Dictionary<string, T> cache,
        Dictionary<string, LinkedListNode<string>> nodes,
        LinkedList<string> order)
    {
        if (cache.ContainsKey(key))
        {
            cache[key] = value;
            TouchCacheKey_NoLock(key, nodes, order);
            return;
        }

        cache[key] = value;
        var node = order.AddFirst(key);
        nodes[key] = node;

        while (cache.Count > MaxSearchCacheEntries)
        {
            var last = order.Last;
            if (last is null)
                break;

            order.RemoveLast();
            nodes.Remove(last.Value);
            cache.Remove(last.Value);
        }
    }

    private static void TouchCacheKey_NoLock(string key, Dictionary<string, LinkedListNode<string>> nodes, LinkedList<string> order)
    {
        if (!nodes.TryGetValue(key, out var node))
            return;

        order.Remove(node);
        order.AddFirst(node);
    }
}
