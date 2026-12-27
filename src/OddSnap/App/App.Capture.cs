using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using System.Windows;
using System.Windows.Threading;
using OddSnap.Capture;
using OddSnap.Models;
using OddSnap.Native;
using OddSnap.Services;
using OddSnap.UI;

namespace OddSnap;

public partial class App
{
    /// <summary>One capture at a time, and only when the system lets OddSnap see the screen.</summary>
    private bool TryBeginCapture()
    {
        bool isAllowed = true;
        AskForScreen(ref isAllowed);
        return isAllowed && Interlocked.CompareExchange(ref _isCapturing, 1, 0) == 0;
    }

    /// <summary>A Mac only allows it after its user said so. Windows always does, and Linux asks by itself.</summary>
    static partial void AskForScreen(ref bool isAllowed);

    /// <summary>Some systems ask the user which screen to record. That comes before our windows cover the question.</summary>
    static partial void PrepareRecording(bool showCursor);
    static partial void RecordingClosed();

    private void ResetCapturing()
    {
        Volatile.Write(ref _isCapturing, 0);
        RestoreSettingsAfterCapture();
    }

    private void HideSettingsForCapture()
    {
        _captureForegroundProcessName = GetForegroundProcessName();
        // Capture visibility is managed by OddSnapUiCaptureVisibility. Hiding the
        // settings window here would also change the active-window capture target.
    }

    private static string? GetForegroundProcessName()
    {
        try
        {
            var window = User32.GetForegroundWindow();
            if (window == IntPtr.Zero || User32.GetWindowThreadProcessId(window, out var processId) == 0 || processId == 0)
                return null;

            using var process = System.Diagnostics.Process.GetProcessById(checked((int)processId));
            return process.ProcessName;
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("capture.foreground-process", $"Could not resolve foreground process: {ex.Message}");
            return null;
        }
    }

    private void RestoreSettingsAfterCapture()
    {
        if (Interlocked.Exchange(ref _settingsHiddenForCapture, 0) == 0)
            return;

        _ = TryPostToAppDispatcher(() =>
        {
            if (_settingsWindow is not null)
                _settingsWindow.Show();
        }, DispatcherPriority.Background, "capture.restore-settings-post");
    }

    private sealed class PersistedCaptureResult
    {
        public bool PrivateInfoCheckFailed { get; init; }
        public required Bitmap Output { get; init; }
        public string? FilePath { get; init; }
        /// <summary>Why there is no file, although there should be one.</summary>
        public Exception? SaveError { get; init; }
        public Services.HistoryEntry? HistoryEntry { get; init; }
        /// <summary>The saved file's bytes when it is a PNG of exactly <see cref="Output"/>, so the clipboard needs no second one.</summary>
        public ArraySegment<byte>? Png { get; init; }
    }

    /// <summary>What a recording in one format uses: its file, frame rate, sound and camera.</summary>
    private RecordingTarget CreateRecordingTarget(AppSettings s, RecordingFormat format)
    {
        bool video = format != RecordingFormat.GIF;
        string extension = format switch { RecordingFormat.MP4 => ".mp4", RecordingFormat.WebM => ".webm", RecordingFormat.MKV => ".mkv", _ => ".gif" };
        string saveRoot = video ? Path.Combine(s.SaveDirectory, "Videos") : s.SaveDirectory;
        string saveDir = s.SaveInMonthlyFolders ? Helpers.CaptureSavePath.GetMonthDirectory(saveRoot) : saveRoot;
        string fileName = $"{Helpers.FileNameTemplate.Format(s.FileNameTemplate, 0, 0, _captureForegroundProcessName)}{extension}";
        return new RecordingTarget(
            format,
            video ? s.RecordingFps : s.GifFps,
            Helpers.CaptureSavePath.GetAvailablePath(Path.Combine(saveDir, fileName)),
            video && s.RecordMicrophone,
            video && s.RecordDesktopAudio,
            video && s.RecordWebcam ? new WebcamOptions(s.WebcamDeviceId, s.WebcamPosition, s.WebcamSize) : null);
    }

    private void LaunchRecording(RecordingFormat format)
    {
        bool hasFfmpeg = VideoRecorder.FindFfmpeg() is not null;
        if (format != RecordingFormat.GIF && !hasFfmpeg)
        {
            ResetCapturing();
            _ = TryPostToAppDispatcher(() =>
            {
                if (FfmpegInstaller.IsInstalling)
                    ToastWindow.Show("Installing FFmpeg", "Try again when it is ready.");
                else
                    ToastWindow.ShowActionable("Video recording needs FFmpeg", "It is free and only has to be installed once. GIF works without it.", "Install FFmpeg", () => _ = FfmpegInstaller.InstallAsync(), warning: true);
            }, DispatcherPriority.Normal, "capture.recording-ffmpeg-missing");
            return;
        }

        CaptureOverlayThread.StartWindow(() =>
        {
            using var pixels = new PerMonitorDpiScope();
            Bitmap? selectionScreenshot = null;
            RecordingForm? form = null;
            try
            {
                Theme.Refresh();
                var settings = _settingsService!.Settings;
                Helpers.UiChrome.SetUiScale(settings.UiScale);
                bool showCursor = settings.ShowCursor;
                PrepareRecording(showCursor);
                var capture = ScreenCapture.CaptureAllScreens(showCursor);
                selectionScreenshot = capture.Bitmap;
                var bounds = capture.Bounds;
                var s = settings;
                var target = CreateRecordingTarget(s, format);
                int maxH = s.RecordingQuality switch { RecordingQuality.P1080 => 1080, RecordingQuality.P720 => 720, RecordingQuality.P480 => 480, _ => 0 };
                form = new RecordingForm(selectionScreenshot, bounds, target.Fps, target.SavePath, target.Format, maxH,
                    showCursor, target.RecordMicrophone, s.MicrophoneDeviceId, target.RecordDesktopAudio, s.DesktopAudioDeviceId,
                    s.ShowCaptureMagnifier, s.WindowDetection, target.Webcam)
                {
                    Trim = s.TrimRecordings ? (s.TrimRecordingStartSeconds, s.TrimRecordingEndSeconds) : default,
                    ShowClicks = s.ShowClicksInRecordings,
                    AdjustsArea = s.AdjustRecordingArea,
                    CountdownSeconds = s.RecordingCountdownSeconds,
                    ShownKeys = s.ShowKeysInRecordings ? s.RecordingKeys : null,
                    // Every other format needs FFmpeg, so without it there is nothing to switch to.
                    TargetForFormat = hasFfmpeg ? choice => CreateRecordingTarget(s, choice) : null
                };
                selectionScreenshot = null;

                form.Shown += (_, _) =>
                {
                    _ = TryPostToAppDispatcher(
                        () => _trayIcon?.UpdateRecordingState(true),
                        DispatcherPriority.Background,
                        "capture.recording-shown-post");
                };

                form.SoundLost += message =>
                {
                    _ = TryPostToAppDispatcher(
                        () => ToastWindow.ShowError("Recording", message),
                        DispatcherPriority.Normal,
                        "capture.recording-sound-lost-post");
                };

                bool endedEarly = false;
                form.RecordingEndedEarly += () => endedEarly = true;

                // Short recordings are often done before there was time to say so.
                bool isEncoding = true;
                form.EncodingStarted += () =>
                {
                    _ = TryPostToAppDispatcher(
                        () =>
                        {
                            if (isEncoding)
                                ToastWindow.Show("Recording", "Encoding, please wait...");
                        },
                        DispatcherPriority.Background,
                        "capture.recording-encoding-started-post");
                };

                form.RecordingCompleted += (path, firstFrame) =>
                {
                    if (!TryPostToAppDispatcherAsync(async () =>
                    {
                        isEncoding = false;
                        _trayIcon?.UpdateRecordingState(false);
                        if (_isLeaving)
                        {
                            // No time for the editor, a preview or an upload. It is saved, and in the history.
                            firstFrame?.Dispose();
                            if (s.SaveHistory)
                                EnsureHistoryService().SaveMediaEntry(path);
                            return;
                        }

                        if (endedEarly)
                            ToastWindow.ShowError("Recording error", "The recording stopped early, for example because the disk is full. What was recorded until then is saved.");

                        bool edited = false;
                        if (s.OpenEditorAfterRecording)
                        {
                            if (!endedEarly)
                                ToastWindow.DismissCurrent();
                            (var kept, edited) = await EditNewRecordingAsync(path);
                            if (kept is null)
                            {
                                firstFrame?.Dispose();
                                ScheduleIdleMemoryTrim();
                                return;
                            }

                            path = kept;
                        }

                        if (!edited)
                            await FinishRecordingAsync(path);

                        Services.HistoryEntry? historyEntry = null;
                        try
                        {
                            if (s.SaveHistory)
                                historyEntry = EnsureHistoryService().SaveMediaEntry(path);
                        }
                        catch (Exception ex)
                        {
                            AppDiagnostics.LogError("capture.recording-history", ex, $"Failed to save recording history for {Path.GetFileName(path)}.");
                        }

                        var copiedToClipboard = TryCopyRecordingFileToClipboard(path);

                        var settings = _settingsService!.Settings;
                        bool isGif = string.Equals(Path.GetExtension(path), ".gif", StringComparison.OrdinalIgnoreCase);
                        bool willUpload = isGif
                            ? settings.AutoUploadGifs && settings.ImageUploadDestination != UploadDestination.None
                            : settings.AutoUploadVideos && settings.ImageUploadDestination != UploadDestination.None;

                        if (willUpload)
                        {
                            firstFrame?.Dispose();
                            _ = UploadFileAsync(path, isGif ? "GIF" : "Video", historyEntry);
                        }
                        else if (firstFrame != null)
                        {
                            ToastWindow.ShowImagePreview(
                                firstFrame,
                                isGif ? "GIF recorded" : "Video recorded",
                                copiedToClipboard ? "File copied to clipboard" : "Saved; clipboard copy failed",
                                path,
                                false);
                        }
                        else
                        {
                            var fi = new FileInfo(path);
                            string label = fi.Extension.TrimStart('.').ToUpper();
                            string size = fi.Length > 1024 * 1024
                                ? $"{fi.Length / 1024.0 / 1024.0:F1} MB"
                                : $"{fi.Length / 1024:N0} KB";
                            var copyStatus = copiedToClipboard
                                ? LocalizationService.Translate("File copied to clipboard")
                                : LocalizationService.Translate("Saved; clipboard copy failed");
                            ToastWindow.Show(
                                string.Format(LocalizationService.Translate("{0} recorded"), LocalizationService.Translate(label)),
                                fi.Name + " · " + size + " · " + copyStatus,
                                path);
                        }

                        ShowRecentCapturesAfterCapture();
                        ScheduleIdleMemoryTrim();
                    }, DispatcherPriority.Normal, "capture.recording-completed-post"))
                    {
                        firstFrame?.Dispose();
                        ResetCapturingWithoutUiRestore();
                    }
                };

                form.RecordingFailed += ex =>
                {
                    AppDiagnostics.LogError("capture.recording-failed", ex);
                    if (!TryPostToAppDispatcher(() =>
                    {
                        isEncoding = false;
                        _trayIcon?.UpdateRecordingState(false);
                        ResetCapturing();
                        ShowCaptureProcessingFailed(
                            "Recording error",
                            "OddSnap could not finish the recording. Try again, or check Settings -> Recording.",
                            ex.Message);
                        ScheduleIdleMemoryTrim();
                    }, DispatcherPriority.Normal, "capture.recording-failed-post"))
                    {
                        ResetCapturingWithoutUiRestore();
                    }
                };

                form.RecordingCancelled += () =>
                {
                    if (!TryPostToAppDispatcher(() =>
                    {
                        _trayIcon?.UpdateRecordingState(false);
                        ResetCapturing();
                    }, DispatcherPriority.Background, "capture.recording-cancelled-post"))
                    {
                        ResetCapturingWithoutUiRestore();
                    }
                };

                form.FormClosed += (_, _) =>
                {
                    RecordingClosed();
                    if (!TryPostToAppDispatcher(() =>
                    {
                        _trayIcon?.UpdateRecordingState(false);
                        ResetCapturing();
                    }, DispatcherPriority.Background, "capture.recording-closed-post"))
                    {
                        ResetCapturingWithoutUiRestore();
                    }
                };

                System.Windows.Forms.Application.Run(form);
            }
            catch (Exception ex)
            {
                selectionScreenshot?.Dispose();
                form?.Dispose();
                RecordingClosed();
                if (!TryPostToAppDispatcher(() =>
                {
                    ResetCapturing();
                    ShowCaptureProcessingFailed(
                        "Recording error",
                        "OddSnap could not start recording. Try again, or check Settings -> Recording.",
                        ex.Message);
                }, DispatcherPriority.Normal, "capture.recording-start-failed-post"))
                {
                    AppDiagnostics.LogError("capture.recording-start", ex);
                    ResetCapturingWithoutUiRestore();
                }
            }
        });
    }

    private void LaunchScrollingCapture(bool copyOnly = false)
    {
        CaptureOverlayThread.StartWindow(() =>
        {
            using var pixels = new PerMonitorDpiScope();
            Bitmap? selectionScreenshot = null;
            ScrollingCaptureForm? form = null;
            try
            {
                Theme.Refresh();
                var settings = _settingsService!.Settings;
                Helpers.UiChrome.SetUiScale(settings.UiScale);
                bool showCursor = settings.ShowCursor;
                var capture = ScreenCapture.CanSpanMonitors && settings.OverlayCaptureAllMonitors
                    ? ScreenCapture.CaptureAllScreens(showCursor)
                    : ScreenCapture.CaptureCurrentScreen(showCursor);
                selectionScreenshot = capture.Bitmap;
                var bounds = capture.Bounds;
                form = new ScrollingCaptureForm(selectionScreenshot, bounds, showCursor,
                    settings.ShowCaptureMagnifier,
                    settings.ScrollingCaptureMode);
                selectionScreenshot = null;

                form.CaptureCompleted += result =>
                {
                    if (!TryPostToAppDispatcher(() =>
                    {
                        HandleCaptureOrOpenEditor(result, useAiRedirect: false, copyOnly);
                        ScheduleIdleMemoryTrim();
                    }, DispatcherPriority.Normal, "capture.scrolling-completed-post"))
                    {
                        result.Dispose();
                        ResetCapturingWithoutUiRestore();
                    }
                };

                form.CaptureFailed += message =>
                {
                    if (!TryPostToAppDispatcher(() =>
                    {
                        ResetCapturing();
                        ShowCaptureProcessingFailed(
                            "Scroll capture error",
                            "OddSnap could not finish the scrolling capture. Try a smaller scroll area or a visible scrollable window.",
                            message);
                        ScheduleIdleMemoryTrim();
                    }, DispatcherPriority.Normal, "capture.scrolling-failed-post"))
                    {
                        AppDiagnostics.LogWarning("capture.scrolling-failed", message);
                        ResetCapturingWithoutUiRestore();
                    }
                };

                form.CaptureCancelled += () =>
                {
                    if (!TryPostToAppDispatcher(ResetCapturing, DispatcherPriority.Background, "capture.scrolling-cancelled-post"))
                        ResetCapturingWithoutUiRestore();
                };

                form.FormClosed += (_, _) =>
                {
                    if (!TryPostToAppDispatcher(ResetCapturing, DispatcherPriority.Background, "capture.scrolling-closed-post"))
                        ResetCapturingWithoutUiRestore();
                };

                System.Windows.Forms.Application.Run(form);
            }
            catch (Exception ex)
            {
                selectionScreenshot?.Dispose();
                form?.Dispose();
                if (!TryPostToAppDispatcher(() =>
                {
                    ResetCapturing();
                    ShowCaptureProcessingFailed(
                        "Scroll capture error",
                        "OddSnap could not start scrolling capture. Try again with a visible scrollable window.",
                        ex.Message);
                }, DispatcherPriority.Normal, "capture.scrolling-start-failed-post"))
                {
                    AppDiagnostics.LogError("capture.scrolling-start", ex);
                    ResetCapturingWithoutUiRestore();
                }
            }
        });
    }

    private void CaptureFullscreenNow(bool copyOnly, Bitmap? frozen = null, Rectangle frozenBounds = default)
    {
        Bitmap? bmp = null;
        try
        {
            if (frozen is not null && frozenBounds == ScreenCapture.GetVirtualScreenBounds())
            {
                bmp = frozen;
                frozen = null;
            }
            else
            {
                var capture = ScreenCapture.CaptureAllScreens(_settingsService!.Settings.ShowCursor);
                bmp = capture.Bitmap;
                // A single-monitor overlay froze only that monitor. Preserve it within the full desktop.
                if (frozen is not null)
                    ScreenCapture.RestoreFrozenMonitor(bmp, capture.Bounds, frozen, frozenBounds);
            }

            HandleCaptureOrOpenEditor(bmp, useAiRedirect: false, copyOnly);
            bmp = null;
        }
        catch (Exception ex)
        {
            bmp?.Dispose();
            ResetCapturing();
            ShowCaptureProcessingFailed(
                "Capture error",
                "OddSnap could not capture the screen. Try again, or choose another capture mode.",
                ex.Message);
        }
        finally
        {
            frozen?.Dispose();
        }
    }

    private void CaptureActiveWindowNow(bool copyOnly)
    {
        Bitmap? bmp = null;
        try
        {
            var bounds = ScreenCapture.GetVirtualScreenBounds();
            var hwnd = Native.User32.GetForegroundWindow();
            if (!WindowDetector.TryGetCapturableWindowBounds(hwnd, bounds, out var windowRect, out var failureMessage))
            {
                ResetCapturing();
                ToastWindow.ShowError("Capture error", failureMessage);
                return;
            }

            var captureRegion = new Rectangle(
                windowRect.Left + bounds.X,
                windowRect.Top + bounds.Y,
                windowRect.Width,
                windowRect.Height);
            captureRegion.Intersect(bounds);

            if (captureRegion.Width <= 1 || captureRegion.Height <= 1)
            {
                ResetCapturing();
                ToastWindow.ShowError("Capture error", "Active window is out of bounds. Use region capture or move the window onscreen.");
                return;
            }

            bmp = ScreenCapture.CaptureRegion(captureRegion, _settingsService!.Settings.ShowCursor);
            // Only a window that is on the screen completely has all four of its corners in the picture.
            if (captureRegion.Size == windowRect.Size && KeepsSeeThrough(_settingsService.Settings.CaptureImageFormat))
                WindowShape.RoundCorners(bmp, hwnd);
            HandleCaptureOrOpenEditor(bmp, useAiRedirect: false, copyOnly);
            bmp = null;
        }
        catch (Exception ex)
        {
            bmp?.Dispose();
            ResetCapturing();
            ShowCaptureProcessingFailed(
                "Capture error",
                "OddSnap could not capture the active window. Try again, or use region capture.",
                ex.Message);
        }
    }

    /// <summary>JPEG and BMP files have no see-through pixels: rounded corners would come out black in them.</summary>
    private static bool KeepsSeeThrough(CaptureImageFormat format) => format is CaptureImageFormat.Png or CaptureImageFormat.Webp;

    private void CaptureLastRegionNow()
    {
        Bitmap? bmp = null;
        try
        {
            var settings = _settingsService!.Settings;
            var region = Helpers.LastCaptureRegion.Resolve(settings, ScreenCapture.GetVirtualScreenBounds());
            if (region.Width <= 1 || region.Height <= 1)
            {
                ResetCapturing();
                ToastWindow.ShowActionable("No previous region", "Take a region screenshot first, then use this hotkey again.",
                    "Start Region Capture", OnHotkeyPressed, warning: true);
                return;
            }

            bmp = ScreenCapture.CaptureRegion(region, settings.ShowCursor);
            HandleCaptureOrOpenEditor(bmp, useAiRedirect: false, copyOnly: false);
            bmp = null;
        }
        catch (Exception ex)
        {
            bmp?.Dispose();
            ResetCapturing();
            ShowCaptureProcessingFailed(
                "Capture error",
                "OddSnap could not recapture the previous region. Select a new region and try again.",
                ex.Message);
        }
    }

    partial void PrepareToastBehindOverlay(CaptureMode mode, bool opensEditor);

    private void LaunchOverlay(CaptureMode initialMode, bool useAiRedirect = false, bool copyOnly = false)
    {
        Interlocked.Exchange(ref _captureRequestedTimestamp, PerformanceTrace.Timestamp());
        LaunchWithDelay(() => LaunchOverlayNow(initialMode, useAiRedirect, copyOnly));
    }

    private void LaunchOverlayNow(CaptureMode initialMode, bool useAiRedirect, bool copyOnly)
    {
        var requestedAt = Interlocked.Exchange(ref _captureRequestedTimestamp, 0);
        if (requestedAt == 0)
            requestedAt = PerformanceTrace.Timestamp();
        try
        {
            CaptureOverlayThread.Post(() => RunOverlayCaptureSession(initialMode, useAiRedirect, copyOnly, requestedAt));
        }
        catch (Exception ex)
        {
            ResetCapturing();
            ShowCaptureProcessingFailed(
                "Capture error",
                "OddSnap could not start the capture overlay. Try again, or check capture settings.",
                ex.Message);
        }
    }

    private void RunOverlayCaptureSession(CaptureMode initialMode, bool useAiRedirect, bool copyOnly, long requestedAt)
    {
        Bitmap? screenshot = null;
        _ = CaptureEscapeKeyHook.WasPressed(); // forgets one from before the shortcut
        try
        {
            CaptureOverlayHotPathWarmup.Stop();
            var screenshotStarted = PerformanceTrace.Timestamp();
            bool showCursor = _settingsService!.Settings.ShowCursor;
            (screenshot, var bounds) = ScreenCapture.CanSpanMonitors && _settingsService.Settings.OverlayCaptureAllMonitors
                ? ScreenCapture.CaptureAllScreensLowLatency(showCursor)
                : ScreenCapture.CaptureCurrentScreenLowLatency(showCursor);
            PerformanceTrace.LogIfSlow(
                "perf.capture.overlay-screenshot",
                screenshotStarted,
                TimeSpan.FromMilliseconds(80),
                $"{bounds.Width}x{bounds.Height} mode={initialMode}");

            var overlay = new RegionOverlayForm(
                screenshot,
                bounds,
                initialMode,
                _settingsService!.Settings.WindowDetection,
                _settingsService!.Settings.CenterSelectionAspectRatio)
            {
                ShowCrosshairGuides = _settingsService!.Settings.ShowCrosshairGuides,
                DetectWindows = _settingsService.Settings.DetectWindows,
                ShowCaptureMagnifier = _settingsService.Settings.ShowCaptureMagnifier,
                SmoothFreehand = _settingsService.Settings.SmoothFreehand,
                AnnotationStrokeShadow = _settingsService.Settings.AnnotationStrokeShadow,
                AdjustsArea = _settingsService.Settings.AdjustScreenshotArea,
                CaptureDockSide = _settingsService.Settings.CaptureDockSide,
                UiScale = _settingsService.Settings.UiScale
            };
            overlay.TakeShortcuts();
            overlay.SetEnabledTools(_settingsService.Settings.EnabledTools);
            overlay.SetToolbarLayout(
                _settingsService.Settings.ToolbarToolOrderIds,
                _settingsService.Settings.ToolbarPinnedToolIds);
            overlay.SetShowToolNumberBadges(_settingsService.Settings.ShowToolNumberBadges);
            overlay.ApplyAnnotationPreferences(_settingsService.Settings.Annotation);
            overlay.FormClosed += (_, _) => SaveAnnotationPreferences(overlay);
            overlay.Shown += (_, _) => CaptureFlash.Prepare(overlay);
            overlay.Shown += (_, _) =>
            {
                PerformanceTrace.LogElapsed(
                    "perf.capture.overlay-shown",
                    requestedAt,
                    $"{bounds.Width}x{bounds.Height} mode={initialMode}");
                PrepareToastBehindOverlay(initialMode, opensEditor: _settingsService.Settings.OpenEditorAfterCapture && !copyOnly && !useAiRedirect);
            };

            overlay.RegionSelected += sel =>
            {
                overlay.Hide();
                CaptureFlash.Show(sel with { X = sel.X + bounds.X, Y = sel.Y + bounds.Y }, isWindow: sel == overlay.ClickedWindowBounds);
                var cropped = overlay.RenderSelection(sel);
                var document = overlay.CreateDocument(sel);
                // The window is still there below the overlay, in the shape the picture should have.
                if (sel == overlay.ClickedWindowBounds && KeepsSeeThrough(_settingsService.Settings.CaptureImageFormat) &&
                    WindowDetector.FindWindow(sel, bounds) is var window && WindowShape.RoundCorners(cropped, window))
                {
                    if (document is not null)
                        WindowShape.RoundCorners(document.Picture, window);
                }
                overlay.Close();
                try
                {
                    Helpers.LastCaptureRegion.Store(
                        _settingsService.Settings,
                        new Rectangle(sel.X + bounds.X, sel.Y + bounds.Y, sel.Width, sel.Height));
                    _settingsService.Save();
                }
                catch (Exception ex)
                {
                    AppDiagnostics.LogWarning("capture.last-region-save", $"Could not persist the last capture region: {ex.Message}", ex);
                }
                HandleCaptureOrOpenEditor(cropped, useAiRedirect, copyOnly, document);
            };

            overlay.FreeformSelected += fbmp =>
            {
                overlay.Hide();
                var (area, outline) = overlay.FreeformShape;
                area.Offset(bounds.Location);
                CaptureFlash.Show(area, outline);
                overlay.Close();
                HandleCaptureOrOpenEditor(fbmp, useAiRedirect, copyOnly);
            };

            overlay.OcrRegionSelected += sel =>
            {
                overlay.Hide();
                var cropped = overlay.RenderSelection(sel);
                overlay.Close();
                HandleOcrResult(cropped);
            };

            overlay.ScanRegionSelected += sel =>
            {
                overlay.Hide();
                SoundService.PlayScanSound();
                var scanned = overlay.RenderSelection(sel);
                overlay.Close();
                if (!TryPostToAppDispatcherAsync(async () =>
                {
                    Bitmap? preview = null;
                    try
                    {
                        ToastWindow.Show(ToastSpec.Standard("Scan", "Reading code...") with { SuppressSound = true });
                        var scanResult = await ProcessScanCaptureAsync(scanned);
                        var decoded = scanResult.Decoded;
                        preview = scanResult.Preview;
                        if (decoded is not null)
                        {
                            var copySucceeded = TryCopyCaptureTextToClipboard(decoded.Text);
                            if (_settingsService!.Settings.SaveHistory)
                                EnsureHistoryService().SaveCodeEntry(decoded.Text, decoded.Format.ToString());
                            var prev = decoded.Text.Length > 100 ? decoded.Text[..100] + "..." : decoded.Text;
                            var title = decoded.Format == ZXing.BarcodeFormat.QR_CODE
                                ? copySucceeded ? "QR Code copied" : "QR Code found"
                                : copySucceeded ? "Barcode copied" : "Barcode found";
                            if (preview is not null)
                            {
                                ToastWindow.ShowInlinePreview(preview, title, prev, suppressSound: true);
                                preview = null;
                            }
                            else
                            {
                                ToastWindow.Show(ToastSpec.Standard(title, prev) with { SuppressSound = true });
                            }
                        }
                        else
                        {
                            ToastWindow.Show("Scan", "No QR/barcode found");
                        }
                    }
                    catch (Exception ex)
                    {
                        ShowCaptureProcessingFailed(
                            "Scan failed",
                            "OddSnap could not scan this region. Try a clearer QR/barcode region.",
                            ex.Message);
                    }
                    finally
                    {
                        preview?.Dispose();
                        scanned.Dispose();
                        ScheduleIdleMemoryTrim();
                    }
                }, DispatcherPriority.Normal, "capture.scan-post"))
                {
                    scanned.Dispose();
                }
            };

            overlay.StickerRegionSelected += sel =>
            {
                overlay.Hide();
                var sticker = overlay.RenderSelection(sel);
                overlay.Close();

                if (!TryPostToAppDispatcherAsync(async () =>
                {
                    try
                    {
                        var settings = _settingsService!.Settings.StickerUploadSettings;
                        string? setupMessage = settings.Provider switch
                        {
                            StickerProvider.LocalCpu when !LocalStickerEngineService.IsModelDownloaded(settings.GetActiveLocalEngine()) =>
                                "Go to Settings > Stickers and select Download model.",
                            StickerProvider.LocalCpu when !await RembgRuntimeService.IsRuntimeReadyAsync(settings.LocalExecutionProvider) =>
                                "Go to Settings > Stickers and select Set up model.",
                            StickerProvider.RemoveBg when string.IsNullOrWhiteSpace(settings.RemoveBgApiKey) =>
                                "Add your Remove.bg API key in Settings > Stickers.",
                            StickerProvider.Photoroom when string.IsNullOrWhiteSpace(settings.PhotoroomApiKey) =>
                                "Add your Photoroom API key in Settings > Stickers.",
                            StickerProvider.None => "Choose a sticker provider in Settings > Stickers.",
                            _ => null
                        };
                        if (setupMessage is not null)
                        {
                            ShowStickerSettingsToast("Sticker setup needed", setupMessage, warning: true);
                            return;
                        }

                        ToastWindow.Show("Sticker", "Processing, please wait...");
                        var processed = await StickerService.ProcessAsync(sticker, settings);
                        if (processed.Success && processed.Image is not null)
                        {
                            using var cutout = processed.Cutout;
                            var document = StickerDocument.Create(sticker, cutout ?? processed.Image, cutout is not null && settings.AddStroke, cutout is not null && settings.AddShadow);
                            HandleStickerResult(processed.Image, processed.ProviderName, document);
                        }
                        else
                        {
                            AppDiagnostics.LogWarning("capture.sticker", processed.Error);
                            ShowStickerSettingsToast("Sticker failed", "Check your model or provider in Settings > Stickers and try again.", warning: false);
                        }
                    }
                    catch (Exception ex)
                    {
                        AppDiagnostics.LogError("capture.sticker", ex);
                        ShowStickerSettingsToast("Sticker failed", "Check your model or provider in Settings > Stickers and try again.", warning: false);
                    }
                    finally
                    {
                        sticker.Dispose();
                        ScheduleIdleMemoryTrim();
                    }
                }, DispatcherPriority.Normal, "capture.sticker-post"))
                {
                    sticker.Dispose();
                }
            };

            overlay.ColorPicked += hex =>
            {
                _ = TryPostToAppDispatcher(() =>
                {
                    SoundService.PlayColorSound();
                    string bare = hex.TrimStart('#');
                    var copySucceeded = TryCopyCaptureTextToClipboard(bare);
                    byte r = Convert.ToByte(bare[..2], 16);
                    byte g = Convert.ToByte(bare[2..4], 16);
                    byte b = Convert.ToByte(bare[4..6], 16);
                    ToastWindow.ShowWithColor(copySucceeded ? "Color copied" : "Color picked", bare,
                        System.Windows.Media.Color.FromRgb(r, g, b), suppressSound: true);

                    if (_settingsService!.Settings.SaveHistory)
                        EnsureHistoryService().SaveColorEntry(bare);
                }, DispatcherPriority.Normal, "capture.color-picked-post");
                overlay.Close();
            };

            overlay.ToolbarActionRequested += actionId =>
            {
                // The delay already ran before opening the overlay. Closing it dismisses Start and flyouts.
                Bitmap? frozen = null;
                if (actionId == "_fullscreen")
                {
                    if (overlay.HasAnnotations)
                        frozen = overlay.RenderAnnotatedBitmap();
                    else
                    {
                        frozen = screenshot;
                        screenshot = null; // Transfer ownership before FormClosed releases the frame.
                    }
                }

                overlay.Hide();
                overlay.Close();
                if (!TryPostToAppDispatcher(
                        () => LaunchToolbarActionFromOverlay(actionId, copyOnly, frozen, bounds),
                        DispatcherPriority.Background,
                        "capture.toolbar-action-post"))
                {
                    frozen?.Dispose();
                    ResetCapturingWithoutUiRestore();
                }
            };

            overlay.FormClosed += (_, _) =>
            {
                screenshot?.Dispose();
                screenshot = null;

                var mode = overlay.CurrentMode;
                if (mode is CaptureMode.Rectangle or CaptureMode.Center or CaptureMode.Freeform)
                {
                    _ = TryPostToAppDispatcher(() =>
                    {
                        _settingsService!.Settings.LastCaptureMode = mode;
                        _settingsService.Save();
                    }, DispatcherPriority.Background, "capture.save-last-mode-post");
                }

                if (!TryPostToAppDispatcher(ResetCapturing, DispatcherPriority.Background, "capture.overlay-closed-post"))
                    ResetCapturingWithoutUiRestore();
            };

            overlay.PrepareFirstMoveChrome();
            overlay.Show();
        }
        catch (Exception ex)
        {
            screenshot?.Dispose();
            if (!TryPostToAppDispatcher(() =>
            {
                ResetCapturing();
                ShowCaptureProcessingFailed(
                    "Capture error",
                    "OddSnap could not start the capture overlay. Try again, or check capture settings.",
                    ex.Message);
            }, DispatcherPriority.Normal, "capture.overlay-start-failed-post"))
            {
                AppDiagnostics.LogError("capture.overlay-start", ex);
                ResetCapturingWithoutUiRestore();
            }
        }
    }

    /// <summary>
    /// Saves a capture, or (with "Open editor after capture" on) opens it in the editor first.
    /// </summary>
    /// <param name="document">The same picture with its drawings apart, if there are any.</param>
    private void HandleCaptureOrOpenEditor(Bitmap result, bool useAiRedirect, bool copyOnly, DrawingDocument? document = null)
    {
        // The shortcut that sends a capture on to an AI does that at once: the editor would save it as any other.
        if (copyOnly || useAiRedirect || !_settingsService!.Settings.OpenEditorAfterCapture)
        {
            HandleCaptureResult(result, useAiRedirect, document: document, copyOnly: copyOnly);
            return;
        }

        // Runs after the overlay's own close handling has finished on the app thread.
        if (!TryPostToAppDispatcher(() =>
            {
                ResetCapturing(); // the next capture can start while this one is edited
                if (document is null)
                {
                    OpenImageEditor(result);
                    return;
                }

                result.Dispose();
                OpenImageEditor(document.Picture, document: document);
            }, DispatcherPriority.Background, "capture.open-editor-post"))
            HandleCaptureResult(result, useAiRedirect, document: document);
    }

    private void LaunchToolbarActionFromOverlay(string actionId, bool copyOnly, Bitmap? frozen, Rectangle bounds)
    {
        Volatile.Write(ref _isCapturing, 1);

        switch (actionId)
        {
            case "_fullscreen":
                CaptureFullscreenNow(copyOnly, frozen, bounds);
                break;
            case "_activeWindow":
                LaunchWithDelay(() => CaptureActiveWindowNow(copyOnly));
                break;
            case "_scrollCapture":
                LaunchScrollingCapture(copyOnly);
                break;
            case "_record":
                if (RecordingForm.Current != null)
                {
                    RecordingForm.Current.RequestStop();
                    ResetCapturing();
                }
                else
                {
                    LaunchRecording(_settingsService!.Settings.RecordingFormat);
                }
                break;
            default:
                ResetCapturing();
                break;
        }
    }

    private static Task<ScanProcessingResult> ProcessScanCaptureAsync(Bitmap scanned)
        => Task.Run(() =>
        {
            var decoded = BarcodeService.DecodeDetailed(scanned);
            if (decoded is null)
                return new ScanProcessingResult(null, null);

            Bitmap? preview = null;
            try
            {
                preview = BarcodeService.RenderPreview(decoded.Text, decoded.Format);
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogWarning("capture.scan.preview", $"Failed to render scan preview: {ex.Message}", ex);
            }

            return new ScanProcessingResult(decoded, preview);
        });

    private sealed record ScanProcessingResult(BarcodeDecodeResult? Decoded, Bitmap? Preview);

    private static bool TryCopyCaptureTextToClipboard(string text)
    {
        try
        {
            ClipboardService.CopyTextToClipboard(text);
            return true;
        }
        catch (Exception ex)
        {
            ToastWindow.ShowError(
                "Copy failed",
                $"OddSnap could not copy this capture result. The result will still be shown and saved when history is enabled.\n{ex.Message}");
            return false;
        }
    }

    private static bool TryCopyRecordingFileToClipboard(string path)
    {
        try
        {
            ClipboardService.CopyFilesToClipboard(path);
            return true;
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("recording.copy-file", $"Failed to copy recording file {Path.GetFileName(path)}: {ex.Message}", ex);
            return false;
        }
    }

    /// <summary>Remembers the last colors, text style, font, shadow, saved colors and starred fonts.</summary>
    private void SaveAnnotationPreferences(RegionOverlayForm overlay)
    {
        if (_settingsService is null)
            return;

        var prefs = overlay.GetAnnotationPreferences();
        bool shadow = overlay.ChosenStrokeShadow ?? _settingsService.Settings.AnnotationStrokeShadow;
        var current = System.Text.Json.JsonSerializer.Serialize(_settingsService.Settings.Annotation);
        if (shadow == _settingsService.Settings.AnnotationStrokeShadow && current == System.Text.Json.JsonSerializer.Serialize(prefs))
            return;

        try
        {
            _settingsService.Settings.Annotation = prefs;
            _settingsService.Settings.AnnotationStrokeShadow = shadow;
            _settingsService.Save();
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("capture.annotation-preferences-save", $"Could not save annotation preferences: {ex.Message}", ex);
        }
    }
}
