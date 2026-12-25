using System.Windows.Threading;
using OddSnap.Capture;
using OddSnap.Helpers;
using OddSnap.Models;
using OddSnap.Services;
using OddSnap.UI;

namespace OddSnap;

public partial class App
{
    public void RegisterHotkeys()
    {
        _hotkeyService?.Dispose();
        _hotkeyService = new HotkeyService();
        _hotkeyService.UnregisterAll();
        _hotkeyService.HotkeyPressed += OnHotkeyPressed;
        _hotkeyService.OcrHotkeyPressed += OnOcrHotkeyPressed;
        _hotkeyService.PickerHotkeyPressed += OnPickerHotkeyPressed;
        _hotkeyService.ScanHotkeyPressed += () => OnToolHotkeyPressed(CaptureMode.Scan);
        _hotkeyService.StickerHotkeyPressed += () => OnToolHotkeyPressed(CaptureMode.Sticker);
        _hotkeyService.CenterHotkeyPressed += () => OnToolHotkeyPressed(CaptureMode.Center);
        _hotkeyService.FreeformHotkeyPressed += () => OnToolHotkeyPressed(CaptureMode.Freeform);
        _hotkeyService.RulerHotkeyPressed += () => OnToolHotkeyPressed(CaptureMode.Ruler);
        _hotkeyService.GifHotkeyPressed += OnRecordHotkeyPressed;
        _hotkeyService.RecordGifHotkeyPressed += () => ToggleRecording(RecordingFormat.GIF);
        _hotkeyService.FullscreenHotkeyPressed += OnFullscreenHotkeyPressed;
        _hotkeyService.ActiveWindowHotkeyPressed += OnActiveWindowHotkeyPressed;
        _hotkeyService.ScrollCaptureHotkeyPressed += OnScrollCaptureHotkeyPressed;
        _hotkeyService.AiRedirectHotkeyPressed += OnAiRedirectHotkeyPressed;
        _hotkeyService.LastRegionHotkeyPressed += OnLastRegionHotkeyPressed;
        _hotkeyService.PinLastHotkeyPressed += PinLastCapture;
        _hotkeyService.RecentHotkeyPressed += ToggleRecentCaptures;
        _hotkeyService.ToolbarHotkeyPressed += ToggleCaptureToolbar;
        _hotkeyService.CopyOnlyHotkeyPressed += OnCopyOnlyHotkeyPressed;

        var s = _settingsService!.Settings;
        var failed = new List<string>();

        void TryRegister(bool ok, string label, uint mod, uint key)
        {
            if (!ok) failed.Add($"{LocalizationService.Translate(label)} ({HotkeyFormatter.Format(mod, key)})");
        }

        TryRegister(_hotkeyService.Register(s.HotkeyModifiers, s.HotkeyKey), "Capture", s.HotkeyModifiers, s.HotkeyKey);
        TryRegister(_hotkeyService.RegisterOcr(s.OcrHotkeyModifiers, s.OcrHotkeyKey), "OCR", s.OcrHotkeyModifiers, s.OcrHotkeyKey);
        TryRegister(_hotkeyService.RegisterPicker(s.PickerHotkeyModifiers, s.PickerHotkeyKey), "Color picker", s.PickerHotkeyModifiers, s.PickerHotkeyKey);
        TryRegister(_hotkeyService.RegisterScan(s.ScanHotkeyModifiers, s.ScanHotkeyKey), "Scanner", s.ScanHotkeyModifiers, s.ScanHotkeyKey);
        TryRegister(_hotkeyService.RegisterSticker(s.StickerHotkeyModifiers, s.StickerHotkeyKey), "Sticker", s.StickerHotkeyModifiers, s.StickerHotkeyKey);
        TryRegister(_hotkeyService.RegisterCenter(s.CenterHotkeyModifiers, s.CenterHotkeyKey), "Center select", s.CenterHotkeyModifiers, s.CenterHotkeyKey);
        var (freeformModifiers, freeformKey) = s.GetToolHotkey("free");
        TryRegister(_hotkeyService.RegisterFreeform(freeformModifiers, freeformKey), "Freeform select", freeformModifiers, freeformKey);
        TryRegister(_hotkeyService.RegisterRuler(s.RulerHotkeyModifiers, s.RulerHotkeyKey), "Ruler", s.RulerHotkeyModifiers, s.RulerHotkeyKey);
        TryRegister(_hotkeyService.RegisterGif(s.GifHotkeyModifiers, s.GifHotkeyKey), "Record", s.GifHotkeyModifiers, s.GifHotkeyKey);
        TryRegister(_hotkeyService.RegisterFullscreen(s.FullscreenHotkeyModifiers, s.FullscreenHotkeyKey), "Fullscreen", s.FullscreenHotkeyModifiers, s.FullscreenHotkeyKey);
        TryRegister(_hotkeyService.RegisterActiveWindow(s.ActiveWindowHotkeyModifiers, s.ActiveWindowHotkeyKey), "Active Window", s.ActiveWindowHotkeyModifiers, s.ActiveWindowHotkeyKey);
        TryRegister(_hotkeyService.RegisterScrollCapture(s.ScrollCaptureHotkeyModifiers, s.ScrollCaptureHotkeyKey), "Scroll Capture", s.ScrollCaptureHotkeyModifiers, s.ScrollCaptureHotkeyKey);
        TryRegister(_hotkeyService.RegisterAiRedirect(s.AiRedirectHotkeyModifiers, s.AiRedirectHotkeyKey), "AI redirects", s.AiRedirectHotkeyModifiers, s.AiRedirectHotkeyKey);
        var (lastRegionModifiers, lastRegionKey) = s.GetToolHotkey("_lastRegion");
        TryRegister(_hotkeyService.RegisterLastRegion(lastRegionModifiers, lastRegionKey), "Last captured region", lastRegionModifiers, lastRegionKey);
        var (recordGifModifiers, recordGifKey) = s.GetToolHotkey("_recordGif");
        TryRegister(_hotkeyService.RegisterRecordGif(recordGifModifiers, recordGifKey), "Record GIF", recordGifModifiers, recordGifKey);
        var (pinModifiers, pinKey) = s.GetToolHotkey("_pinLast");
        TryRegister(_hotkeyService.RegisterPinLast(pinModifiers, pinKey), "Pin last capture on top", pinModifiers, pinKey);
        var (recentModifiers, recentKey) = s.GetToolHotkey("_recent");
        TryRegister(_hotkeyService.RegisterRecent(recentModifiers, recentKey), "Recent captures", recentModifiers, recentKey);
        var (toolbarModifiers, toolbarKey) = s.GetToolHotkey("_toolbar");
        TryRegister(_hotkeyService.RegisterToolbar(toolbarModifiers, toolbarKey), "Show/hide toolbar", toolbarModifiers, toolbarKey);
        var (copyOnlyModifiers, copyOnlyKey) = s.GetToolHotkey("_copyOnly");
        TryRegister(_hotkeyService.RegisterCopyOnly(copyOnlyModifiers, copyOnlyKey), "Copy without saving", copyOnlyModifiers, copyOnlyKey);

        if (failed.Count > 0)
            ToastWindow.ShowActionable(
                "Hotkey conflict",
                string.Format(LocalizationService.Translate("{0} - already in use by another app"), string.Join(", ", failed)),
                "Open Keyboard Shortcuts", () => ShowSettings(navigate: window => window.OpenToolShortcuts()), warning: true);
        else if (!_readyToastShown)
        {
            _readyToastShown = true;
            // Windows shows this one. A window of our own at every start took half a second and 35 MB for as long as
            // OddSnap runs, which many days is never used for anything else.
            if (s.ShowStartupNotification)
                _trayIcon?.Notify(LocalizationService.Translate("OddSnap ready"), BuildReadyToastDetail(s));
        }
    }

    private async void ShowNewsAfterUpdate(bool isNewHere)
    {
        var settings = _settingsService!;
        var version = UpdateService.GetCurrentVersionLabel();
        var before = settings.Settings.LastNewsSeen;
        var due = WhatsNewWindow.IsDue(settings.Settings, version, isNewHere, FullscreenApp.OwnsTheScreen());
        if (settings.Settings.LastNewsSeen != before)
            settings.Save();
        if (!due)
            return;

        // Windows would put "OddSnap ready" in the same corner.
        _readyToastShown = true;
        try
        {
            var notes = await ReleaseNotes.LoadAsync(version);
            if (Dispatcher.HasShutdownStarted || FullscreenApp.OwnsTheScreen())
                return;

            settings.Settings.LastNewsSeen = version;
            settings.Save();
            if (notes.Count > 0)
                new WhatsNewWindow(notes, settings).Show();
        }
        catch (Exception ex)
        {
            // No internet, or GitHub is busy. The next start tries again.
            AppDiagnostics.LogWarning("whats-new.load", "The release notes could not be loaded.", ex);
        }
    }

    private static string BuildReadyToastDetail(AppSettings settings)
    {
        var captureHotkey = FormatConfiguredHotkey(settings.HotkeyModifiers, settings.HotkeyKey);
        var pickerHotkey = FormatConfiguredHotkey(settings.PickerHotkeyModifiers, settings.PickerHotkeyKey);

        if (captureHotkey is not null && pickerHotkey is not null)
            return T("{0} to capture, {1} for colors", captureHotkey, pickerHotkey);

        if (captureHotkey is not null)
            return T("{0} to capture. Right-click the tray icon for more tools.", captureHotkey);

        if (pickerHotkey is not null)
            return T("{0} for colors. Left-click the tray icon to capture.", pickerHotkey);

        return T("Left-click the tray icon to capture; right-click it for tools.");
    }

    // Placeholder-based lookup: the translation key is the template, and
    // string.Format fills the hotkey names in. Chinese word order often needs
    // the placeholder moved, so a plain concatenation would not be translatable.
    private static string T(string template, params object[] args)
    {
        var translated = LocalizationService.Translate(template);
        return args.Length == 0 ? translated : string.Format(translated, args);
    }

    private static string? FormatConfiguredHotkey(uint modifiers, uint key) =>
        key == 0 ? null : HotkeyFormatter.Format(modifiers, key);

    private void OnHotkeyPressed()
    {
        if (TrySwitchActiveOverlay(_settingsService!.Settings.DefaultCaptureMode))
            return;

        if (!TryBeginCapture()) return;
        HideSettingsForCapture();
        LaunchOverlay(_settingsService!.Settings.DefaultCaptureMode);
    }

    /// <summary>The usual screenshot, but it only goes to the clipboard: no file, history or upload.</summary>
    private void OnCopyOnlyHotkeyPressed()
    {
        if (TrySwitchActiveOverlay(_settingsService!.Settings.DefaultCaptureMode))
            return;

        if (!TryBeginCapture()) return;
        HideSettingsForCapture();
        LaunchOverlay(_settingsService!.Settings.DefaultCaptureMode, copyOnly: true);
    }

    private void OnToolHotkeyPressed(CaptureMode mode)
    {
        if (TrySwitchActiveOverlay(mode))
            return;

        if (!TryBeginCapture()) return;
        HideSettingsForCapture();
        LaunchOverlay(mode);
    }

    private void OnOcrHotkeyPressed()
    {
        if (TrySwitchActiveOverlay(CaptureMode.Ocr))
            return;

        if (!TryBeginCapture()) return;
        HideSettingsForCapture();
        LaunchOverlay(CaptureMode.Ocr);
    }

    private void OnPickerHotkeyPressed()
    {
        if (TrySwitchActiveOverlay(CaptureMode.ColorPicker))
            return;

        if (!TryBeginCapture()) return;
        HideSettingsForCapture();
        LaunchOverlay(CaptureMode.ColorPicker);
    }

    private void OnRecordHotkeyPressed() => ToggleRecording(_settingsService!.Settings.RecordingFormat);

    /// <summary>Stops the current recording, or starts choosing an area for a new one.</summary>
    private void ToggleRecording(RecordingFormat format)
    {
        if (RecordingForm.Current != null)
        {
            RecordingForm.Current.RequestStop();
            return;
        }

        if (!TryBeginCapture()) return;
        HideSettingsForCapture();
        LaunchRecording(format);
    }

    private void OnScrollCaptureHotkeyPressed()
    {
        if (!TryBeginCapture()) return;
        HideSettingsForCapture();
        LaunchScrollingCapture();
    }

    private void OnAiRedirectHotkeyPressed()
    {
        if (TrySwitchActiveOverlay(_settingsService!.Settings.DefaultCaptureMode))
            return;

        if (!TryBeginCapture()) return;
        HideSettingsForCapture();
        LaunchOverlay(_settingsService!.Settings.DefaultCaptureMode, useAiRedirect: true);
    }

    private void OnFullscreenHotkeyPressed()
    {
        if (!TryBeginCapture()) return;
        HideSettingsForCapture();
        LaunchWithDelay(() => CaptureFullscreenNow(copyOnly: false));
    }

    private void OnActiveWindowHotkeyPressed()
    {
        if (!TryBeginCapture()) return;
        HideSettingsForCapture();
        LaunchWithDelay(() => CaptureActiveWindowNow(copyOnly: false));
    }

    private void OnLastRegionHotkeyPressed()
    {
        if (!TryBeginCapture()) return;
        HideSettingsForCapture();
        LaunchWithDelay(CaptureLastRegionNow);
    }

    private void LaunchWithDelay(Action action)
    {
        if (Volatile.Read(ref _isShuttingDown) != 0)
        {
            ResetCapturing();
            return;
        }

        CancelCaptureDelay();
        int delay = _settingsService!.Settings.CaptureDelaySeconds;
        if (delay > 0)
        {
            int remaining = delay;
            ToastWindow.Show(string.Format(LocalizationService.Translate("Capturing in {0}..."), remaining), "");
            var timer = new DispatcherTimer { Interval = TimeSpan.FromSeconds(1) };
            timer.Tick += (_, _) =>
            {
                if (!ReferenceEquals(_captureDelayTimer, timer))
                {
                    timer.Stop();
                    return;
                }

                if (Volatile.Read(ref _isShuttingDown) != 0)
                {
                    CancelCaptureDelay();
                    ResetCapturing();
                    return;
                }

                remaining--;
                if (remaining > 0)
                    ToastWindow.Show(string.Format(LocalizationService.Translate("Capturing in {0}..."), remaining), "");
                else
                {
                    CancelCaptureDelay();
                    ToastWindow.DismissCurrent();
                    RunDelayedCaptureAction(action);
                }
            };
            _captureDelayTimer = timer;
            timer.Start();
            return;
        }

        RunDelayedCaptureAction(action);
    }

    private void CancelCaptureDelay()
    {
        var timer = _captureDelayTimer;
        _captureDelayTimer = null;
        timer?.Stop();
    }

    private void RunDelayedCaptureAction(Action action)
    {
        if (Volatile.Read(ref _isShuttingDown) != 0)
        {
            ResetCapturing();
            return;
        }

        try
        {
            action();
        }
        catch (Exception ex)
        {
            ResetCapturing();
            ShowCaptureProcessingFailed(
                "Capture error",
                "OddSnap could not start the delayed capture. Try again, or choose another capture mode.",
                ex.Message);
        }
    }

    private static bool TrySwitchActiveOverlay(CaptureMode mode) =>
        RegionOverlayForm.TrySwitchCurrentOverlayMode(mode);
}
