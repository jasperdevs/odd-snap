using Microsoft.Data.Sqlite;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

/// <summary>Things that must never cost people their settings, history or files.</summary>
public sealed class DataSafetyTests : IDisposable
{
    private readonly string _directory = Path.Combine(Path.GetTempPath(), "OddSnapDataSafetyTests_" + Guid.NewGuid().ToString("N"));

    private string SettingsPath => Path.Combine(_directory, "settings.json");
    private string DatabasePath => Path.Combine(_directory, "history.db");

    public DataSafetyTests() => Directory.CreateDirectory(_directory);

    [Fact]
    public void Settings_DamagedFile_UsesTheLastGoodCopyAndKeepsTheDamagedOne()
    {
        File.WriteAllText(SettingsPath, "{\"HasCompletedSetup\": true, \"JpegQuality\": 42}");
        LoadChangeAndSave(_ => { });

        const string damaged = "{\"HasCompletedSetup\": true, \"JpegQua";
        File.WriteAllText(SettingsPath, damaged);
        LoadChangeAndSave(service =>
        {
            Assert.True(service.Settings.HasCompletedSetup);
            Assert.Equal(42, service.Settings.JpegQuality);
        });

        Assert.Equal(damaged, File.ReadAllText(Assert.Single(SetAside())));
        LoadChangeAndSave(service => Assert.Equal(42, service.Settings.JpegQuality));
        Assert.Single(SetAside());
    }

    [Fact]
    public void Settings_DamagedFileWithoutBackup_IsKeptWhenDefaultsAreSaved()
    {
        File.WriteAllText(SettingsPath, "PRECIOUS");
        LoadChangeAndSave(service => Assert.False(service.Settings.HasCompletedSetup));
        Assert.Equal("PRECIOUS", File.ReadAllText(Assert.Single(SetAside())));
    }

    [Fact]
    public void Settings_FileHeldForAMoment_IsReadOnceItIsFree()
    {
        File.WriteAllText(SettingsPath, "{\"JpegQuality\": 42}");
        var held = new FileStream(SettingsPath, FileMode.Open, FileAccess.Read, FileShare.None);
        // A thread of its own: on a busy build machine, a pool task can start after the app has stopped waiting.
        var release = new Thread(() => { Thread.Sleep(250); held.Dispose(); });
        release.Start();

        LoadChangeAndSave(service => Assert.Equal(42, service.Settings.JpegQuality));

        release.Join();
        Assert.Empty(SetAside());
    }

    [Fact]
    public void Settings_FileThatStaysLocked_IsNeverWrittenOver()
    {
        const string healthy = "{\"JpegQuality\": 42}";
        File.WriteAllText(SettingsPath, healthy);
        string? failure = null;
        using (var service = new SettingsService(SettingsPath, Timeout.InfiniteTimeSpan))
        {
            service.SaveFailed += message => failure = message;
            using (new FileStream(SettingsPath, FileMode.Open, FileAccess.Read, FileShare.None))
            {
                service.Load();
                service.Save();
                service.FlushPendingWrites();
                Assert.NotNull(failure);
            }

            Assert.Equal(healthy, File.ReadAllText(SettingsPath));
        }

        Assert.Equal(healthy, File.ReadAllText(Assert.Single(SetAside())));
    }

    [Theory]
    [InlineData(@"C:\Pictures\OddSnap\2026-12\shot.png", false, ClearedFileAction.Keep)]
    [InlineData(@"C:\Pictures\OddSnap\2026-12\shot.png", true, ClearedFileAction.Recycle)]
    [InlineData(@"C:\Pictures\OddSnap History\2026-12\shot.png", false, ClearedFileAction.Delete)]
    [InlineData(@"C:\Pictures\OddSnap History\stickers\cat.png", true, ClearedFileAction.Delete)]
    public void ClearingByAge_NeverTouchesSavedFilesUnlessAsked(string path, bool recycle, object expected)
        => Assert.Equal((ClearedFileAction)expected, HistoryEntryUtilities.GetClearedFileAction(path, @"C:\Pictures\OddSnap History", recycle));

    [Fact]
    public void Recycling_LeavesNetworkFilesAlone()
        => Assert.False(RecordingDeletion.HasRecycleBin(@"\\server\share\shot.png"));

    [Theory]
    [InlineData(0, true)] // Windows reports success after a cancel, but the file is still there
    [InlineData(0x75, true)]
    [InlineData(0x4C7, true)]
    public void CancellingADelete_IsNotTakenForADeletedFile(int error, bool stillThere)
        => Assert.Throws<OperationCanceledException>(() => OddSnap.Native.RecycleBin.ThrowIfNotGone("recording.mp4", error, stillThere));

    [Fact]
    public void ADeletedFile_IsTheOnlySuccess()
    {
        OddSnap.Native.RecycleBin.ThrowIfNotGone("recording.mp4", 0, stillThere: false);
        Assert.Throws<IOException>(() => OddSnap.Native.RecycleBin.ThrowIfNotGone("recording.mp4", 0x20, stillThere: true));
    }

    [Fact]
    public void History_DriveThatIsNotConnected_KeepsItsCaptures()
    {
        var letter = Enumerable.Range('D', 'Z' - 'D' + 1).Select(c => (char)c).Last(c => !Directory.Exists($@"{c}:\"));
        var unplugged = $@"{letter}:\shots\a.png";
        var deleted = Path.Combine(_directory, "deleted.png");
        HistoryStore.EnsureDatabase(DatabasePath);
        Flush([Entry(unplugged), Entry(deleted)], []);

        var loaded = HistoryStore.Load(DatabasePath);

        Assert.Equal(unplugged, Assert.Single(loaded.Entries).FilePath);
        Assert.Equal(deleted, Assert.Single(loaded.PendingDeletes));
    }

    [Fact]
    public void History_DeletedCapture_TakesItsSearchTextAlong()
    {
        var (kept, deleted) = (Path.Combine(_directory, "kept.png"), Path.Combine(_directory, "deleted.png"));
        HistoryStore.EnsureDatabase(DatabasePath);
        Flush([Entry(kept), Entry(deleted)], []);
        AddSearchText(kept, deleted);

        Flush([], [deleted]);

        Assert.Equal([kept], SearchTextPaths("image_search_records"));
        Assert.Equal([kept], SearchTextPaths("image_search_fts"));
    }

    [Fact]
    public void History_SearchTextLeftByEarlierVersions_IsRemoved()
    {
        var kept = Path.Combine(_directory, "kept.png");
        HistoryStore.EnsureDatabase(DatabasePath);
        Assert.Equal(0, HistoryStore.RemoveSearchTextWithoutCapture(DatabasePath)); // image search was never used
        Flush([Entry(kept)], []);
        AddSearchText(kept, "old1.png", "old2.png");

        Assert.Equal(2, HistoryStore.RemoveSearchTextWithoutCapture(DatabasePath));
        Assert.Equal([kept], SearchTextPaths("image_search_fts"));
    }

    private void LoadChangeAndSave(Action<SettingsService> check)
    {
        using var service = new SettingsService(SettingsPath, Timeout.InfiniteTimeSpan);
        service.Load();
        check(service);
        service.Save();
        service.FlushPendingWritesOrThrow();
    }

    private string[] SetAside() => Directory.GetFiles(_directory, "settings.json.unused-*");

    private static HistoryEntry Entry(string path) => new() { FileName = Path.GetFileName(path), FilePath = path, CapturedAt = DateTime.Now };

    private void Flush(HistoryEntry[] added, string[] deleted) => HistoryStore.Flush(DatabasePath, new HistoryFlushRequest(
        [], [], [], [], EntriesRewritePending: false, added.ToDictionary(entry => entry.FilePath), deleted, false, false, false));

    private void AddSearchText(params string[] paths)
    {
        using var connection = new SqliteConnection($"Data Source={DatabasePath}");
        connection.Open();
        using var command = connection.CreateCommand();
        command.CommandText = """
            CREATE TABLE image_search_records (filePath TEXT PRIMARY KEY NOT NULL, ocrText TEXT NOT NULL);
            CREATE VIRTUAL TABLE image_search_fts USING fts5(filePath UNINDEXED, ocrText);
            """;
        command.ExecuteNonQuery();
        foreach (var path in paths)
        {
            command.CommandText = "INSERT INTO image_search_records VALUES($path, 'text'); INSERT INTO image_search_fts VALUES($path, 'text');";
            command.Parameters.Clear();
            command.Parameters.AddWithValue("$path", path);
            command.ExecuteNonQuery();
        }
    }

    private string[] SearchTextPaths(string table)
    {
        using var connection = new SqliteConnection($"Data Source={DatabasePath}");
        connection.Open();
        using var command = connection.CreateCommand();
        command.CommandText = $"SELECT filePath FROM {table} ORDER BY filePath;";
        using var reader = command.ExecuteReader();
        var paths = new List<string>();
        while (reader.Read())
            paths.Add(reader.GetString(0));
        return [.. paths];
    }

    public void Dispose()
    {
        SqliteConnection.ClearAllPools();
        try { Directory.Delete(_directory, recursive: true); } catch { }
    }
}
