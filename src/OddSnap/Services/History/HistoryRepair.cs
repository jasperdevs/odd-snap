using System.IO;
using Microsoft.Data.Sqlite;

namespace OddSnap.Services;

/// <summary>
/// Makes a damaged history database again from everything in it that can still be read. The captures are files of their
/// own and are not touched. The text for the search is left out: it is read from the pictures again.
/// </summary>
internal static class HistoryRepair
{
    private const int Corrupt = 11, NotADatabase = 26;
    private const long MaxRowsToTryOneByOne = 100_000;

    private static readonly (string Table, string Columns)[] Tables =
    [
        ("history_entries", "file_path, file_name, captured_at_ticks, width, height, file_size_bytes, kind, upload_url, upload_provider, upload_error"),
        ("ocr_entries", "text, captured_at_ticks"),
        ("color_entries", "hex, captured_at_ticks"),
        ("code_entries", "text, format, captured_at_ticks")
    ];

    public static bool IsDamage(Exception exception) =>
        exception is SqliteException { SqliteErrorCode: Corrupt or NotADatabase };

    /// <summary>Damage found while OddSnap is running is repaired the next time history is loaded.</summary>
    public static void RepairNextTime(string databasePath, Exception exception)
    {
        if (!IsDamage(exception))
            return;

        try { File.WriteAllText(MarkerPath(databasePath), ""); }
        catch (Exception ex) { AppDiagnostics.LogWarning("history.repair-later", "Could not note that history needs a repair.", ex); }
    }

    public static bool IsNeeded(string databasePath) => File.Exists(MarkerPath(databasePath));

    /// <summary>The damaged database is only kept, as history.damaged.db, when not everything could be read.</summary>
    /// <returns>Whether all of it could be read.</returns>
    public static bool Run(string databasePath)
    {
        var repaired = databasePath + ".repaired";
        SqliteConnection.ClearAllPools(); // they keep the files open
        DeleteDatabase(repaired);

        bool complete = true;
        int kept = 0;
        HistoryStore.EnsureDatabase(repaired);
        using (var target = Open(repaired))
        {
            foreach (var (table, columns) in Tables)
            {
                using var transaction = target.BeginTransaction();
                complete &= CopyTable(databasePath, target, transaction, table, columns, out int rows);
                kept += rows;
                transaction.Commit();
            }

            using var checkpoint = target.CreateCommand();
            checkpoint.CommandText = "PRAGMA wal_checkpoint(TRUNCATE);";
            checkpoint.ExecuteNonQuery();
        }

        SqliteConnection.ClearAllPools();
        var damaged = Path.Combine(Path.GetDirectoryName(databasePath)!, "history.damaged.db");
        DeleteDatabase(damaged);
        foreach (var end in new[] { "-wal", "-shm", "" })
        {
            if (File.Exists(databasePath + end))
                File.Move(databasePath + end, damaged + end);
        }

        File.Move(repaired, databasePath);
        DeleteDatabase(repaired);
        if (complete)
            DeleteDatabase(damaged);
        File.Delete(MarkerPath(databasePath));
        AppDiagnostics.LogWarning("history.repair", $"The history database was damaged and has been made again. rows={kept} complete={complete}");
        return complete;
    }

    /// <summary>From the first row until the damage, from the last row back to it, and then what is left in between.</summary>
    private static bool CopyTable(string databasePath, SqliteConnection target, SqliteTransaction transaction, string table, string columns, out int kept)
    {
        int rows = 0;
        kept = 0;
        try
        {
            using var source = Open(databasePath);
            using var insert = target.CreateCommand();
            insert.Transaction = transaction;
            int count = columns.Split(',').Length;
            insert.CommandText = $"INSERT OR IGNORE INTO {table}(rowid, {columns}) VALUES($id{string.Concat(Enumerable.Range(0, count).Select(i => $", $v{i}"))});";
            insert.Parameters.Add(new SqliteParameter("$id", 0L));
            for (int i = 0; i < count; i++)
                insert.Parameters.Add(new SqliteParameter($"$v{i}", DBNull.Value));

            var (readAll, last) = Copy("ORDER BY rowid", null);
            kept = rows;
            if (readAll)
                return true;

            var (_, first) = Copy("ORDER BY rowid DESC", null);
            if (last is { } from && first is { } to && to - from <= MaxRowsToTryOneByOne)
            {
                for (long id = from + 1; id < to; id++)
                    Copy("AND rowid = $row", id);
            }

            kept = rows;
            return false;

            (bool ReadAll, long? Last) Copy(string which, long? row)
            {
                long? lastRow = null;
                try
                {
                    using var select = source.CreateCommand();
                    select.CommandText = $"SELECT rowid, {columns} FROM {table} NOT INDEXED WHERE 1 {which};";
                    if (row is { } id)
                        select.Parameters.AddWithValue("$row", id);
                    using var reader = select.ExecuteReader();
                    while (reader.Read())
                    {
                        for (int i = 0; i < insert.Parameters.Count; i++)
                            insert.Parameters[i].Value = reader.GetValue(i);
                        lastRow = reader.GetInt64(0);
                        // A damaged row can miss what every row has.
                        try { rows += insert.ExecuteNonQuery(); }
                        catch (SqliteException ex) when (!IsDamage(ex)) { }
                    }

                    return (true, lastRow);
                }
                catch (Exception ex) when (ex is SqliteException or InvalidCastException or FormatException)
                {
                    return (false, lastRow);
                }
            }
        }
        catch (SqliteException ex)
        {
            AppDiagnostics.LogWarning("history.repair-table", $"Nothing of {table} could be read.", ex);
            return false;
        }
    }

    private static SqliteConnection Open(string path)
    {
        SQLitePCL.Batteries_V2.Init();
        var connection = new SqliteConnection($"Data Source={path};Pooling=False");
        connection.Open();
        return connection;
    }

    private static void DeleteDatabase(string path)
    {
        foreach (var end in new[] { "", "-wal", "-shm" })
            File.Delete(path + end);
    }

    private static string MarkerPath(string databasePath) => databasePath + ".damaged";
}
