using System.Windows;
using OddSnap.Services;

namespace OddSnap;

public partial class App
{
    /// <summary>Set while a recording is finished before OddSnap closes.</summary>
    private volatile bool _isLeaving;

    private async Task QuitAsync()
    {
        // Asking a second time does not wait for the recording any longer.
        if (_isLeaving || await PrepareToLeaveAsync())
            Shutdown();
    }

    /// <summary>Asks about unsaved edits and saves a recording that is still going on.</summary>
    /// <returns>False when OddSnap should stay open.</returns>
    internal async Task<bool> PrepareToLeaveAsync()
    {
        if (_editors.Keys.Any(editor => editor.HasEditorChanges) &&
            !UI.ThemedConfirmDialog.Confirm(null, "Discard changes?", "Your changes to this image have not been saved.", "Discard", "Cancel"))
            return false;

        await FinishRecordingBeforeLeavingAsync();
        return true;
    }

    private async Task FinishRecordingBeforeLeavingAsync()
    {
        var finished = Capture.RecordingForm.Finished;
        if (finished.IsCompleted)
            return;

        _isLeaving = true;
        Capture.RecordingForm.Current?.RequestStop();
        await finished;
        // What it still has to do here was posted before it finished.
        await Dispatcher.InvokeAsync(() => { }, System.Windows.Threading.DispatcherPriority.Background);
        _isLeaving = false; // an update can still fail, and then OddSnap goes on
    }

    /// <summary>Signing out or shutting down waits for a recording too, for as long as Windows allows.</summary>
    protected override void OnSessionEnding(SessionEndingCancelEventArgs e)
    {
        base.OnSessionEnding(e);
        var saved = FinishRecordingBeforeLeavingAsync();
        if (saved.IsCompleted)
            return;

        var waiting = new System.Windows.Threading.DispatcherFrame();
        saved.ContinueWith(_ => waiting.Continue = false, TaskScheduler.Default);
        System.Windows.Threading.Dispatcher.PushFrame(waiting);
    }

    protected override void OnExit(ExitEventArgs e)
    {
        if (OnlyHasResources)
            return;

        Interlocked.Exchange(ref _isShuttingDown, 1);
        _captureToolbarWindow?.Close();
        _recentCapturesWindow?.Close();
        try { _settingsWindow?.Close(); } catch (Exception ex) { AppDiagnostics.LogError("shutdown.close-settings-window", ex); }
        _settingsWindow = null;
        CancelCaptureDelay();
        _idleTrimTimer?.Stop();
        try { SingleInstanceActivationService.Stop(); } catch (Exception ex) { AppDiagnostics.LogError("shutdown.single-instance-activation", ex); }
        BackgroundRuntimeJobService.NotificationRequested -= BackgroundRuntimeJobService_NotificationRequested;
        try { BackgroundRuntimeJobService.CancelAllRunningJobs(); } catch (Exception ex) { AppDiagnostics.LogError("shutdown.cancel-runtime-jobs", ex); }
        try { SoundService.Shutdown(); } catch (Exception ex) { AppDiagnostics.LogError("shutdown.sound-service", ex); }
        try { UI.RecordingEditorWindow.CleanedUp.Wait(TimeSpan.FromSeconds(3)); } catch (Exception ex) { AppDiagnostics.LogError("shutdown.recording-editor-files", ex); }
        try { _hotkeyService?.Dispose(); } catch (Exception ex) { AppDiagnostics.LogError("shutdown.dispose-hotkeys", ex); }
        try { _settingsService?.Dispose(); } catch (Exception ex) { AppDiagnostics.LogError("shutdown.dispose-settings", ex); }
        try { _historyService?.Dispose(); } catch (Exception ex) { AppDiagnostics.LogError("shutdown.dispose-history", ex); }
        _historyService = null;
        try { _imageSearchIndexService?.Dispose(); } catch (Exception ex) { AppDiagnostics.LogError("shutdown.dispose-image-search", ex); }
        _imageSearchIndexService = null;
        try { _trayIcon?.Dispose(); } catch (Exception ex) { AppDiagnostics.LogError("shutdown.dispose-tray-icon", ex); }
        try { OddSnap.Capture.CaptureOverlayThread.Stop(); } catch (Exception ex) { AppDiagnostics.LogError("shutdown.stop-capture-overlay-thread", ex); }
        try { OddSnap.Capture.DxgiScreenCapture.ResetCache(); } catch (Exception ex) { AppDiagnostics.LogError("shutdown.reset-dxgi-cache", ex); }
        // A second instance that only forwarded activation never owned the mutex.
        if (_ownsMutex)
            try { _mutex?.ReleaseMutex(); } catch (Exception ex) { AppDiagnostics.LogWarning("shutdown.release-mutex", ex.Message, ex); }
        try { _mutex?.Dispose(); } catch (Exception ex) { AppDiagnostics.LogError("shutdown.dispose-mutex", ex); }
        base.OnExit(e);
    }
}
