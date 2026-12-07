using System.Windows;
using OddSnap.Capture;
using OddSnap.Services;
using OddSnap.UI;

namespace OddSnap;

/// <summary>Trimming recordings by hand.</summary>
public partial class App
{
    /// <summary>Shown before a new recording is copied, uploaded or added to History.</summary>
    private static void TrimNewRecording(ref string path)
    {
        if (RecordingTrimmer.GetDuration(path) is not { } duration)
            return; // without FFmpeg there is nothing to trim with

        var window = new TrimWindow(path, duration);
        window.ShowDialog();
        path = window.ResultPath;
    }

    /// <summary>Opens a saved recording in the trim window.</summary>
    internal void OpenTrimWindow(string path)
    {
        if (VideoRecorder.FindFfmpeg() is null)
        {
            ToastWindow.ShowActionable("Trimming needs FFmpeg", "It is free and only has to be installed once.", "Install FFmpeg", () => _ = FfmpegInstaller.InstallAsync(), warning: true);
            return;
        }

        if (RecordingTrimmer.GetDuration(path) is not { } duration)
        {
            ToastWindow.ShowError("Trim failed", "OddSnap could not open this recording.");
            return;
        }

        var window = new TrimWindow(path, duration);
        window.Closed += (_, _) =>
        {
            if (!window.Saved)
                return;

            SettingsMediaCache.ForgetThumb(window.ResultPath);
            if (_settingsService!.Settings.SaveHistory)
                EnsureHistoryService().SaveMediaEntry(window.ResultPath);
            ToastWindow.Show("Recording trimmed", System.IO.Path.GetFileName(window.ResultPath), window.ResultPath);
        };
        window.Show();
        window.Activate();
    }
}
