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
    public void AnUploadThatEndsAfterItsCaptureWasDeleted_DoesNotBringItBack()
    {
        using var service = new HistoryService(Path.Combine(_directory, "history"));
        service.Load();
        using var bitmap = new System.Drawing.Bitmap(8, 8);
        var entry = service.SaveCapture(bitmap);
        service.DeleteEntry(entry);

        entry.UploadUrl = "https://example.com/a.png";
        service.UpdateEntry(entry);

        service.FlushPendingWrites();
        service.Load();
        Assert.Empty(service.Entries);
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

    [Theory]
    [InlineData("history_entries", true)] // the list itself
    [InlineData("image_search_records", false)] // only the text for the search
    [InlineData("image_search_fts_data", false)]
    [InlineData("sqlite_master", true)] // nothing can be read
    public async Task DamagedDatabase_IsRepaired_AndTheRestIsKept(string damagedTable, bool loses)
    {
        const int count = 600;
        var history = Path.Combine(_directory, "history");
        var database = Path.Combine(history, "history.db");
        using (var service = new HistoryService(history))
        {
            service.Load();
            for (int i = 0; i < count; i++)
                service.TrackExistingCapture(Picture($"picture number {i:0000} with a long name {new string('x', 60)}.png").FilePath, 1, 1);
            service.SaveColorEntry("112233");
            service.FlushPendingWrites();
            using var index = new ImageSearchIndexService(database);
            index.Load();
            foreach (var entry in service.Entries.Take(200))
                index.UpsertDatabaseRecord_NoLock(new ImageSearchIndexRecord { FilePath = entry.FilePath, OcrText = string.Join(' ', Enumerable.Range(0, 80).Select(i => $"word{entry.FilePath.GetHashCode()}{i}")) });
        }

        Damage(database, damagedTable);

        using var again = new HistoryService(history);
        again.Load();
        using var search = new ImageSearchIndexService(database);
        try
        {
            search.Load();
            await search.SearchAsync(again.Entries.ToList(), "word", Models.ImageSearchSourceOptions.All, cancellationToken: TestContext.Current.CancellationToken);
        }
        catch (SqliteException ex) when (HistoryRepair.IsDamage(ex))
        {
            again.RepairDatabase();
            search.Load();
        }

        if (damagedTable == "history_entries")
            Assert.InRange(again.Entries.Count, count / 2, count - 1);
        else
            Assert.Equal(loses ? 0 : count, again.Entries.Count);
        Assert.Equal(damagedTable == "sqlite_master" ? 0 : 1, again.ColorEntries.Count);
        Assert.Equal(count, Directory.GetFiles(_directory, "*.png").Length);
        Assert.Equal(loses, File.Exists(Path.Combine(history, "history.damaged.db")));

        // And it works as before.
        again.TrackExistingCapture(Picture("new.png").FilePath, 1, 1);
        again.FlushPendingWrites();
        using var connection = new SqliteConnection($"Data Source={database}");
        connection.Open();
        using var check = connection.CreateCommand();
        check.CommandText = "PRAGMA integrity_check;";
        Assert.Equal("ok", check.ExecuteScalar());
    }

    [Fact]
    public void DamageFoundWhileRunning_IsRepairedTheNextTime()
    {
        var history = Path.Combine(_directory, "history");
        var database = Path.Combine(history, "history.db");
        using (var service = new HistoryService(history))
        {
            service.Load();
            service.TrackExistingCapture(Picture("one.png").FilePath, 1, 1);
        }

        HistoryRepair.RepairNextTime(database, new IOException());
        Assert.False(HistoryRepair.IsNeeded(database));
        HistoryRepair.RepairNextTime(database, new SqliteException("malformed", 11));
        Assert.True(HistoryRepair.IsNeeded(database));

        using var again = new HistoryService(history);
        again.Load();
        Assert.False(HistoryRepair.IsNeeded(database));
        Assert.Single(again.Entries);
    }

    [Fact]
    public void RepairInterruptedAfterTheDamagedDatabaseWasMovedAway_IsFinished()
    {
        var history = Path.Combine(_directory, "history");
        var database = Path.Combine(history, "history.db");
        using (var service = new HistoryService(history))
        {
            service.Load();
            service.TrackExistingCapture(Picture("one.png").FilePath, 1, 1);
            service.SaveColorEntry("112233");
        }

        SqliteConnection.ClearAllPools();
        File.Copy(database, database + ".repaired");
        File.Move(database, Path.Combine(history, "history.damaged.db"));

        using var again = new HistoryService(history);
        again.Load();
        Assert.Single(again.Entries);
        Assert.Equal("112233", Assert.Single(again.ColorEntries).Hex);
        Assert.False(HistoryRepair.IsNeeded(database));
        Assert.False(File.Exists(database + ".repaired"));
        Assert.True(File.Exists(Path.Combine(history, "history.damaged.db")));
    }

    [Fact]
    public void RepairInterruptedBeforeTheDamagedDatabaseWasMovedAway_StartsAgainWithEverything()
    {
        var history = Path.Combine(_directory, "history");
        var database = Path.Combine(history, "history.db");
        var damaged = Path.Combine(history, "history.damaged.db");
        Directory.CreateDirectory(history);
        HistoryStore.EnsureDatabase(database);
        // What was written last is still in the file next to the database.
        using (var open = HistoryStore.OpenConnection(database))
        {
            using var command = open.CreateCommand();
            command.CommandText = "PRAGMA wal_checkpoint(TRUNCATE); PRAGMA wal_autocheckpoint=0; INSERT INTO color_entries(hex, captured_at_ticks) VALUES('112233', 1);";
            command.ExecuteNonQuery();
            foreach (var end in new[] { "", "-wal" })
                CopyOpen(database + end, database + end + ".kept");
        }

        SqliteConnection.ClearAllPools();
        File.Move(database + ".kept", database, overwrite: true);
        File.Move(database + "-wal.kept", damaged + "-wal");
        File.WriteAllText(database + ".damaged", "");
        File.WriteAllText(database + ".repaired", "half of it");

        Assert.True(HistoryRepair.Run(database));
        Assert.Equal("112233", Assert.Single(HistoryStore.Load(database).ColorEntries).Hex);
        Assert.False(HistoryRepair.IsNeeded(database));
        Assert.False(File.Exists(damaged + "-wal"));

        static void CopyOpen(string from, string to)
        {
            using var source = new FileStream(from, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete);
            using var target = File.Create(to);
            source.CopyTo(target);
        }
    }

    [Fact]
    public void RepairThatLeavesOutARow_KeepsTheDamagedDatabase_AndLaterRepairsToo()
    {
        var history = Path.Combine(_directory, "history");
        var database = Path.Combine(history, "history.db");
        var damaged = Path.Combine(history, "history.damaged.db");
        Directory.CreateDirectory(history);
        HistoryStore.EnsureDatabase(database);
        using (var open = HistoryStore.OpenConnection(database))
        {
            using var command = open.CreateCommand();
            command.CommandText = """
                DROP TABLE color_entries;
                CREATE TABLE color_entries(id INTEGER PRIMARY KEY AUTOINCREMENT, hex TEXT NULL, captured_at_ticks INTEGER NOT NULL);
                INSERT INTO color_entries(hex, captured_at_ticks) VALUES('112233', 1), (NULL, 2), ('445566', 3);
                """;
            command.ExecuteNonQuery();
        }

        Assert.False(HistoryRepair.Run(database));
        Assert.Equal(["445566", "112233"], HistoryStore.Load(database).ColorEntries.Select(entry => entry.Hex));
        var original = File.ReadAllBytes(damaged);

        // Nothing is lost this time, which says nothing about the first one.
        Assert.True(HistoryRepair.Run(database));
        Assert.Equal(original, File.ReadAllBytes(damaged));
        Assert.Equal([damaged], Directory.GetFiles(history, "history.damaged*"));
    }

    [Fact]
    public void TwoOpenCopies_KeepEachOthersTextsColorsAndCodes()
    {
        var history = Path.Combine(_directory, "history");
        using (var before = new HistoryService(history))
        {
            before.Load();
            before.SaveColorEntry("old");
            before.SaveColorEntry("deleted");
        }

        using (var one = new HistoryService(history))
        using (var two = new HistoryService(history))
        {
            one.Load();
            two.Load();
            foreach (var (service, name) in new[] { (one, "one"), (two, "two") })
            {
                service.SaveOcrEntry(name);
                service.SaveColorEntry(name);
                service.SaveCodeEntry(name, "QR");
                service.FlushPendingWrites();
            }

            one.DeleteColorEntries(one.ColorEntries.Where(entry => entry.Hex == "deleted"));
            two.SaveColorEntry("last");
            two.DeleteColorEntries(two.ColorEntries.Where(entry => entry.Hex == "last")); // before it was written
        }

        var saved = HistoryStore.Load(Path.Combine(history, "history.db"));
        Assert.Equal(["two", "one"], saved.OcrEntries.Select(entry => entry.Text));
        Assert.Equal(["two", "one", "old"], saved.ColorEntries.Select(entry => entry.Hex));
        Assert.Equal(["two", "one"], saved.CodeEntries.Select(entry => entry.Text));

        using (var clearing = new HistoryService(history))
        {
            clearing.Load();
            for (int i = 0; i < 205; i++)
                clearing.SaveOcrEntry($"{i}");
            clearing.ClearColors();
        }

        saved = HistoryStore.Load(Path.Combine(history, "history.db"));
        Assert.Equal(Enumerable.Range(5, 200).Reverse().Select(i => $"{i}"), saved.OcrEntries.Select(entry => entry.Text));
        Assert.Empty(saved.ColorEntries);
    }

    /// <summary>Overwrites one page of a table, or the start of the file.</summary>
    private static void Damage(string database, string table)
    {
        long page = 1, size;
        using (var connection = new SqliteConnection($"Data Source={database};Pooling=False"))
        {
            connection.Open();
            using var command = connection.CreateCommand();
            command.CommandText = "PRAGMA wal_checkpoint(TRUNCATE); PRAGMA page_size;";
            using (var reader = command.ExecuteReader())
            {
                reader.NextResult();
                reader.Read();
                size = reader.GetInt64(0);
            }

            if (table != "sqlite_master")
            {
                command.CommandText = $"SELECT rootpage FROM sqlite_master WHERE name = '{table}';";
                page = (long)command.ExecuteScalar()!;
            }
        }

        SqliteConnection.ClearAllPools();
        using var file = new FileStream(database, FileMode.Open, FileAccess.ReadWrite, FileShare.ReadWrite);
        if (table == "history_entries")
        {
            // A page in the middle of the list: the root of it names the others.
            var root = new byte[size];
            file.Position = (page - 1) * size;
            file.ReadExactly(root);
            Assert.Equal(5, root[0]); // it has pages below it
            int cell = (root[12 + 8] << 8) | root[12 + 9];
            page = ((long)root[cell] << 24) | ((long)root[cell + 1] << 16) | ((long)root[cell + 2] << 8) | root[cell + 3];
        }

        file.Position = (page - 1) * size;
        file.Write(Enumerable.Repeat((byte)0xAB, (int)size).ToArray());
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
