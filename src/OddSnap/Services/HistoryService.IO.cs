using System.IO;
using OddSnap.Models;

namespace OddSnap.Services;

public sealed partial class HistoryService
{
    public void PruneMissingFiles()
    {
        HistoryEntry[] entries;
        lock (_gate)
            entries = _entries.ToArray();

        // Looking at thousands of files takes a while, and saving a capture or showing history must not wait for it.
        var files = new CaptureFiles(entries.Select(entry => entry.FilePath));
        var missing = Array.FindAll(entries, entry => files.IsDeleted(entry.FilePath));
        if (missing.Length == 0)
            return;

        var removed = new List<string>();
        lock (_gate)
        {
            // It may have been saved again in the meantime.
            var gone = missing.Where(entry => files.IsDeleted(entry.FilePath)).ToHashSet();
            _entries.RemoveAll(entry =>
            {
                if (!gone.Contains(entry))
                    return false;

                _entriesByPath.Remove(entry.FilePath);
                removed.Add(entry.FilePath);
                return true;
            });
            if (removed.Count == 0)
                return;

            InvalidateFilteredCache();
            QueueEntryDeletes_NoLock(removed);
            ScheduleFlush_NoLock();
        }

        CleanUpInBackground(() => DeleteThumbnails(removed));
        NotifyChanged();
    }

    public void PruneByRetention(HistoryRetentionPeriod retention)
    {
        lock (_gate)
        {
            // Nothing is rewritten unless something expired: this runs after every capture.
            RetentionPeriod = retention;
            var cutoff = retention switch
            {
                HistoryRetentionPeriod.OneDay => DateTime.Now.AddDays(-1),
                HistoryRetentionPeriod.SevenDays => DateTime.Now.AddDays(-7),
                HistoryRetentionPeriod.ThirtyDays => DateTime.Now.AddDays(-30),
                HistoryRetentionPeriod.NinetyDays => DateTime.Now.AddDays(-90),
                _ => DateTime.MinValue
            };

            if (retention == HistoryRetentionPeriod.Never) return;

            var expired = new List<string>();
            bool pictures = PruneExpiredEntries(_entries, cutoff, e =>
            {
                _entriesByPath.Remove(e.FilePath);
                expired.Add(e.FilePath);
            }) > 0;
            bool texts = RemoveFromList(_ocrEntries, _ocrChanges, e => e.CapturedAt < cutoff);
            bool colors = RemoveFromList(_colorEntries, _colorChanges, e => e.CapturedAt < cutoff);
            bool codes = RemoveFromList(_codeEntries, _codeChanges, e => e.CapturedAt < cutoff);
            if (!pictures && !texts && !colors && !codes)
                return;

            if (pictures)
            {
                InvalidateFilteredCache();
                QueueEntryDeletes_NoLock(expired);
                ClearFilesInBackground_NoLock(expired);
            }

            ScheduleFlush_NoLock();
        }

        NotifyChanged();
    }

    internal static int PruneExpiredEntries(
        List<HistoryEntry> entries,
        DateTime cutoff,
        Action<HistoryEntry> onExpired)
    {
        ArgumentNullException.ThrowIfNull(entries);
        ArgumentNullException.ThrowIfNull(onExpired);

        var expired = entries
            .Where(entry => entry.CapturedAt < cutoff)
            .ToArray();
        foreach (var entry in expired)
            onExpired(entry);

        return entries.RemoveAll(entry => entry.CapturedAt < cutoff);
    }

    private static bool RemoveFromList<T>(List<T> entries, ListChanges<T> changes, Predicate<T> which) where T : class
    {
        var removed = entries.FindAll(which);
        entries.RemoveAll(which);
        removed.ForEach(changes.Remove);
        return removed.Count > 0;
    }

    /// <summary>Puts it first, and forgets the oldest when there are too many.</summary>
    private static void AddToList<T>(List<T> entries, ListChanges<T> changes, T entry) where T : class
    {
        entries.Insert(0, entry);
        changes.Add(entry);
        while (entries.Count > HistoryStore.MaxListEntries)
        {
            changes.Remove(entries[^1]);
            entries.RemoveAt(entries.Count - 1);
        }
    }

    /// <summary>
    /// Writes a copy of what is new. The database can be in use for seconds, and saving a capture or showing history
    /// must not wait for it.
    /// </summary>
    public void FlushPendingWrites()
    {
        // One after the other, or something older could be written over something newer.
        lock (_writeGate)
        {
            HistoryFlushRequest? request;
            lock (_gate)
                request = TakePendingWrites_NoLock();
            if (request is null)
                return;

            try
            {
                CreateDirectories();
                HistoryStore.Flush(Database, request);
            }
            catch (Exception ex)
            {
                HistoryRepair.RepairNextTime(Database, ex);
                lock (_gate)
                    ReturnPendingWrites_NoLock(request);
                throw;
            }
        }
    }

    private HistoryFlushRequest? TakePendingWrites_NoLock()
    {
        if (!_entriesRewritePending &&
            !_ocrDirty &&
            !_colorDirty &&
            !_codeDirty &&
            !_ocrChanges.Any &&
            !_colorChanges.Any &&
            !_codeChanges.Any &&
            _pendingEntryUpserts.Count == 0 &&
            _pendingEntryDeletes.Count == 0)
        {
            return null;
        }

        var request = new HistoryFlushRequest(
            _entriesRewritePending ? _entries.ConvertAll(HistoryEntryUtilities.CloneEntry) : [],
            _ocrDirty ? _ocrEntries.ToList() : [],
            _colorDirty ? _colorEntries.ToList() : [],
            _codeDirty ? _codeEntries.ToList() : [],
            _entriesRewritePending,
            _pendingEntryUpserts,
            _pendingEntryDeletes,
            _ocrDirty,
            _colorDirty,
            _codeDirty)
        {
            OcrChanges = _ocrChanges,
            ColorChanges = _colorChanges,
            CodeChanges = _codeChanges
        };
        (_ocrChanges, _colorChanges, _codeChanges) = (new(), new(), new());
        _pendingEntryUpserts = new(StringComparer.OrdinalIgnoreCase);
        _pendingEntryDeletes = new(StringComparer.OrdinalIgnoreCase);
        _entriesRewritePending = _ocrDirty = _colorDirty = _codeDirty = false;
        return request;
    }

    /// <summary>It could not be written, so it is still new. What changed in the meantime is newer.</summary>
    private void ReturnPendingWrites_NoLock(HistoryFlushRequest request)
    {
        _ocrDirty |= request.OcrDirty;
        _colorDirty |= request.ColorDirty;
        _codeDirty |= request.CodeDirty;
        _ocrChanges.Return(request.OcrChanges);
        _colorChanges.Return(request.ColorChanges);
        _codeChanges.Return(request.CodeChanges);
        if (request.EntriesRewritePending)
            MarkEntriesRewrite_NoLock();
        if (_entriesRewritePending)
            return;

        foreach (var path in request.PendingEntryDeletes)
        {
            if (!_pendingEntryUpserts.ContainsKey(path))
                _pendingEntryDeletes.Add(path);
        }
        foreach (var (path, entry) in request.PendingEntryUpserts)
        {
            if (!_pendingEntryDeletes.Contains(path))
                _pendingEntryUpserts.TryAdd(path, entry);
        }
    }

    private void ScheduleFlush_NoLock()
    {
        if (_disposed)
            return;

        _flushTimer.Change(250, Timeout.Infinite);
    }

    private void MarkEntriesRewrite_NoLock()
    {
        _entriesRewritePending = true;
        _pendingEntryUpserts.Clear();
        _pendingEntryDeletes.Clear();
    }

    private void QueueEntryUpsert_NoLock(HistoryEntry entry)
    {
        if (_entriesRewritePending)
            return;

        _pendingEntryDeletes.Remove(entry.FilePath);
        _pendingEntryUpserts[entry.FilePath] = HistoryEntryUtilities.CloneEntry(entry);
    }

    private void QueueEntryDeletes_NoLock(IEnumerable<string> filePaths)
    {
        foreach (var filePath in filePaths)
            QueueEntryDelete_NoLock(filePath);
    }

    private void QueueEntryDelete_NoLock(string filePath)
    {
        if (_entriesRewritePending)
            return;

        _pendingEntryUpserts.Remove(filePath);
        _pendingEntryDeletes.Add(filePath);
    }

    private static readonly TimeSpan CleanUpPatience = TimeSpan.FromSeconds(10);
    private readonly object _cleanUpGate = new();
    private Task _cleanUp = Task.CompletedTask;

    private string Database => Path.Combine(_directory, "history.db");
    private string Stickers => Path.Combine(_directory, "stickers");
    private string VideoThumbnails => Path.Combine(_directory, "cache", "video-thumbs");
    private string ImageThumbnails => Path.Combine(_directory, "cache", "thumbs");

    private void CreateDirectories()
    {
        Directory.CreateDirectory(_directory);
        Directory.CreateDirectory(Stickers);
        Directory.CreateDirectory(VideoThumbnails);
        Directory.CreateDirectory(ImageThumbnails);
    }

    /// <summary>One after the other, and waited for when OddSnap closes.</summary>
    private void CleanUpInBackground(Action cleanUp)
    {
        lock (_cleanUpGate)
        {
            _cleanUp = _cleanUp.ContinueWith(_ =>
            {
                try { cleanUp(); } catch (Exception ex) { AppDiagnostics.LogError("history.clean-up", ex); }
            }, TaskScheduler.Default);
        }
    }

    /// <summary>
    /// For what was cleared from history. Only its own files are deleted: those in other folders belong to the user,
    /// and go to the Recycle Bin when that was asked for.
    /// </summary>
    private void ClearFilesInBackground_NoLock(List<string> paths)
    {
        bool recycle = RecycleClearedFiles;
        CleanUpInBackground(() =>
        {
            var toRecycle = new List<string>();
            foreach (var path in paths)
            {
                if (IsInHistory(path))
                    continue;

                switch (HistoryEntryUtilities.GetClearedFileAction(path, _directory, recycle))
                {
                    case ClearedFileAction.Delete: TryDeleteHistoryFile(path, "cleared"); break;
                    case ClearedFileAction.Recycle: toRecycle.Add(path); break;
                }
            }

            DeleteThumbnails(paths);
            foreach (var path in toRecycle)
            {
                // Windows takes a while for each, so this is asked again.
                if (!IsInHistory(path))
                    RecycleFile(path);
            }
        });
    }

    /// <summary>Under the name of a deleted capture there can be a new one by now, which must not be deleted.</summary>
    private bool IsInHistory(string path)
    {
        lock (_gate)
            return _entriesByPath.ContainsKey(path);
    }

    /// <summary>Looks through the folder once for all of them, which with thousands takes seconds when done for each.</summary>
    private void DeleteThumbnails(IReadOnlyCollection<string> captures)
    {
        try
        {
            var keys = captures.Select(HistoryEntryUtilities.GetStablePathKey).ToHashSet(StringComparer.OrdinalIgnoreCase);
            foreach (var (folder, pattern) in new[] { (VideoThumbnails, "*.jpg"), (ImageThumbnails, "*.png") })
            {
                if (!Directory.Exists(folder))
                    continue;

                // The name starts with the key of the capture. Pictures have their size and date after it.
                foreach (var thumbnail in Directory.EnumerateFiles(folder, pattern).ToList())
                {
                    if (!keys.Contains(Path.GetFileNameWithoutExtension(thumbnail).Split('-')[0]))
                        continue;

                    try { File.Delete(thumbnail); }
                    catch (Exception ex) { AppDiagnostics.LogWarning("history.thumbnail-delete", $"Failed to delete the thumbnail {Path.GetFileName(thumbnail)}.", ex); }
                }
            }
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("history.thumbnail-delete", "Failed to delete thumbnails.", ex);
        }
    }

    private void EnsureDatabase_NoLock()
    {
        HistoryStore.EnsureDatabase(Database);
    }

    private void LoadFromDatabase_NoLock()
    {
        var loadResult = HistoryStore.Load(Database);
        _entries = loadResult.Entries;
        RebuildEntryLookup_NoLock();
        _ocrEntries = loadResult.OcrEntries;
        _colorEntries = loadResult.ColorEntries;
        _codeEntries = loadResult.CodeEntries;

        foreach (var filePath in loadResult.PendingDeletes)
            QueueEntryDelete_NoLock(filePath);

        foreach (var entry in loadResult.PendingUpserts)
            QueueEntryUpsert_NoLock(entry);

        InvalidateFilteredCache();
    }

}
