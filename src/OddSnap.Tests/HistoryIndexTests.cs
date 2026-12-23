using System.Reflection;
using Microsoft.Data.Sqlite;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

public sealed class HistoryIndexTests : IDisposable
{
    private readonly string _directory = Directory.CreateTempSubdirectory("oddsnap-index-").FullName;

    private string DatabasePath => Path.Combine(_directory, "history.db");

    // What 0.10.22 and before wrote: the name and the text a second time, in searchText.
    [Fact]
    public async Task IndexOfTheLastVersion_KeepsItsTextWithoutReadingAnyPictureAgain()
    {
        var entry = Picture("invoice.png");
        var file = new FileInfo(entry.FilePath);
        Execute("""
            CREATE TABLE image_search_records (
                filePath TEXT PRIMARY KEY NOT NULL, fileName TEXT NOT NULL, ocrText TEXT NOT NULL, searchText TEXT NOT NULL,
                indexedAt TEXT NOT NULL, ocrState INTEGER NOT NULL, ocrRetryCount INTEGER NOT NULL, nextOcrRetryUtcTicks INTEGER NOT NULL,
                fileLengthBytes INTEGER NOT NULL DEFAULT 0, lastWriteTimeUtcTicks INTEGER NOT NULL DEFAULT 0,
                ocrLanguageTag TEXT NOT NULL DEFAULT '', ocrEngineId TEXT NOT NULL DEFAULT '',
                ocrCompleted INTEGER NOT NULL DEFAULT 0, lastError TEXT NOT NULL DEFAULT '');
            CREATE INDEX idx_image_search_records_state_retry ON image_search_records(ocrState, nextOcrRetryUtcTicks);
            CREATE VIRTUAL TABLE image_search_fts USING fts5(filePath UNINDEXED, fileName, ocrText, searchText, tokenize = 'unicode61');
            CREATE TABLE image_search_meta (key TEXT PRIMARY KEY NOT NULL, value TEXT NOT NULL);
            INSERT INTO image_search_meta VALUES('schemaVersion', '3');
            INSERT INTO image_search_records VALUES($path, 'invoice', 'total amount due', 'invoice total amount due',
                '2026-12-01T10:00:00.0000000Z', 1, 0, 0, $length, $written, 'en-US', $engine, 1, '');
            INSERT INTO image_search_fts VALUES($path, 'invoice', 'total amount due', 'invoice total amount due');
            """, ("$path", entry.FilePath), ("$length", file.Length), ("$written", file.LastWriteTimeUtc.Ticks), ("$engine", OcrService.EngineId));

        using var index = Load();

        Assert.Equal(0, index.CountPendingEntries([entry], "en-US"));
        Assert.Equal("OCR ready", index.GetStatusText(entry.FilePath));
        Assert.Contains("total amount due", index.GetDiagnostics(entry.FilePath, entry.FileName).DetailsText);
        Assert.Same(entry, Assert.Single(await index.SearchAsync([entry], "amount", Models.ImageSearchSourceOptions.All, cancellationToken: TestContext.Current.CancellationToken)));
        Assert.Equal("4", Scalar("SELECT value FROM image_search_meta WHERE key = 'schemaVersion'"));
        Assert.Equal("0", Scalar("SELECT count(*) FROM pragma_table_info('image_search_records') WHERE name = 'searchText'"));
    }

    [Fact]
    public async Task IndexOfTheFirstVersions_KeepsItsText()
    {
        var entry = Picture("ticket.png");
        Execute("""
            CREATE TABLE image_search_records (
                filePath TEXT PRIMARY KEY NOT NULL, fileName TEXT NOT NULL, ocrText TEXT NOT NULL, searchText TEXT NOT NULL,
                indexedAt TEXT NOT NULL, ocrState INTEGER NOT NULL, ocrRetryCount INTEGER NOT NULL, nextOcrRetryUtcTicks INTEGER NOT NULL);
            CREATE VIRTUAL TABLE image_search_fts USING fts5(filePath UNINDEXED, fileName, ocrText, searchText, tokenize = 'unicode61');
            INSERT INTO image_search_records VALUES($path, 'ticket', 'gate seven', 'ticket gate seven', '2025-01-01T10:00:00Z', 1, 0, 0);
            """, ("$path", entry.FilePath));

        using var index = Load();

        Assert.True(index.TryGetRecord(entry.FilePath, out var record));
        Assert.True(record.OcrCompleted);
        Assert.Single(await index.SearchAsync([entry], "seven", Models.ImageSearchSourceOptions.All, cancellationToken: TestContext.Current.CancellationToken));
    }

    [Fact]
    public void PictureThatIsReadAgain_IsInTheIndexOnce()
    {
        using var index = Load();
        foreach (var text in new[] { "secret number", "nothing left" })
            index.UpsertDatabaseRecord_NoLock(new ImageSearchIndexRecord { FilePath = @"C:\shots\one.png", OcrText = text });

        Assert.Equal("nothing left", Scalar("SELECT group_concat(ocrText) FROM image_search_fts"));
        Assert.Equal("nothing left", Scalar("SELECT group_concat(ocrText) FROM image_search_records"));
    }

    [Fact]
    public async Task MisreadPicturesAreFound_AfterTheOnesWithTheWordAsTyped()
    {
        var (misread, right, other) = (Picture("a.png"), Picture("b.png"), Picture("c.png"));
        // Newer pictures come first when nothing else decides.
        misread.CapturedAt = right.CapturedAt.AddDays(1);
        using var index = Load();
        foreach (var (entry, text) in new[] { (misread, "leam rnore"), (right, "learn more"), (other, "lemon mare") })
            index.UpsertDatabaseRecord_NoLock(new ImageSearchIndexRecord { FilePath = entry.FilePath, OcrText = text });

        var found = await index.SearchAsync([misread, right, other], "learn", Models.ImageSearchSourceOptions.All, cancellationToken: TestContext.Current.CancellationToken);

        Assert.Equal([right, misread], found);
    }

    [Fact]
    public void ReadingsOfAnEarlierVersion_AreNoticedWithoutLoadingTheIndex()
    {
        Assert.False(ImageSearchIndexService.HasOlderReadings(DatabasePath)); // no history yet

        using var index = Load();
        Assert.False(ImageSearchIndexService.HasOlderReadings(DatabasePath));
        index.UpsertDatabaseRecord_NoLock(new ImageSearchIndexRecord { FilePath = @"C:\shots\one.png", OcrEngineId = OcrService.EngineId });
        Assert.False(ImageSearchIndexService.HasOlderReadings(DatabasePath));
        index.UpsertDatabaseRecord_NoLock(new ImageSearchIndexRecord { FilePath = @"C:\shots\two.png", OcrEngineId = "winocr-v1" });
        Assert.True(ImageSearchIndexService.HasOlderReadings(DatabasePath));
    }

    [Fact]
    public void Reset_LeavesPicturesOnDrivesThatAreNotThere()
    {
        var here = Picture("here.png");
        using (var index = Load())
        {
            foreach (var path in new[] { here.FilePath, @"Q:\away.png" })
                index.UpsertDatabaseRecord_NoLock(new ImageSearchIndexRecord { FilePath = path, OcrText = "text" });
        }

        using var again = Load();
        // Without the reading that follows it, which is not what this is about.
        typeof(ImageSearchIndexService).GetField("_syncLoopRunning", BindingFlags.Instance | BindingFlags.NonPublic)!.SetValue(again, true);
        again.ReindexAll([here, new HistoryEntry { FilePath = @"Q:\away.png" }], "");

        Assert.Equal(@"Q:\away.png", Scalar("SELECT group_concat(filePath) FROM image_search_records"));
        Assert.Equal(@"Q:\away.png", Scalar("SELECT group_concat(filePath) FROM image_search_fts"));
        Assert.False(again.TryGetRecord(here.FilePath, out _));
    }

    [Fact]
    public void ClearingHistory_DeletesItsOwnFilesAndNoneOfTheUsers()
    {
        var history = Path.Combine(_directory, "history");
        var saved = Picture("saved.png");
        string kept, own, ownThumbnail, keptThumbnail, videoThumbnail;
        using (var service = new HistoryService(history))
        {
            service.Load();
            using var bitmap = new System.Drawing.Bitmap(8, 8);
            own = service.SaveCapture(bitmap).FilePath;
            kept = service.SaveStickerEntry(bitmap).FilePath;
            service.TrackExistingCapture(saved.FilePath, 8, 8);
            string Thumbnail(string capture, string folder, string end)
            {
                var path = Path.Combine(history, "cache", folder, HistoryEntryUtilities.GetStablePathKey(capture) + end);
                File.WriteAllText(path, "");
                return path;
            }
            ownThumbnail = Thumbnail(own, "thumbs", "-01-02.png");
            videoThumbnail = Thumbnail(own, "video-thumbs", ".jpg");
            keptThumbnail = Thumbnail(kept, "thumbs", "-01-02.png");

            service.ClearImages();
            Assert.Empty(service.ImageEntries);
        }

        Assert.False(File.Exists(own));
        Assert.False(File.Exists(ownThumbnail));
        Assert.False(File.Exists(videoThumbnail));
        Assert.True(File.Exists(saved.FilePath));
        Assert.True(File.Exists(kept));
        Assert.True(File.Exists(keptThumbnail));
        using var again = new HistoryService(history);
        again.Load();
        Assert.Equal(kept, Assert.Single(again.Entries).FilePath);
    }

    [Fact]
    public void ClearingRecordings_LeavesTheFilesOfTheUserToo()
    {
        var history = Path.Combine(_directory, "history");
        var (gif, video) = (Picture("saved.gif").FilePath, Picture("saved.mp4").FilePath);
        var recycled = new List<string>();
        var own = Path.Combine(history, "own.mp4");
        using (var service = new HistoryService(history) { RecycleFile = recycled.Add })
        {
            service.Load();
            File.WriteAllText(own, "video");
            foreach (var path in new[] { gif, video, own })
                service.SaveMediaEntry(path);
            Assert.True(service.HasFilesInOtherFolders(service.MediaEntries));

            service.ClearMedia();
            Assert.Empty(service.MediaEntries);
        }

        Assert.False(File.Exists(own));
        Assert.True(File.Exists(gif) && File.Exists(video));
        Assert.Empty(recycled);

        using (var service = new HistoryService(history) { RecycleFile = recycled.Add, RecycleClearedFiles = true })
        {
            service.Load();
            service.SaveMediaEntry(gif);
            service.SaveMediaEntry(video);
            service.ClearMedia();
        }

        Assert.Equal([gif, video], recycled.Order());
    }

    [Fact]
    public void ClearedFileThatIsInHistoryAgain_IsKept()
    {
        var (first, second) = (Picture("first.png").FilePath, Picture("second.png").FilePath);
        var recycled = new List<string>();
        HistoryService service = null!;
        using (service = new HistoryService(Path.Combine(_directory, "history"))
        {
            RecycleClearedFiles = true,
            // While Windows is busy with one, the other is saved again.
            RecycleFile = path =>
            {
                recycled.Add(path);
                service.TrackExistingCapture(path == first ? second : first, 1, 1);
            }
        })
        {
            service.Load();
            service.TrackExistingCapture(first, 1, 1);
            service.TrackExistingCapture(second, 1, 1);
            service.ClearImages();
        }

        Assert.Single(recycled);
    }

    // The one-time change of a large search index takes seconds, and a capture waited for it.
    [Fact]
    public async Task DatabaseThatIsInUse_HoldsUpNoCapture()
    {
        var token = TestContext.Current.CancellationToken;
        var history = Path.Combine(_directory, "history");
        var (first, second) = (Picture("first.png").FilePath, Picture("second.png").FilePath);
        using (var service = new HistoryService(history))
        {
            service.Load();
            Task flush;
            using (var other = new SqliteConnection($"Data Source={Path.Combine(history, "history.db")};Pooling=False"))
            {
                other.Open();
                using var busy = other.BeginTransaction();
                service.TrackExistingCapture(first, 1, 1);
                flush = Task.Run(service.FlushPendingWrites, token);
                await Task.Delay(500, token);
                Assert.False(flush.IsCompleted);

                await Task.Run(() =>
                {
                    service.TrackExistingCapture(second, 1, 1);
                    Assert.Equal(2, service.ImageEntries.Count);
                }, token).WaitAsync(TimeSpan.FromSeconds(5), token);
                Assert.False(flush.IsCompleted);
                busy.Rollback();
            }

            await flush;
        }

        Assert.Equal([first, second], HistoryStore.Load(Path.Combine(history, "history.db")).Entries.Select(entry => entry.FilePath).Order());
    }

    [Fact]
    public void WhatCouldNotBeWritten_IsWrittenTheNextTime()
    {
        var history = Path.Combine(_directory, "history");
        var database = Path.Combine(history, "history.db");
        var (kept, deleted, late) = (Picture("kept.png").FilePath, Picture("deleted.png").FilePath, Picture("late.png").FilePath);
        void Change(string sql)
        {
            using var connection = new SqliteConnection($"Data Source={database};Pooling=False");
            connection.Open();
            using var command = connection.CreateCommand();
            command.CommandText = sql;
            command.ExecuteNonQuery();
        }

        using (var service = new HistoryService(history))
        {
            service.Load();
            service.TrackExistingCapture(deleted, 1, 1);
            service.TrackExistingCapture(kept, 1, 1);
            service.SaveColorEntry("112233");
            Change("ALTER TABLE history_entries RENAME TO away;");
            Assert.Throws<SqliteException>(service.FlushPendingWrites);

            // Newer than what could not be written.
            File.Delete(deleted);
            service.PruneMissingFiles();
            service.TrackExistingCapture(kept, 7, 7);
            service.TrackExistingCapture(late, 1, 1);
            Change("ALTER TABLE away RENAME TO history_entries;");
        }

        var saved = HistoryStore.Load(database);
        Assert.Equal([kept, late], saved.Entries.Select(entry => entry.FilePath).Order());
        Assert.Equal(7, saved.Entries.Single(entry => entry.FilePath == kept).Width);
        Assert.Equal("112233", Assert.Single(saved.ColorEntries).Hex);
    }

    [Fact]
    public void PruningMissingFiles_OnlyForgetsThose()
    {
        var (gone, there) = (Picture("gone.png"), Picture("there.png"));
        var history = Path.Combine(_directory, "history");
        using (var service = new HistoryService(history))
        {
            service.Load();
            service.TrackExistingCapture(gone.FilePath, 1, 1);
            service.TrackExistingCapture(there.FilePath, 1, 1);
            service.FlushPendingWrites();
            File.Delete(gone.FilePath);

            service.PruneMissingFiles();

            Assert.Equal(there.FilePath, Assert.Single(service.Entries).FilePath);
        }

        Assert.Equal(there.FilePath, Assert.Single(HistoryStore.Load(Path.Combine(history, "history.db")).Entries).FilePath);
    }

    private ImageSearchIndexService Load()
    {
        var index = new ImageSearchIndexService(DatabasePath);
        index.Load();
        return index;
    }

    private HistoryEntry Picture(string name)
    {
        var path = Path.Combine(_directory, name);
        File.WriteAllText(path, "picture");
        return new HistoryEntry { FileName = name, FilePath = path, CapturedAt = DateTime.Now };
    }

    private void Execute(string sql, params (string Name, object Value)[] values)
    {
        using var connection = new SqliteConnection($"Data Source={DatabasePath}");
        connection.Open();
        using var command = connection.CreateCommand();
        command.CommandText = sql;
        foreach (var (name, value) in values)
            command.Parameters.AddWithValue(name, value);
        command.ExecuteNonQuery();
    }

    private string? Scalar(string sql)
    {
        using var connection = new SqliteConnection($"Data Source={DatabasePath}");
        connection.Open();
        using var command = connection.CreateCommand();
        command.CommandText = sql;
        return command.ExecuteScalar()?.ToString();
    }

    public void Dispose()
    {
        SqliteConnection.ClearAllPools();
        Directory.Delete(_directory, recursive: true);
    }
}
