using OddSnap.Capture;
using OddSnap.Models;
using OddSnap.Services;
using OddSnap.UI;

namespace OddSnap;

public partial class App
{
    private CaptureToolbarWindow? _captureToolbarWindow;

    private void ToggleCaptureToolbar()
    {
        if (_captureToolbarWindow is { } existing)
        {
            existing.Close();
            return;
        }
        if (_settingsService is null || Volatile.Read(ref _isCapturing) != 0 || Volatile.Read(ref _isShuttingDown) != 0)
            return;
        bool isAllowed = true;
        AskForScreen(ref isAllowed);
        if (!isAllowed)
            return;

        var settings = _settingsService.Settings;
        var toolbar = new CaptureToolbarWindow(settings);
        // The quick toolbar takes focus. Freeze transient menus before it appears, unless a timer was requested.
        System.Drawing.Bitmap? frozen = null;
        System.Drawing.Rectangle bounds = default;
        if (settings.CaptureDelaySeconds == 0)
        {
            try { (frozen, bounds) = ScreenCapture.CaptureAllScreens(settings.ShowCursor); }
            catch (Exception ex) { AppDiagnostics.LogWarning("capture.toolbar-freeze", ex.Message, ex); }
        }

        _captureToolbarWindow = toolbar;
        toolbar.Closed += (_, _) =>
        {
            if (ReferenceEquals(_captureToolbarWindow, toolbar))
                _captureToolbarWindow = null;

            if (toolbar.SelectedTool == "_fullscreen" && frozen is not null &&
                Volatile.Read(ref _isShuttingDown) == 0 && TryBeginCapture())
            {
                HideSettingsForCapture();
                CaptureFullscreenNow(false, frozen, bounds);
                frozen = null;
                return;
            }

            frozen?.Dispose();
            frozen = null;
            if (toolbar.SelectedTool is { } id && Volatile.Read(ref _isShuttingDown) == 0)
                OnTrayToolRequested(id);
        };
        try { toolbar.Show(); }
        catch
        {
            frozen?.Dispose();
            _captureToolbarWindow = null;
            throw;
        }
    }

    private void OnTrayToolRequested(string id)
    {
        switch (id)
        {
            case "_fullscreen": OnFullscreenHotkeyPressed(); break;
            case "_activeWindow": OnActiveWindowHotkeyPressed(); break;
            case "_scrollCapture": OnScrollCaptureHotkeyPressed(); break;
            case "_record":
                if (RecordingForm.Current is { } recording) recording.RequestStop();
                else OnRecordHotkeyPressed();
                break;
            default:
                var tool = ToolDef.AllTools.FirstOrDefault(tool => tool.Id.Equals(id, StringComparison.OrdinalIgnoreCase));
                if (tool is { Group: 0, Mode: { } mode }) OnToolHotkeyPressed(mode);
                break;
        }
    }
}
