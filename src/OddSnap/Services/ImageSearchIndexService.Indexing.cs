using System.Drawing;
using System.IO;
using System.Text;
using Microsoft.Data.Sqlite;
using OddSnap.Helpers;
using OddSnap.Models;

namespace OddSnap.Services;

public sealed partial class ImageSearchIndexService
{
    private async Task RunSyncLoopSafelyAsync(CancellationToken cancellationToken)
    {
        try
        {
            await EnsureSyncLoopAsync(cancellationToken).ConfigureAwait(false);
        }
        catch (OperationCanceledException) when (cancellationToken.IsCancellationRequested)
        {
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError("image-search.indexing", ex);
            SetStatus("Indexing failed. Existing search data is still available.");
        }
        finally
        {
            lock (_gate)
                _syncLoopRunning = false;

            bool shouldRestart;
            lock (_gate)
                shouldRestart = _syncRequested && !_disposed;
            if (shouldRestart)
                StartSyncLoopIfNeeded();
        }
    }

    private async Task EnsureSyncLoopAsync(CancellationToken cancellationToken)
    {
        await _syncGate.WaitAsync(cancellationToken).ConfigureAwait(false);

        try
        {
            while (!_disposed)
            {
                cancellationToken.ThrowIfCancellationRequested();
                IReadOnlyList<HistoryEntry> snapshot;
                string? languageTag;
                int total;

                lock (_gate)
                {
                    snapshot = _pendingEntries;
                    languageTag = _pendingOcrLanguageTag;
                    total = _pendingTotal;
                    _syncRequested = false;
                }

                await SyncSnapshotAsync(snapshot, total, languageTag, cancellationToken).ConfigureAwait(false);

                lock (_gate)
                {
                    if (!_syncRequested)
                        break;
                }
            }
        }
        finally
        {
            try { _syncGate.Release(); } catch { }
        }
    }

    private void StartSyncLoopIfNeeded()
    {
        bool shouldStart;
        lock (_gate)
        {
            shouldStart = !_disposed && !_syncLoopRunning;
            if (shouldStart)
                _syncLoopRunning = true;
        }

        if (shouldStart)
            _syncLoopTask = Task.Run(() => RunSyncLoopSafelyAsync(_lifetimeCts.Token), _lifetimeCts.Token);
    }

    private async Task SyncSnapshotAsync(IReadOnlyList<HistoryEntry> entries, int totalCount, string? ocrLanguageTag, CancellationToken cancellationToken)
    {
        var syncStarted = PerformanceTrace.Timestamp();
        cancellationToken.ThrowIfCancellationRequested();
        var pending = FindEntriesToRefresh(entries, ocrLanguageTag);

        if (pending.Count == 0)
        {
            SetStatus("Search index ready");
            return;
        }

        int completedCount = Math.Max(0, totalCount - pending.Count);
        SetStatus($"Indexing screenshots {completedCount}/{totalCount}");

        await Parallel.ForEachAsync(
            pending,
            new ParallelOptions { MaxDegreeOfParallelism = MaxConcurrentIndexTasks, CancellationToken = cancellationToken },
            async (entry, itemCancellationToken) =>
            {
                ImageSearchIndexRecord? existingRecord;
                lock (_gate)
                    _records.TryGetValue(entry.FilePath, out existingRecord);

                try
                {
                    itemCancellationToken.ThrowIfCancellationRequested();
                    var workload = existingRecord is not null &&
                                   existingRecord.OcrState is ImageSearchOcrState.RetryableEmpty or ImageSearchOcrState.RetryableError
                        ? OcrWorkload.Full
                        : OcrWorkload.Fast;
                    var record = await BuildRecordAsync(entry, ocrLanguageTag, workload, itemCancellationToken).ConfigureAwait(false);
                    itemCancellationToken.ThrowIfCancellationRequested();
                    record = MergeRetryState(record, existingRecord);
                    lock (_gate)
                    {
                        UpsertDatabaseRecord_NoLock(record);
                        _records[entry.FilePath] = CreateResidentRecord(record);
                        InvalidateSearchCaches_NoLock();
                        _version++;
                    }
                }
                catch (OperationCanceledException) when (itemCancellationToken.IsCancellationRequested)
                {
                    throw;
                }
                catch (Exception ex)
                {
                    var failedRecord = MergeRetryState(new ImageSearchIndexRecord
                    {
                        FilePath = entry.FilePath,
                        FileLengthBytes = TryGetFileLength(entry.FilePath),
                        LastWriteTimeUtcTicks = TryGetLastWriteTicks(entry.FilePath),
                        OcrLanguageTag = ocrLanguageTag ?? "",
                        OcrEngineId = OcrService.EngineId,
                        OcrCompleted = false,
                        OcrState = ImageSearchOcrState.RetryableError,
                        IndexedAt = DateTime.UtcNow,
                        LastError = ex.Message
                    }, existingRecord);
                    lock (_gate)
                    {
                        UpsertDatabaseRecord_NoLock(failedRecord);
                        _records[entry.FilePath] = CreateResidentRecord(failedRecord);
                        InvalidateSearchCaches_NoLock();
                        _version++;
                    }
                }

                var currentCompleted = Interlocked.Increment(ref completedCount);
                SetStatus($"Indexing screenshots {currentCompleted}/{totalCount}");
                if (currentCompleted % 12 == 0 || currentCompleted == totalCount)
                {
                    NotifyChanged();
                }
            }).ConfigureAwait(false);

        SetStatus($"Indexed {totalCount} screenshot{(totalCount == 1 ? "" : "s")}");
        PerformanceTrace.LogIfSlow(
            "perf.history.index-sync",
            syncStarted,
            TimeSpan.FromMilliseconds(500),
            $"pending={pending.Count} total={totalCount}");
        NotifyChanged();
    }

    private async Task<ImageSearchIndexRecord> BuildRecordAsync(HistoryEntry entry, string? ocrLanguageTag, OcrWorkload workload, CancellationToken cancellationToken)
    {
        var recordStarted = PerformanceTrace.Timestamp();
        cancellationToken.ThrowIfCancellationRequested();
        using var bitmap = BitmapPerf.LoadDetached(entry.FilePath);
        string ocrText = "";
        string? ocrError = null;

        try
        {
            ocrText = await OcrService.RecognizeAsync(bitmap, ocrLanguageTag, workload, cancellationToken).ConfigureAwait(false);
            cancellationToken.ThrowIfCancellationRequested();
        }
        catch (Exception ex)
        {
            ocrError = ex.Message;
        }

        ImageSearchOcrState ocrState;
        int retryCount = 0;
        long nextRetryTicks = 0;
        if (string.IsNullOrWhiteSpace(ocrError))
        {
            ocrState = ImageSearchOcrState.Indexed;
        }
        else
        {
            retryCount = 1;
            nextRetryTicks = GetNextRetryUtc(0).Ticks;
            ocrState = ImageSearchOcrState.RetryableError;
        }

        var record = new ImageSearchIndexRecord
        {
            FilePath = entry.FilePath,
            FileLengthBytes = TryGetFileLength(entry.FilePath),
            LastWriteTimeUtcTicks = TryGetLastWriteTicks(entry.FilePath),
            OcrLanguageTag = ocrLanguageTag ?? "",
            OcrEngineId = OcrService.EngineId,
            OcrCompleted = string.IsNullOrWhiteSpace(ocrError),
            OcrState = ocrState,
            OcrRetryCount = retryCount,
            NextOcrRetryUtcTicks = nextRetryTicks,
            OcrText = ocrText.Trim(),
            IndexedAt = DateTime.UtcNow,
            LastError = ocrError ?? ""
        };
        PerformanceTrace.LogIfSlow(
            "perf.history.index-record",
            recordStarted,
            TimeSpan.FromMilliseconds(250),
            $"{Path.GetFileName(entry.FilePath)} workload={workload}");
        return record;
    }

    /// <summary>The files are looked at after the lock is released, so a search never has to wait for the disk.</summary>
    private List<HistoryEntry> FindEntriesToRefresh(IReadOnlyList<HistoryEntry> entries, string? ocrLanguageTag)
    {
        var known = new List<(HistoryEntry Entry, ImageSearchIndexRecord? Record)>(entries.Count);
        lock (_gate)
        {
            foreach (var entry in entries)
                known.Add((entry, _records.GetValueOrDefault(entry.FilePath)));
        }

        return known
            .Where(item => item.Record is null ||
                           NeedsReading(item.Record, ocrLanguageTag, OcrService.EngineId) ||
                           HasFileChanged(item.Record, item.Entry.FilePath))
            .Select(item => item.Entry)
            .ToList();
    }

    private static bool HasFileChanged(ImageSearchIndexRecord record, string filePath)
    {
        try
        {
            // One look at the disk for both.
            var file = new FileInfo(filePath);
            return record.FileLengthBytes != file.Length || record.LastWriteTimeUtcTicks != file.LastWriteTimeUtc.Ticks;
        }
        catch
        {
            return record.FileLengthBytes != 0 || record.LastWriteTimeUtcTicks != 0;
        }
    }

    /// <summary>Whether the text has to be read, or read again, going by the index alone.</summary>
    private static bool NeedsReading(ImageSearchIndexRecord record, string? ocrLanguageTag, string ocrEngineId)
    {
        if (!string.Equals(record.OcrLanguageTag ?? "", ocrLanguageTag ?? "", StringComparison.OrdinalIgnoreCase) ||
            !string.Equals(record.OcrEngineId ?? "", ocrEngineId, StringComparison.OrdinalIgnoreCase))
            return true;

        // One that failed waits for its next try, and is left alone after the last one.
        return NeedsOcrRetry(record) || (!record.OcrCompleted && record.OcrState == ImageSearchOcrState.Indexed);
    }

    private static ImageSearchIndexRecord MergeRetryState(ImageSearchIndexRecord current, ImageSearchIndexRecord? previous)
    {
        if (current.OcrState == ImageSearchOcrState.Indexed)
        {
            current.OcrRetryCount = 0;
            current.NextOcrRetryUtcTicks = 0;
            return current;
        }

        var previousRetryCount = previous?.OcrRetryCount ?? 0;
        var nextRetryCount = Math.Min(previousRetryCount + 1, MaxOcrRetryCount);
        current.OcrRetryCount = nextRetryCount;
        current.NextOcrRetryUtcTicks = nextRetryCount >= MaxOcrRetryCount
            ? 0
            : GetNextRetryUtc(previousRetryCount).Ticks;
        if (nextRetryCount >= MaxOcrRetryCount)
            current.OcrState = ImageSearchOcrState.Failed;
        return current;
    }

    private void LoadIndex_NoLock()
    {
        _records.Clear();
        LoadRecordsFromDatabase_NoLock();
    }

    private void NotifyChanged()
    {
        var handlers = Changed;
        if (handlers is null)
            return;

        foreach (Action handler in handlers.GetInvocationList())
        {
            try
            {
                handler();
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogError("image-search.changed", ex);
            }
        }
    }

    private void SetStatus(string status)
    {
        _statusText = status;

        var handlers = StatusChanged;
        if (handlers is null)
            return;

        foreach (Action<string> handler in handlers.GetInvocationList())
        {
            try
            {
                handler(status);
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogError("image-search.status", ex);
            }
        }
    }

    private static long TryGetFileLength(string filePath)
    {
        try { return new FileInfo(filePath).Length; }
        catch { return 0; }
    }

    private static long TryGetLastWriteTicks(string filePath)
    {
        try { return File.GetLastWriteTimeUtc(filePath).Ticks; }
        catch { return 0; }
    }

    private static DateTime GetNextRetryUtc(int completedRetryCount)
    {
        var minutes = completedRetryCount switch
        {
            <= 0 => 2,
            1 => 10,
            2 => 30,
            _ => 120
        };
        return DateTime.UtcNow.AddMinutes(minutes);
    }

    private static bool NeedsOcrRetry(ImageSearchIndexRecord record)
    {
        if (record.OcrState is not (ImageSearchOcrState.RetryableEmpty or ImageSearchOcrState.RetryableError))
            return false;

        if (record.OcrRetryCount >= MaxOcrRetryCount)
            return false;

        if (record.NextOcrRetryUtcTicks <= 0)
            return true;

        return DateTime.UtcNow.Ticks >= record.NextOcrRetryUtcTicks;
    }

    private const string CreateRecordsSql = """
        CREATE TABLE IF NOT EXISTS image_search_records (
            filePath TEXT PRIMARY KEY NOT NULL,
            fileName TEXT NOT NULL,
            ocrText TEXT NOT NULL,
            indexedAt TEXT NOT NULL,
            ocrState INTEGER NOT NULL,
            ocrRetryCount INTEGER NOT NULL,
            nextOcrRetryUtcTicks INTEGER NOT NULL,
            fileLengthBytes INTEGER NOT NULL DEFAULT 0,
            lastWriteTimeUtcTicks INTEGER NOT NULL DEFAULT 0,
            ocrLanguageTag TEXT NOT NULL DEFAULT '',
            ocrEngineId TEXT NOT NULL DEFAULT '',
            ocrCompleted INTEGER NOT NULL DEFAULT 0,
            lastError TEXT NOT NULL DEFAULT ''
        );
        CREATE INDEX IF NOT EXISTS idx_image_search_records_state_retry
            ON image_search_records(ocrState, nextOcrRetryUtcTicks);
        CREATE INDEX IF NOT EXISTS idx_image_search_records_indexed_at
            ON image_search_records(indexedAt DESC);
        """;

    private const string CreateFtsSql = """
        CREATE VIRTUAL TABLE IF NOT EXISTS image_search_fts USING fts5(
            filePath UNINDEXED,
            fileName,
            ocrText,
            tokenize = 'unicode61'
        );
        """;

    private const string RebuildFtsSql = "DROP TABLE IF EXISTS image_search_fts;" + CreateFtsSql + """
        INSERT INTO image_search_fts(filePath, fileName, ocrText)
            SELECT filePath, fileName, ocrText FROM image_search_records;
        """;

    private void EnsureDatabase_NoLock()
    {
        using var connection = OpenConnection();
        using var command = connection.CreateCommand();
        command.CommandText = CreateRecordsSql + CreateFtsSql + """
            CREATE TABLE IF NOT EXISTS image_search_meta (
                key TEXT PRIMARY KEY NOT NULL,
                value TEXT NOT NULL
            );
            """;
        command.ExecuteNonQuery();
    }

    private bool IsDatabaseCurrent_NoLock()
    {
        using var connection = OpenConnection();
        using var command = connection.CreateCommand();
        command.CommandText = "SELECT value FROM image_search_meta WHERE key = 'schemaVersion' LIMIT 1;";
        var result = command.ExecuteScalar()?.ToString();
        return int.TryParse(result, out var version) && version == SearchDatabaseSchemaVersion;
    }

    /// <summary>
    /// Makes the tables of an earlier version again from the text they hold, so no picture has to be read again.
    /// All or nothing: when it is interrupted, the next start finds the old tables and tries again.
    /// </summary>
    private void MigrateDatabase_NoLock()
    {
        using var connection = OpenConnection();
        var columns = GetAvailableColumns_NoLock(connection, "image_search_records");
        // The first versions did not have all of these. Versions up to 3 also kept the name and text a second time.
        string OrElse(string column, string otherwise) => columns.Contains(column) ? $"COALESCE({column}, {otherwise})" : otherwise;

        using var transaction = connection.BeginTransaction();
        using var command = connection.CreateCommand();
        command.Transaction = transaction;
        command.CommandText = $"""
            DROP INDEX IF EXISTS idx_image_search_records_state_retry;
            DROP INDEX IF EXISTS idx_image_search_records_indexed_at;
            DROP TABLE IF EXISTS image_search_records_old;
            ALTER TABLE image_search_records RENAME TO image_search_records_old;
            {CreateRecordsSql}
            INSERT INTO image_search_records
                SELECT filePath, fileName, ocrText, indexedAt, ocrState, ocrRetryCount, nextOcrRetryUtcTicks,
                       {OrElse("fileLengthBytes", "0")},
                       {OrElse("lastWriteTimeUtcTicks", "0")},
                       {OrElse("ocrLanguageTag", "''")},
                       {OrElse("ocrEngineId", "''")},
                       {OrElse("ocrCompleted", $"ocrState = {(int)ImageSearchOcrState.Indexed}")},
                       {OrElse("lastError", "''")}
                FROM image_search_records_old;
            DROP TABLE image_search_records_old;
            {RebuildFtsSql}
            INSERT INTO image_search_meta(key, value)
                VALUES('schemaVersion', '{SearchDatabaseSchemaVersion}')
                ON CONFLICT(key) DO UPDATE SET value = excluded.value;
            """;
        command.ExecuteNonQuery();
        transaction.Commit();
    }

    internal void UpsertDatabaseRecord_NoLock(ImageSearchIndexRecord record)
    {
        using var connection = OpenConnection();
        using var transaction = connection.BeginTransaction();
        UpsertDatabaseRecord_NoLock(connection, transaction, record);
        transaction.Commit();
    }

    private void UpsertDatabaseRecord_NoLock(SqliteConnection connection, SqliteTransaction transaction, ImageSearchIndexRecord record)
    {
        var fileName = Path.GetFileNameWithoutExtension(record.FilePath);

        // Finding a row in the text index by its path reads all of it, a tenth of a second with thousands of
        // pictures. A new picture has none, and the path is a key in the other table.
        using var knownCommand = connection.CreateCommand();
        knownCommand.Transaction = transaction;
        knownCommand.CommandText = "SELECT 1 FROM image_search_records WHERE filePath = $filePath;";
        knownCommand.Parameters.AddWithValue("$filePath", record.FilePath);
        bool isKnown = knownCommand.ExecuteScalar() is not null;

        using var recordCommand = connection.CreateCommand();
        recordCommand.Transaction = transaction;
        recordCommand.CommandText = """
            INSERT INTO image_search_records(
                filePath,
                fileName,
                ocrText,
                indexedAt,
                ocrState,
                ocrRetryCount,
                nextOcrRetryUtcTicks,
                fileLengthBytes,
                lastWriteTimeUtcTicks,
                ocrLanguageTag,
                ocrEngineId,
                ocrCompleted,
                lastError)
            VALUES(
                $filePath,
                $fileName,
                $ocrText,
                $indexedAt,
                $ocrState,
                $ocrRetryCount,
                $nextRetry,
                $fileLengthBytes,
                $lastWriteTimeUtcTicks,
                $ocrLanguageTag,
                $ocrEngineId,
                $ocrCompleted,
                $lastError)
            ON CONFLICT(filePath) DO UPDATE SET
                fileName = excluded.fileName,
                ocrText = excluded.ocrText,
                indexedAt = excluded.indexedAt,
                ocrState = excluded.ocrState,
                ocrRetryCount = excluded.ocrRetryCount,
                nextOcrRetryUtcTicks = excluded.nextOcrRetryUtcTicks,
                fileLengthBytes = excluded.fileLengthBytes,
                lastWriteTimeUtcTicks = excluded.lastWriteTimeUtcTicks,
                ocrLanguageTag = excluded.ocrLanguageTag,
                ocrEngineId = excluded.ocrEngineId,
                ocrCompleted = excluded.ocrCompleted,
                lastError = excluded.lastError;
            """;
        recordCommand.Parameters.AddWithValue("$filePath", record.FilePath);
        recordCommand.Parameters.AddWithValue("$fileName", fileName);
        recordCommand.Parameters.AddWithValue("$ocrText", record.OcrText ?? "");
        recordCommand.Parameters.AddWithValue("$indexedAt", record.IndexedAt.ToString("O"));
        recordCommand.Parameters.AddWithValue("$ocrState", (int)record.OcrState);
        recordCommand.Parameters.AddWithValue("$ocrRetryCount", record.OcrRetryCount);
        recordCommand.Parameters.AddWithValue("$nextRetry", record.NextOcrRetryUtcTicks);
        recordCommand.Parameters.AddWithValue("$fileLengthBytes", record.FileLengthBytes);
        recordCommand.Parameters.AddWithValue("$lastWriteTimeUtcTicks", record.LastWriteTimeUtcTicks);
        recordCommand.Parameters.AddWithValue("$ocrLanguageTag", record.OcrLanguageTag ?? "");
        recordCommand.Parameters.AddWithValue("$ocrEngineId", record.OcrEngineId ?? "");
        recordCommand.Parameters.AddWithValue("$ocrCompleted", record.OcrCompleted ? 1 : 0);
        recordCommand.Parameters.AddWithValue("$lastError", record.LastError ?? "");
        recordCommand.ExecuteNonQuery();

        if (isKnown)
        {
            using var deleteFts = connection.CreateCommand();
            deleteFts.Transaction = transaction;
            deleteFts.CommandText = "DELETE FROM image_search_fts WHERE filePath = $filePath;";
            deleteFts.Parameters.AddWithValue("$filePath", record.FilePath);
            deleteFts.ExecuteNonQuery();
        }

        using var insertFts = connection.CreateCommand();
        insertFts.Transaction = transaction;
        insertFts.CommandText = """
            INSERT INTO image_search_fts(filePath, fileName, ocrText)
            VALUES($filePath, $fileName, $ocrText);
            """;
        insertFts.Parameters.AddWithValue("$filePath", record.FilePath);
        insertFts.Parameters.AddWithValue("$fileName", fileName);
        insertFts.Parameters.AddWithValue("$ocrText", record.OcrText ?? "");
        insertFts.ExecuteNonQuery();
    }

    private void DeleteFromDatabase_NoLock(string filePath)
    {
        using var connection = OpenConnection();
        using var command = connection.CreateCommand();
        command.CommandText = """
            DELETE FROM image_search_records WHERE filePath = $filePath;
            DELETE FROM image_search_fts WHERE filePath = $filePath;
            """;
        command.Parameters.AddWithValue("$filePath", filePath);
        command.ExecuteNonQuery();
    }

    /// <summary>All in one go. Making the text index again from what is left is faster than taking rows out of it.</summary>
    private void DeleteAllFromDatabase_NoLock(IEnumerable<string> filePaths)
    {
        using var connection = OpenConnection();
        using var transaction = connection.BeginTransaction();
        using (var delete = connection.CreateCommand())
        {
            delete.Transaction = transaction;
            delete.CommandText = "DELETE FROM image_search_records WHERE filePath = $filePath;";
            var filePath = delete.Parameters.Add("$filePath", SqliteType.Text);
            foreach (var path in filePaths)
            {
                filePath.Value = path;
                delete.ExecuteNonQuery();
            }
        }

        using (var rebuild = connection.CreateCommand())
        {
            rebuild.Transaction = transaction;
            rebuild.CommandText = RebuildFtsSql;
            rebuild.ExecuteNonQuery();
        }

        transaction.Commit();
    }

    private string ReadOcrText(string filePath)
    {
        using var connection = OpenConnection();
        using var command = connection.CreateCommand();
        command.CommandText = "SELECT ocrText FROM image_search_records WHERE filePath = $filePath;";
        command.Parameters.AddWithValue("$filePath", filePath);
        return command.ExecuteScalar() as string ?? "";
    }

    private SqliteConnection OpenConnection()
    {
        Directory.CreateDirectory(Path.GetDirectoryName(_databasePath)!);
        var connection = new SqliteConnection($"Data Source={_databasePath};Pooling=True;Cache=Shared");
        connection.Open();
        using var pragma = connection.CreateCommand();
        pragma.CommandText = """
            PRAGMA journal_mode=WAL;
            PRAGMA synchronous=NORMAL;
            PRAGMA secure_delete=ON;
            """;
        pragma.ExecuteNonQuery();
        return connection;
    }

    private void LoadRecordsFromDatabase_NoLock()
    {
        using var connection = OpenConnection();
        using var command = connection.CreateCommand();
        command.CommandText = """
            SELECT filePath, trim(ocrText) <> '', indexedAt, ocrState, ocrRetryCount, nextOcrRetryUtcTicks,
                   fileLengthBytes, lastWriteTimeUtcTicks, ocrLanguageTag, ocrEngineId,
                   ocrCompleted, lastError
            FROM image_search_records;
            """;
        using var reader = command.ExecuteReader();
        while (reader.Read())
        {
            var record = new ImageSearchIndexRecord
            {
                FilePath = reader.GetString(0),
                HasText = reader.GetInt64(1) != 0,
                IndexedAt = DateTime.TryParse(reader.GetString(2), out var indexedAt) ? indexedAt : DateTime.UtcNow,
                OcrState = (ImageSearchOcrState)reader.GetInt32(3),
                OcrRetryCount = reader.GetInt32(4),
                NextOcrRetryUtcTicks = reader.GetInt64(5),
                FileLengthBytes = reader.GetInt64(6),
                LastWriteTimeUtcTicks = reader.GetInt64(7),
                OcrLanguageTag = string.Intern(reader.GetString(8)),
                OcrEngineId = string.Intern(reader.GetString(9)),
                OcrCompleted = reader.GetInt64(10) != 0,
                LastError = reader.GetString(11)
            };
            _records[record.FilePath] = record;
        }
    }

    private static HashSet<string> GetAvailableColumns_NoLock(SqliteConnection connection, string tableName)
    {
        using var pragma = connection.CreateCommand();
        pragma.CommandText = $"PRAGMA table_info({tableName});";
        using var reader = pragma.ExecuteReader();
        var columns = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        while (reader.Read())
        {
            if (!reader.IsDBNull(1))
                columns.Add(reader.GetString(1));
        }

        return columns;
    }

    /// <summary>Without the text, which is tens of megabytes with thousands of pictures.</summary>
    private static ImageSearchIndexRecord CreateResidentRecord(ImageSearchIndexRecord source)
    {
        source.HasText = !string.IsNullOrWhiteSpace(source.OcrText);
        source.OcrText = "";
        return source;
    }

    private static void CleanupLegacySearchArtifacts_NoLock()
    {
        // The AppData files belong to an installed copy; a portable copy leaves them alone.
        string[] paths = AppStoragePaths.IsPortable
            ? [LegacyHistoryIndexPath]
            : [LegacyDbPath, $"{LegacyDbPath}-shm", $"{LegacyDbPath}-wal", LegacyAppDataIndexPath, LegacyHistoryIndexPath];

        foreach (var path in paths)
        {
            try
            {
                if (File.Exists(path))
                    File.Delete(path);
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogWarning("image-search.legacy-cleanup", $"Failed to delete legacy search artifact {path}.", ex);
            }
        }
    }
}
