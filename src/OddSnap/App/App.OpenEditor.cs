using System.Collections.Concurrent;
using System.Drawing;
using System.IO;
using OddSnap.Capture;
using OddSnap.Helpers;
using OddSnap.Services;
using OddSnap.UI;

namespace OddSnap;

/// <summary>Opens a capture in the editor for its kind: pictures, recordings or stickers.</summary>
public partial class App
{
    /// <summary>Picture editors by file, so opening the same one again goes to it. Null while one is being opened.</summary>
    /// <summary>Every open editor, also of pictures that are not a file yet.</summary>
    private readonly ConcurrentDictionary<RegionOverlayForm, bool> _editors = new();
    private readonly ConcurrentDictionary<string, RegionOverlayForm?> _openImageEditors = new(StringComparer.OrdinalIgnoreCase);

    /// <returns>False when there is no editor for it, for example without FFmpeg, or when the file is gone.</returns>
    internal bool TryOpenEditor(HistoryEntry entry)
    {
        if (!File.Exists(entry.FilePath))
            return false;

        switch (entry.Kind)
        {
            case HistoryKind.Sticker:
                OpenStickerEditor(entry.FilePath);
                return true;
            case HistoryKind.Video or HistoryKind.Gif:
                if (VideoRecorder.FindFfmpeg() is null)
                    return false;
                OpenRecordingEditor(entry.FilePath);
                return true;
            default:
                OpenImageEditor(entry.FilePath);
                return true;
        }
    }

    internal void OpenEditor(string path)
    {
        if (ToastWindow.IsRecordingFile(path))
            OpenRecordingEditor(path);
        else if (EnsureHistoryService().StickerEntries.Any(sticker => sticker.FilePath.Equals(path, StringComparison.OrdinalIgnoreCase)) || DrawingStore.HasSticker(path))
            OpenStickerEditor(path);
        else
            OpenImageEditor(path);
    }

    private void ShowOpenImageEditor(string path)
    {
        if (!_openImageEditors.TryGetValue(path, out var editor) || editor is null)
            return;

        try
        {
            editor.BeginInvoke(() =>
            {
                if (editor.WindowState == System.Windows.Forms.FormWindowState.Minimized)
                    editor.WindowState = System.Windows.Forms.FormWindowState.Normal;
                editor.Activate();
            });
        }
        catch (InvalidOperationException)
        {
            // It is just closing.
        }
    }

    private static bool ShowOpenWindow<T>(Func<T, bool> matches)
        where T : System.Windows.Window
    {
        if (Current.Windows.OfType<T>().FirstOrDefault(matches) is not { } window)
            return false;
        if (window.WindowState == System.Windows.WindowState.Minimized)
            window.WindowState = System.Windows.WindowState.Normal;
        window.Activate();
        return true;
    }

    internal void OpenStickerEditor(string path)
    {
        if (ShowOpenWindow<StickerEditorWindow>(open => open.Path.Equals(path, StringComparison.OrdinalIgnoreCase)))
            return;

        StickerDocument sticker;
        try
        {
            if (DrawingStore.LoadSticker(path) is { } known)
            {
                sticker = known;
            }
            else
            {
                using var picture = BitmapPerf.LoadDetached(path);
                sticker = StickerDocument.FromSticker(picture);
            }
        }
        catch (Exception ex)
        {
            ToastWindow.ShowError("Edit failed", $"OddSnap could not open this image.\n{ex.Message}");
            return;
        }

        var window = new StickerEditorWindow(sticker, path);
        window.Closed += (_, _) =>
        {
            if (window.Saved)
                SaveSticker(window);
        };
        window.Show();
        window.Activate();
    }

    private void SaveSticker(StickerEditorWindow window)
    {
        try
        {
            var result = window.Sticker.Render();
            string? provider = EnsureHistoryService().StickerEntries.FirstOrDefault(known => known.FilePath.Equals(window.Path, StringComparison.OrdinalIgnoreCase))?.UploadProvider;
            if (window.AsCopy || !Path.GetExtension(window.Path).Equals(".png", StringComparison.OrdinalIgnoreCase))
            {
                HandleStickerResult(result, provider ?? "", window.Sticker, fromEditor: true);
                return;
            }

            DrawingStore.Delete(window.Path);
            var png = CaptureOutputService.SavePng(result, window.Path);
            if (_settingsService!.Settings.KeepDrawingsChangeable)
                DrawingStore.SaveSticker(window.Path, window.Sticker);
            SettingsMediaCache.ForgetThumb(window.Path);
            if (_settingsService.Settings.SaveHistory)
                EnsureHistoryService().TrackExistingCapture(window.Path, result.Width, result.Height, HistoryKind.Sticker, provider);
            TryCopyCaptureOutputToClipboard(result, window.Path, ClipboardService.PrepareImageClipboardPayload(result, window.Path, png));
            ToastWindow.ShowImagePreview(result, window.Path, _settingsService.Settings.AutoPinPreviews);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError("sticker-editor.save", ex);
            ToastWindow.ShowError("Save failed", ex.Message);
        }
    }

    internal void UploadCapture(string path)
    {
        var entry = EnsureHistoryService().Entries.FirstOrDefault(known => known.FilePath.Equals(path, StringComparison.OrdinalIgnoreCase));
        _ = UploadFileAsync(path, "Screenshot", entry);
    }

    /// <summary>Takes ownership of <paramref name="picture"/>.</summary>
    internal void CopyTextOf(Bitmap picture) => HandleOcrResult(picture);
}
