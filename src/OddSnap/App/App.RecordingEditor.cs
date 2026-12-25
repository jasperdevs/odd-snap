using System.Drawing;
using System.IO;
using OddSnap.Capture;
using OddSnap.Services;
using OddSnap.UI;

namespace OddSnap;

/// <summary>Editing recordings, by hand or automatically, and making files smaller.</summary>
public partial class App
{
    /// <summary>Shown before a new recording is copied, uploaded or added to History.</summary>
    /// <returns>The file to go on with, or none when it was deleted, and whether it was changed.</returns>
    private async Task<(string? Path, bool Changed)> EditNewRecordingAsync(string path)
    {
        if (await Task.Run(() => RecordingExporter.Read(path)) is not { } info)
            return (path, false); // without FFmpeg there is nothing to edit with

        // Not a dialog: everything else in OddSnap stays usable while it is open.
        var window = new RecordingEditorWindow(path, info, _settingsService!.Settings, isNew: true);
        var closed = new TaskCompletionSource();
        window.Closed += (_, _) => closed.SetResult();
        window.Show();
        window.Activate();
        await closed.Task;
        if (window.Deleted && await DeleteRecordingAsync(path))
            return (null, false);
        return (window.ResultPath, window.Saved);
    }

    /// <summary>Captions and the size limit from settings. The recording as it was made is better than none, so nothing here is fatal.</summary>
    private async Task FinishRecordingAsync(string path)
    {
        var settings = _settingsService!.Settings;
        long? limit = settings.MaxRecordingMegabytes > 0 ? settings.MaxRecordingMegabytes * 1_000_000L : null;
        bool caption = settings.CaptionRecordings && CaptionService.IsReady(settings.CaptionModel);
        if (!caption && !(new FileInfo(path).Length > limit))
            return;

        try
        {
            if (await Task.Run(() => RecordingExporter.Read(path)) is not { } info)
                return;

            if (!(caption && info.HasSound) && !(new FileInfo(path).Length > limit))
                return;

            ToastWindow.Show("Finishing your recording", caption && info.HasSound ? "Writing captions..." : "Making it smaller...");
            var captions = caption && info.HasSound ? await Task.Run(() => CaptionService.TranscribeAsync(path, settings.CaptionModel, null, CancellationToken.None)) : [];
            if (captions.Count > 0 || new FileInfo(path).Length > limit)
                await Task.Run(() => RecordingExporter.Export(path, path, new RecordingExporter.Plan(RecordingTimeline.Whole(info.Duration), captions, limit)));
        }
        catch (RecordingTooLongException ex)
        {
            ToastWindow.ShowError("The recording is larger than you wanted", ex.Message);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError("recording.finish", ex);
            ToastWindow.ShowError("The recording was saved without changes", ex.Message);
        }
    }

    /// <summary>Opens a saved recording in the editor.</summary>
    internal async void OpenRecordingEditor(string path)
    {
        if (ShowOpen() || !CheckFfmpeg())
            return;

        var read = await Task.Run(() => RecordingExporter.Read(path));
        // Meanwhile it may have been opened a second time, or OddSnap closed.
        if (_isLeaving || ShowOpen())
            return;
        if (read is not { } info)
        {
            ToastWindow.ShowError("Edit failed", "OddSnap could not open this recording.");
            return;
        }

        var window = new RecordingEditorWindow(path, info, _settingsService!.Settings);
        window.Closed += (_, _) =>
        {
            if (window.Saved)
                AddChangedRecording(window.ResultPath);
            else if (window.Deleted)
                _ = DeleteRecordingAsync(path);
        };
        window.Show();
        window.Activate();

        bool ShowOpen() => ShowOpenWindow<RecordingEditorWindow>(open => open.Path.Equals(path, StringComparison.OrdinalIgnoreCase));
    }

    private async Task<bool> DeleteRecordingAsync(string path)
    {
        try
        {
            await RecordingDeletion.DeleteAsync(path);
            var history = EnsureHistoryService();
            if (history.MediaEntries.FirstOrDefault(entry => string.Equals(entry.FilePath, path, StringComparison.OrdinalIgnoreCase)) is { } entry)
                history.DeleteEntry(entry);
            ToastWindow.Show("Deleted", Path.GetFileName(path));
            return true;
        }
        catch (OperationCanceledException)
        {
            return false; // the recording stays, in history too
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("recording-editor.delete", ex.Message, ex);
            ToastWindow.ShowError("Delete failed", ex.Message);
            return false;
        }
    }

    /// <summary>Asks how large a capture may be, and saves a smaller copy.</summary>
    internal void MakeSmaller(string path)
    {
        bool recording = CaptureOutputService.FormatOf(path) is null;
        if (recording && !CheckFfmpeg())
            return;

        var window = new ShrinkWindow(path, recording);
        window.Closed += (_, _) =>
        {
            if (window.ResultPath is not { } made)
                return;
            if (recording)
            {
                AddChangedRecording(made);
                return;
            }

            using var picture = Helpers.BitmapPerf.LoadDetached(made);
            if (_settingsService!.Settings.SaveHistory)
                EnsureHistoryService().TrackExistingCapture(made, picture.Width, picture.Height);
            ToastWindow.ShowImagePreview(new Bitmap(picture), made, false);
        };
        window.Show();
        window.Activate();
    }

    private static bool CheckFfmpeg()
    {
        if (VideoRecorder.FindFfmpeg() is not null)
            return true;
        ToastWindow.ShowActionable("Editing recordings needs FFmpeg", "It is free and only has to be installed once.", "Install FFmpeg", () => _ = FfmpegInstaller.InstallAsync(), warning: true);
        return false;
    }

    private void AddChangedRecording(string path)
    {
        SettingsMediaCache.ForgetThumb(path);
        if (_settingsService!.Settings.SaveHistory)
            EnsureHistoryService().SaveMediaEntry(path);
        ToastWindow.Show("Recording saved", $"{Path.GetFileName(path)} · {Helpers.FileSizes.Format(new FileInfo(path).Length)}", path);
    }
}
