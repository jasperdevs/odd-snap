using System.IO;
using System.Security.Cryptography;

namespace OddSnap.Services;

/// <summary>
/// Keeps the drawings of saved captures, so they can still be moved, recolored or removed the next time the capture is
/// edited. They are found by the content of the capture, so renaming or moving it does not matter.
/// </summary>
internal static class DrawingStore
{
    private const long MaxBytes = 1_000_000_000;
    private static readonly TimeSpan KeepWithoutCapture = TimeSpan.FromDays(30);
    private static readonly object Gate = new();

    /// <summary>Tests use their own folder.</summary>
    internal static string Folder { get; set; } = Path.Combine(AppStoragePaths.DataDirectory, "drawings");

    private const string DrawingExtension = ".drawing", StickerExtension = ".sticker";

    private static string PathFor(string capture, string extension = DrawingExtension)
    {
        using var file = File.OpenRead(capture);
        return PathFor(file, extension);
    }

    private static string PathFor(Stream capture, string extension) => Path.Combine(Folder, Convert.ToHexString(SHA256.HashData(capture)) + extension);

    /// <summary>
    /// By content, because a picture can be saved under any name, also one that ends in .gif or .mp4. What is not
    /// recognized counts as a picture.
    /// </summary>
    private static bool IsRecording(Stream file)
    {
        Span<byte> start = stackalloc byte[8];
        start = start[..file.ReadAtLeast(start, start.Length, throwOnEndOfStream: false)];
        file.Position = 0;
        return start.StartsWith("GIF8"u8) || start.EndsWith("ftyp"u8) || start.StartsWith((ReadOnlySpan<byte>)[0x1A, 0x45, 0xDF, 0xA3]); // GIF, MP4, WebM and MKV
    }

    public static void Save(string capture, DrawingDocument document) => Save(capture, DrawingExtension, file => document.Write(file, capture));

    public static void SaveSticker(string capture, StickerDocument sticker) => Save(capture, StickerExtension, file => sticker.Write(file, capture));

    private static void Save(string capture, string extension, Action<Stream> write)
    {
        lock (Gate)
        {
            Directory.CreateDirectory(Folder);
            string path = PathFor(capture, extension), temporary = path + ".tmp";
            using (var file = File.Create(temporary))
                write(file);
            File.Move(temporary, path, overwrite: true);
        }
    }

    /// <summary>Null when the capture has no drawings that can be changed.</summary>
    public static DrawingDocument? Load(string capture) => Load(capture, DrawingExtension, DrawingDocument.Read);

    /// <summary>Null when it is not known what a sticker was cut from.</summary>
    public static StickerDocument? LoadSticker(string capture) => Load(capture, StickerExtension, StickerDocument.Read);

    private static T? Load<T>(string capture, string extension, Func<Stream, T> read)
        where T : class
    {
        lock (Gate)
        {
            try
            {
                if (!Directory.Exists(Folder) || PathFor(capture, extension) is var path && !File.Exists(path))
                    return null;
                using var file = File.OpenRead(path);
                return read(file);
            }
            catch (Exception ex)
            {
                // The finished picture can still be edited.
                AppDiagnostics.LogWarning("drawings.load", ex.Message, ex);
                return null;
            }
        }
    }

    public static bool HasSticker(string capture)
    {
        lock (Gate)
        {
            try { return Directory.Exists(Folder) && File.Exists(capture) && File.Exists(PathFor(capture, StickerExtension)); }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException) { return false; }
        }
    }

    /// <summary>Call before deleting a capture: what was under its drawings goes with it.</summary>
    public static void Delete(string capture) => DeleteFiles(FilesFor(capture));

    /// <summary>
    /// What is kept for a capture as it is now. When it is replaced, get these before and delete them after: if
    /// writing the new one fails, nothing is lost.
    /// </summary>
    public static string[] FilesFor(string capture)
    {
        lock (Gate)
        {
            try
            {
                if (!Directory.Exists(Folder) || !File.Exists(capture))
                    return [];

                // Only pictures have drawings, and reading a long recording to look for them takes seconds.
                using var file = File.OpenRead(capture);
                if (IsRecording(file))
                    return [];
                string drawing = PathFor(file, DrawingExtension);
                return new[] { drawing, Path.ChangeExtension(drawing, StickerExtension) }.Where(File.Exists).ToArray();
            }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
            {
                AppDiagnostics.LogWarning("drawings.find", ex.Message, ex);
                return [];
            }
        }
    }

    public static void DeleteFiles(string[] files)
    {
        lock (Gate)
        {
            foreach (var file in files)
            {
                try
                {
                    File.Delete(file);
                }
                catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
                {
                    AppDiagnostics.LogWarning("drawings.delete", ex.Message, ex);
                }
            }
        }
    }

    public static void Clear()
    {
        lock (Gate)
        {
            try
            {
                if (Directory.Exists(Folder))
                    Directory.Delete(Folder, recursive: true);
            }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
            {
                AppDiagnostics.LogWarning("drawings.clear", ex.Message, ex);
            }
        }
    }

    /// <summary>Removes drawings whose capture has been gone for a while, and the oldest ones when they take a lot of space.</summary>
    public static void CleanUp(DateTime now)
    {
        lock (Gate)
        {
            if (!Directory.Exists(Folder))
                return;

            long total = 0;
            foreach (var file in new DirectoryInfo(Folder).GetFiles().OrderByDescending(file => file.LastWriteTimeUtc))
            {
                total += file.Length;
                try
                {
                    if (total > MaxBytes || now.ToUniversalTime() - file.LastWriteTimeUtc > KeepWithoutCapture && !HasCapture(file))
                        file.Delete();
                }
                catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
                {
                    AppDiagnostics.LogWarning("drawings.clean-up", ex.Message, ex);
                }
            }
        }
    }

    private static bool HasCapture(FileInfo drawing)
    {
        try
        {
            using var file = drawing.OpenRead();
            return DrawingDocument.ReadSavedAs(file) is { } capture && File.Exists(capture);
        }
        catch (Exception ex) when (ex is InvalidDataException or System.Text.Json.JsonException)
        {
            return false;
        }
    }
}
