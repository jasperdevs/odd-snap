using System.Drawing;
using System.IO;
using System.Text.Json;
using Microsoft.Data.Sqlite;
using OddSnap.Models;

namespace OddSnap.Services;

public enum HistoryKind
{
    Image,
    Gif,
    Sticker,
    Video
}

public sealed class HistoryEntry
{
    public string FileName { get; set; } = "";
    public string FilePath { get; set; } = "";
    public DateTime CapturedAt { get; set; }
    public int Width { get; set; }
    public int Height { get; set; }
    public long FileSizeBytes { get; set; }
    public HistoryKind Kind { get; set; } = HistoryKind.Image;
    public string? UploadUrl { get; set; }
    public string? UploadProvider { get; set; }
    public string? UploadError { get; set; }
}

public sealed class OcrHistoryEntry
{
    public string Text { get; set; } = "";
    public DateTime CapturedAt { get; set; }
}

public sealed class ColorHistoryEntry
{
    public string Hex { get; set; } = "";
    public DateTime CapturedAt { get; set; }
}

public sealed class CodeHistoryEntry
{
    public string Text { get; set; } = "";
    public string Format { get; set; } = "";
    public DateTime CapturedAt { get; set; }
}

public sealed partial class HistoryService : IDisposable
{
    public static readonly string HistoryDir = AppStoragePaths.HistoryDirectory;

    public static readonly string StickerDir = Path.Combine(HistoryDir, "stickers");
    public static readonly string ThumbnailDir = Path.Combine(HistoryDir, "cache", "video-thumbs");
    public static readonly string ImageThumbnailDir = Path.Combine(HistoryDir, "cache", "thumbs");
    public static readonly string DatabasePath = Path.Combine(HistoryDir, "history.db");

    private static readonly string LegacyOddSnapHistoryDir = Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "OddSnap", "history");

    private static readonly string LegacyYoinkAppDataHistoryDir = Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "Yoink", "history");

    private static readonly string LegacyYoinkPicturesHistoryDir = Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.MyPictures), "Yoink History");

    // A portable copy only reads its own folder; legacy folders belong to an installed copy.
    private LegacyHistorySource[] LegacyHistorySources() => AppStoragePaths.IsPortable || _directory != HistoryDir
        ? [new LegacyHistorySource(_directory, RelocateMedia: false, ReadDatabase: false)]
        : [
            new LegacyHistorySource(HistoryDir, RelocateMedia: false, ReadDatabase: false),
            new LegacyHistorySource(LegacyOddSnapHistoryDir, RelocateMedia: true),
            new LegacyHistorySource(LegacyYoinkAppDataHistoryDir, RelocateMedia: true),
            new LegacyHistorySource(LegacyYoinkPicturesHistoryDir, RelocateMedia: true)
        ];

    private readonly string _directory;
    private List<HistoryEntry> _entries = new();
    private Dictionary<string, HistoryEntry> _entriesByPath = new(StringComparer.OrdinalIgnoreCase);
    private List<OcrHistoryEntry> _ocrEntries = new();
    private List<ColorHistoryEntry> _colorEntries = new();
    private List<CodeHistoryEntry> _codeEntries = new();
    private IReadOnlyList<HistoryEntry>? _imageEntries;
    private IReadOnlyList<HistoryEntry>? _gifEntries;
    private IReadOnlyList<HistoryEntry>? _stickerEntries;
    private IReadOnlyList<HistoryEntry>? _videoEntries;
    private IReadOnlyList<HistoryEntry>? _mediaEntries;
    private readonly object _gate = new();
    /// <summary>Held while something is written, before <see cref="_gate"/> when both are needed.</summary>
    private readonly object _writeGate = new();
    private readonly System.Threading.Timer _flushTimer;
    private bool _disposed;
    private bool _entriesRewritePending;
    private bool _ocrDirty;
    private bool _colorDirty;
    private bool _codeDirty;
    private Dictionary<string, HistoryEntry> _pendingEntryUpserts = new(StringComparer.OrdinalIgnoreCase);
    private HashSet<string> _pendingEntryDeletes = new(StringComparer.OrdinalIgnoreCase);

    public event Action? Changed;

    public HistoryService() : this(HistoryDir)
    {
    }

    internal HistoryService(string directory)
    {
        _directory = directory;
        _flushTimer = new System.Threading.Timer(_ =>
        {
            try { FlushPendingWrites(); } catch (Exception ex) { AppDiagnostics.LogError("history.flush-timer", ex); }
        }, null, Timeout.Infinite, Timeout.Infinite);
    }

    public IReadOnlyList<HistoryEntry> Entries { get { lock (_gate) return _entries.ToList(); } }
    public IReadOnlyList<HistoryEntry> ImageEntries { get { lock (_gate) return _imageEntries ??= _entries.Where(e => e.Kind == HistoryKind.Image).ToList(); } }
    public IReadOnlyList<HistoryEntry> GifEntries { get { lock (_gate) return _gifEntries ??= _entries.Where(e => e.Kind == HistoryKind.Gif).ToList(); } }
    public IReadOnlyList<HistoryEntry> StickerEntries { get { lock (_gate) return _stickerEntries ??= _entries.Where(e => e.Kind == HistoryKind.Sticker).ToList(); } }
    public IReadOnlyList<HistoryEntry> VideoEntries { get { lock (_gate) return _videoEntries ??= _entries.Where(e => e.Kind == HistoryKind.Video).ToList(); } }
    public IReadOnlyList<HistoryEntry> MediaEntries { get { lock (_gate) return _mediaEntries ??= _entries.Where(e => e.Kind is HistoryKind.Gif or HistoryKind.Video).ToList(); } }
    public IReadOnlyList<OcrHistoryEntry> OcrEntries { get { lock (_gate) return _ocrEntries.ToList(); } }
    public IReadOnlyList<ColorHistoryEntry> ColorEntries { get { lock (_gate) return _colorEntries.ToList(); } }
    public IReadOnlyList<CodeHistoryEntry> CodeEntries { get { lock (_gate) return _codeEntries.ToList(); } }

    private void InvalidateFilteredCache()
    {
        _imageEntries = null;
        _gifEntries = null;
        _stickerEntries = null;
        _videoEntries = null;
        _mediaEntries = null;
    }

    private void RebuildEntryLookup_NoLock()
    {
        _entriesByPath = new Dictionary<string, HistoryEntry>(StringComparer.OrdinalIgnoreCase);
        foreach (var entry in _entries)
        {
            if (!string.IsNullOrWhiteSpace(entry.FilePath))
                _entriesByPath[entry.FilePath] = entry;
        }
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
                AppDiagnostics.LogError("history.changed", ex);
            }
        }
    }

    public string GetDiskFingerprint()
    {
        var hash = new HashCode();

        int entryCount;
        int ocrCount;
        int colorCount;
        int codeCount;
        string[] trackedPaths;
        lock (_gate)
        {
            entryCount = _entries.Count;
            ocrCount = _ocrEntries.Count;
            colorCount = _colorEntries.Count;
            codeCount = _codeEntries.Count;
            trackedPaths = _entries
                .Select(entry => entry.FilePath)
                .Where(path => !string.IsNullOrWhiteSpace(path))
                .OrderBy(path => path, StringComparer.OrdinalIgnoreCase)
                .ToArray();
        }

        hash.Add(entryCount);
        hash.Add(ocrCount);
        hash.Add(colorCount);
        hash.Add(codeCount);
        var files = new CaptureFiles();
        foreach (var path in trackedPaths)
        {
            // One look at the disk for each: this runs again and again while History is open.
            var file = files.IsConnected(path) ? new FileInfo(path) : null;
            bool exists = file?.Exists == true;
            hash.Add(exists);
            if (exists)
            {
                hash.Add(file!.Length);
                hash.Add(file.LastWriteTimeUtc.Ticks);
            }
        }

        return hash.ToHashCode().ToString("X8");
    }

    public void Load()
    {
        lock (_writeGate)
        {
            if (HistoryRepair.IsNeeded(Database))
                HistoryRepair.Run(Database);

            try
            {
                LoadAndMigrate();
            }
            catch (Exception ex) when (HistoryRepair.IsDamage(ex))
            {
                AppDiagnostics.LogError("history.load-damaged", ex);
                HistoryRepair.Run(Database);
                LoadAndMigrate();
            }
        }
    }

    /// <summary>For damage in the part that belongs to the search. Everything in history is written again from memory.</summary>
    public void RepairDatabase()
    {
        lock (_writeGate)
        {
            HistoryRepair.Run(Database);
            lock (_gate)
            {
                MarkEntriesRewrite_NoLock();
                _ocrDirty = _colorDirty = _codeDirty = true;
            }

            FlushPendingWrites();
        }
    }

    private void LoadAndMigrate()
    {
        lock (_gate)
        {
            CreateDirectories();
            EnsureDatabase_NoLock();
            LoadFromDatabase_NoLock();
            LegacyHistoryMigrationPlan migration;
            try
            {
                migration = LegacyHistoryMigrator.Prepare(
                    _entries,
                    _ocrEntries,
                    _colorEntries,
                    _codeEntries,
                    _directory,
                    Stickers,
                    LegacyHistorySources());
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogError(
                    "history.migrate.prepare",
                    ex,
                    "Legacy history migration was rolled back and will be retried on the next launch.");
                migration = new LegacyHistoryMigrationPlan(
                    _entries,
                    _ocrEntries,
                    _colorEntries,
                    _codeEntries,
                    [],
                    []);
            }

            try
            {
                if (migration.RequiresDestinationCommit)
                {
                    _entries = migration.Entries;
                    _ocrEntries = migration.OcrEntries;
                    _colorEntries = migration.ColorEntries;
                    _codeEntries = migration.CodeEntries;
                    RebuildEntryLookup_NoLock();
                    InvalidateFilteredCache();
                    MarkEntriesRewrite_NoLock();
                    _ocrDirty = true;
                    _colorDirty = true;
                    _codeDirty = true;
                }

                CleanupLegacyThumbnailDirectories_NoLock();
                PruneByRetention(HistoryRetentionPeriod.Never);
                FlushPendingWrites();
                RemoveLeftoverSearchText_NoLock();
                migration.Commit();
            }
            catch
            {
                migration.Rollback();
                throw;
            }
        }
    }

    private void RemoveLeftoverSearchText_NoLock()
    {
        try
        {
            HistoryStore.RemoveSearchTextWithoutCapture(Database);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("history.search-text-cleanup", "Failed to remove the text of deleted captures.", ex);
        }
    }

    private void CleanupLegacyThumbnailDirectories_NoLock()
    {
        var legacyThumbDirs = new[]
        {
            Path.Combine(_directory, ".thumbs"),
            Path.Combine(_directory, "Videos", ".thumbs")
        };

        foreach (var dir in legacyThumbDirs.Distinct(StringComparer.OrdinalIgnoreCase))
        {
            try
            {
                if (Directory.Exists(dir))
                    Directory.Delete(dir, recursive: true);
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogWarning("history.cleanup-legacy-thumbnails", $"Failed to remove legacy thumbnail directory {dir}.", ex);
            }
        }
    }

    public bool CompressHistory { get; set; }
    public int JpegQuality { get; set; } = 85;
    public CaptureImageFormat CaptureImageFormat { get; set; } = CaptureImageFormat.Png;
    /// <summary>Clearing also moves files saved outside of history to the Recycle Bin.</summary>
    public bool RecycleClearedFiles { get; set; }
    /// <summary>Tests must not fill the user's Recycle Bin.</summary>
    internal Action<string> RecycleFile { get; init; } = RecordingDeletion.Recycle;
    public HistoryRetentionPeriod RetentionPeriod { get; set; } = HistoryRetentionPeriod.Never;

    public HistoryEntry SaveGifEntry(string gifPath)
        => SaveMediaEntry(gifPath);

    public HistoryEntry SaveVideoEntry(string videoPath)
        => SaveMediaEntry(videoPath);

    public HistoryEntry SaveMediaEntry(string mediaPath)
    {
        var fi = new FileInfo(mediaPath);
        if (!fi.Exists)
            throw new FileNotFoundException("Media file was not found.", mediaPath);

        var kind = HistoryEntryUtilities.GetKindForPath(mediaPath);
        if (kind is not (HistoryKind.Gif or HistoryKind.Video))
            kind = HistoryKind.Video;

        HistoryEntry entry;
        lock (_gate)
        {
            if (!_entriesByPath.TryGetValue(mediaPath, out entry!))
                entry = new HistoryEntry();
            else
                _entries.Remove(entry);

            entry.FileName = fi.Name;
            entry.FilePath = mediaPath;
            entry.CapturedAt = fi.CreationTime;
            entry.Width = 0;
            entry.Height = 0;
            entry.FileSizeBytes = fi.Length;
            entry.Kind = kind;

            _entries.Insert(0, entry);
            _entriesByPath[entry.FilePath] = entry;
            InvalidateFilteredCache();
            QueueEntryUpsert_NoLock(entry);
            ScheduleFlush_NoLock();
        }
        NotifyChanged();
        return entry;
    }

    public HistoryEntry SaveStickerEntry(Bitmap sticker, string? providerName = null)
    {
        var now = DateTime.Now;
        var fileName = $"oddsnap_sticker_{now:yyyyMMdd_HHmmss_fff}.png";
        var stickerDir = Helpers.CaptureSavePath.GetMonthDirectory(Stickers, now);
        var filePath = Path.Combine(stickerDir, fileName);

        Directory.CreateDirectory(stickerDir);
        CaptureOutputService.SavePng(sticker, filePath);
        var fileSizeBytes = new FileInfo(filePath).Length;

        HistoryEntry entry;
        lock (_gate)
        {
            entry = new HistoryEntry
            {
                FileName = fileName,
                FilePath = filePath,
                CapturedAt = now,
                Width = sticker.Width,
                Height = sticker.Height,
                FileSizeBytes = fileSizeBytes,
                Kind = HistoryKind.Sticker,
                UploadProvider = providerName
            };
            _entries.Insert(0, entry);
            _entriesByPath[entry.FilePath] = entry;
            InvalidateFilteredCache();
            QueueEntryUpsert_NoLock(entry);
            ScheduleFlush_NoLock();
        }
        NotifyChanged();
        return entry;
    }

    public HistoryEntry TrackExistingCapture(string filePath, int width, int height, HistoryKind kind = HistoryKind.Image, string? providerName = null)
    {
        var info = new FileInfo(filePath);
        if (!info.Exists)
            throw new FileNotFoundException("Capture file was not found.", filePath);

        HistoryEntry entry;
        lock (_gate)
        {
            if (!_entriesByPath.TryGetValue(filePath, out entry!))
            {
                entry = new HistoryEntry();
            }
            else
            {
                // Changed by the editor, so what was uploaded is not this picture any more.
                _entries.Remove(entry);
                entry.UploadUrl = entry.UploadError = null;
            }

            entry.FileName = info.Name;
            entry.FilePath = filePath;
            entry.CapturedAt = info.CreationTime;
            entry.Width = width;
            entry.Height = height;
            entry.FileSizeBytes = info.Length;
            entry.Kind = kind;
            entry.UploadProvider = providerName;

            _entries.Insert(0, entry);
            _entriesByPath[entry.FilePath] = entry;
            InvalidateFilteredCache();
            QueueEntryUpsert_NoLock(entry);
            ScheduleFlush_NoLock();
        }

        NotifyChanged();
        return entry;
    }

    public HistoryEntry SaveCapture(Bitmap screenshot)
    {
        var now = DateTime.Now;
        var format = CaptureOutputService.ForNewCapture(CaptureImageFormat);
        string ext = CaptureOutputService.GetExtension(format);
        var fileName = $"oddsnap_{now:yyyyMMdd_HHmmss_fff}.{ext}";
        var captureDir = Helpers.CaptureSavePath.GetMonthDirectory(_directory, now);
        var filePath = Path.Combine(captureDir, fileName);

        Directory.CreateDirectory(captureDir);
        CaptureOutputService.SaveBitmap(screenshot, filePath, format, JpegQuality);
        var fileSizeBytes = new FileInfo(filePath).Length;

        HistoryEntry entry;
        lock (_gate)
        {
            entry = new HistoryEntry
            {
                FileName = fileName,
                FilePath = filePath,
                CapturedAt = now,
                Width = screenshot.Width,
                Height = screenshot.Height,
                FileSizeBytes = fileSizeBytes,
                Kind = HistoryKind.Image
            };
            _entries.Insert(0, entry);
            _entriesByPath[entry.FilePath] = entry;
            InvalidateFilteredCache();
            QueueEntryUpsert_NoLock(entry);
            ScheduleFlush_NoLock();
        }
        NotifyChanged();
        return entry;
    }

    public void SaveOcrEntry(string text)
    {
        lock (_gate)
        {
            _ocrEntries.Insert(0, new OcrHistoryEntry { Text = text, CapturedAt = DateTime.Now });
            if (_ocrEntries.Count > 200)
                _ocrEntries.RemoveRange(200, _ocrEntries.Count - 200);
            SaveOcrIndex();
        }
        NotifyChanged();
    }

    /// <summary>Deletes for good, for example what was blacked out in the capture made from it.</summary>
    public void DeleteEntry(HistoryEntry entry)
    {
        lock (_gate)
        {
            _entries.RemoveAll(existing => existing.FilePath.Equals(entry.FilePath, StringComparison.OrdinalIgnoreCase));
            _entriesByPath.Remove(entry.FilePath);
            InvalidateFilteredCache();
            TryDeleteHistoryFile(entry.FilePath, "delete entry");
            DeleteThumbnails([entry.FilePath]);
            QueueEntryDelete_NoLock(entry.FilePath);
            ScheduleFlush_NoLock();
        }
        NotifyChanged();
    }

    /// <summary>Deletes what the user picked. The files can still be taken out of the Recycle Bin.</summary>
    public void DeleteEntries(IEnumerable<HistoryEntry> entries)
    {
        var list = entries.Distinct().ToList();
        if (list.Count == 0)
            return;

        lock (_gate)
        {
            var paths = list.Select(entry => entry.FilePath).ToHashSet(StringComparer.OrdinalIgnoreCase);
            _entries.RemoveAll(entry => paths.Contains(entry.FilePath));
            foreach (var path in paths)
                _entriesByPath.Remove(path);
            InvalidateFilteredCache();
            QueueEntryDeletes_NoLock(paths);
            ScheduleFlush_NoLock();
        }

        // Windows takes a while for each, so nobody waits for it.
        CleanUpInBackground(() =>
        {
            foreach (var path in list.Select(entry => entry.FilePath).Where(path => File.Exists(path) && !IsInHistory(path)))
            {
                try
                {
                    RecordingDeletion.RecycleOrDelete(path);
                }
                catch (Exception ex)
                {
                    AppDiagnostics.LogWarning("history.file-delete", $"Failed to delete {Path.GetFileName(path)}: {ex.Message}", ex);
                }
            }

            DeleteThumbnails(list.ConvertAll(entry => entry.FilePath));
        });
        NotifyChanged();
    }

    public void DeleteOcrEntry(OcrHistoryEntry entry)
    {
        lock (_gate)
        {
            _ocrEntries.Remove(entry);
            SaveOcrIndex();
        }
        NotifyChanged();
    }

    public void DeleteOcrEntries(IEnumerable<OcrHistoryEntry> entries)
    {
        var set = entries as HashSet<OcrHistoryEntry> ?? new HashSet<OcrHistoryEntry>(entries);
        if (set.Count == 0)
            return;

        lock (_gate)
        {
            _ocrEntries.RemoveAll(set.Contains);
            SaveOcrIndex();
        }
        NotifyChanged();
    }

    public void SaveColorEntry(string hex)
    {
        lock (_gate)
        {
            _colorEntries.Insert(0, new ColorHistoryEntry { Hex = hex, CapturedAt = DateTime.Now });
            if (_colorEntries.Count > 200)
                _colorEntries.RemoveRange(200, _colorEntries.Count - 200);
            SaveColorIndex();
        }
        NotifyChanged();
    }

    public void DeleteColorEntry(ColorHistoryEntry entry)
    {
        lock (_gate)
        {
            _colorEntries.Remove(entry);
            SaveColorIndex();
        }
        NotifyChanged();
    }

    public void DeleteColorEntries(IEnumerable<ColorHistoryEntry> entries)
    {
        var set = entries as HashSet<ColorHistoryEntry> ?? new HashSet<ColorHistoryEntry>(entries);
        if (set.Count == 0)
            return;

        lock (_gate)
        {
            _colorEntries.RemoveAll(set.Contains);
            SaveColorIndex();
        }
        NotifyChanged();
    }

    public void SaveCodeEntry(string text, string format)
    {
        if (string.IsNullOrWhiteSpace(text))
            return;

        var normalizedFormat = format ?? "";
        lock (_gate)
        {
            _codeEntries.RemoveAll(e =>
                string.Equals(e.Text, text, StringComparison.Ordinal) &&
                string.Equals(e.Format, normalizedFormat, StringComparison.OrdinalIgnoreCase));

            _codeEntries.Insert(0, new CodeHistoryEntry { Text = text, Format = normalizedFormat, CapturedAt = DateTime.Now });
            if (_codeEntries.Count > 200)
                _codeEntries.RemoveRange(200, _codeEntries.Count - 200);
            SaveCodeIndex();
        }
        NotifyChanged();
    }

    public void DeleteCodeEntry(CodeHistoryEntry entry)
    {
        lock (_gate)
        {
            _codeEntries.Remove(entry);
            SaveCodeIndex();
        }
        NotifyChanged();
    }

    public void DeleteCodeEntries(IEnumerable<CodeHistoryEntry> entries)
    {
        var set = entries as HashSet<CodeHistoryEntry> ?? new HashSet<CodeHistoryEntry>(entries);
        if (set.Count == 0)
            return;

        lock (_gate)
        {
            _codeEntries.RemoveAll(set.Contains);
            SaveCodeIndex();
        }
        NotifyChanged();
    }

    public void ClearImages()
    {
        lock (_gate)
            ClearEntries_NoLock(entry => entry.Kind == HistoryKind.Image);
        NotifyChanged();
    }

    public void ClearMedia()
    {
        lock (_gate)
            ClearEntries_NoLock(entry => entry.Kind is HistoryKind.Gif or HistoryKind.Video);
        NotifyChanged();
    }

    /// <summary>Clearing leaves these where they are, or moves them to the Recycle Bin when that was asked for.</summary>
    public bool HasFilesInOtherFolders(IEnumerable<HistoryEntry> entries)
        => entries.Any(entry => HistoryEntryUtilities.GetClearedFileAction(entry.FilePath, _directory, false) == ClearedFileAction.Keep);

    public void ClearOcr()
    {
        lock (_gate)
        {
            _ocrEntries.Clear();
            SaveOcrIndex();
        }
        NotifyChanged();
    }

    public void ClearColors()
    {
        lock (_gate)
        {
            _colorEntries.Clear();
            SaveColorIndex();
        }
        NotifyChanged();
    }

    public void ClearCodes()
    {
        lock (_gate)
        {
            _codeEntries.Clear();
            SaveCodeIndex();
        }
        NotifyChanged();
    }

    public void ClearAll()
    {
        lock (_gate)
            ClearEntries_NoLock(_ => true);
        NotifyChanged();
    }

    public void ClearStickers()
    {
        lock (_gate)
            ClearEntries_NoLock(entry => entry.Kind == HistoryKind.Sticker);
        NotifyChanged();
    }

    private void ClearEntries_NoLock(Predicate<HistoryEntry> which)
    {
        var removed = _entries.FindAll(which).ConvertAll(entry => entry.FilePath);
        if (removed.Count == 0)
            return;

        _entries.RemoveAll(which);
        foreach (var path in removed)
            _entriesByPath.Remove(path);
        InvalidateFilteredCache();
        QueueEntryDeletes_NoLock(removed);
        ScheduleFlush_NoLock();
        ClearFilesInBackground_NoLock(removed);
    }

    private static void TryDeleteHistoryFile(string? filePath, string context)
    {
        if (string.IsNullOrWhiteSpace(filePath))
            return;

        try
        {
            if (File.Exists(filePath))
            {
                DrawingStore.Delete(filePath);
                File.Delete(filePath);
            }
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning(
                "history.file-delete",
                $"Failed to delete {context} file {Path.GetFileName(filePath)}: {ex.Message}",
                ex);
        }
    }

    public void SaveEntry(HistoryEntry entry)
    {
        lock (_gate)
        {
            QueueEntryUpsert_NoLock(entry);
            ScheduleFlush_NoLock();
        }
        NotifyChanged();
    }

    /// <summary>Disposes without saving anything, for one that could not be loaded.</summary>
    public void Abandon()
    {
        lock (_gate)
            _disposed = true;
        _flushTimer.Dispose();
        GC.SuppressFinalize(this);
    }

    public void Dispose()
    {
        lock (_gate)
        {
            if (_disposed)
                return;

            _disposed = true;
            try { _flushTimer.Change(Timeout.Infinite, Timeout.Infinite); } catch { }
        }

        try { FlushPendingWrites(); } catch (Exception ex) { AppDiagnostics.LogError("history.dispose", ex); }
        _flushTimer.Dispose();
        // What is not deleted now is not in history any more, so nothing would delete it later.
        try { _cleanUp.Wait(CleanUpPatience); } catch (Exception ex) { AppDiagnostics.LogError("history.dispose.clean-up", ex); }
        GC.SuppressFinalize(this);
    }

}
