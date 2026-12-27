using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using System.Windows;
using System.Windows.Threading;
using OddSnap.Capture;
using OddSnap.Models;
using OddSnap.Services;
using OddSnap.UI;

namespace OddSnap;

public partial class App
{
    /// <param name="document">The same picture with its drawings apart, to change them later. Owned by this from now on.</param>
    /// <param name="replace">The file to write to, instead of a new one.</param>
    /// <param name="copyOnly">Only copy it: no file, history or upload.</param>
    /// <param name="finished">Told whether it was saved, for someone who still has what is needed to try again.</param>
    private void HandleCaptureResult(Bitmap result, bool useAiRedirect = false, bool addBackdrop = true, DrawingDocument? document = null, string? replace = null, bool copyOnly = false, Action<bool>? finished = null)
    {
        // The editor let the next capture start long ago. One that is being taken now must not be let go by a save.
        void LetNextCaptureStart(bool restoreUi = true)
        {
            if (finished is not null)
                return;
            if (restoreUi)
                ResetCapturing();
            else
                ResetCapturingWithoutUiRestore();
        }

        var settings = _settingsService!.Settings;
        var format = CaptureOutputService.ForNewCapture(settings.CaptureImageFormat);
        var ext = CaptureOutputService.GetExtension(format);
        string? requestedPath = replace;
        if (replace is null && !copyOnly && !TryResolveCaptureOutputPath(
                () => $"{Helpers.FileNameTemplate.Format(settings.FileNameTemplate, result.Width, result.Height, _captureForegroundProcessName)}.{ext}",
                format,
                "Capture error",
                "OddSnap could not prepare the capture save path. Choose another save folder in Settings and try again.",
                out requestedPath))
        {
            document?.Dispose();
            result.Dispose();
            finished?.Invoke(false);
            return;
        }

        _ = PersistCaptureAsync(result, requestedPath, saveHistory: settings.SaveHistory && !copyOnly, isSticker: false, providerName: null, addBackdrop && !useAiRedirect && settings.AddBackdrop ? settings.Backdrop : null, document, replacing: replace is not null)
            .ContinueWith(task =>
            {
                if (task.IsFaulted)
                {
                    finished?.Invoke(false);
                    var error = task.Exception?.GetBaseException();
                    if (!TryPostToAppDispatcher(() =>
                    {
                        LetNextCaptureStart();
                        ShowCaptureProcessingFailed(
                            "Capture error",
                            "OddSnap could not finish the capture result. Try again, or choose another save folder in Settings.",
                            error?.Message ?? "Capture failed");
                        ScheduleIdleMemoryTrim();
                    }, DispatcherPriority.Normal, "capture.result-failed-post"))
                    {
                        if (error is not null)
                            AppDiagnostics.LogError("capture.result-failed", error);
                        LetNextCaptureStart(restoreUi: false);
                    }
                    return;
                }

                var persisted = task.Result;
                var action = NormalizeAfterCaptureAction(settings.AfterCapture);
                var copyRequested = copyOnly || ShouldCopyAfterCapture(action);
                finished?.Invoke(persisted.SaveError is null);
                if (persisted.SaveError is not null && finished is not null)
                {
                    // It is still open where it came from.
                    persisted.Output.Dispose();
                    if (!TryPostToAppDispatcher(() =>
                    {
                        LetNextCaptureStart();
                        ShowNotSaved(persisted.SaveError);
                    }, DispatcherPriority.Normal, "capture.not-saved-post"))
                        LetNextCaptureStart(restoreUi: false);
                    return;
                }

                var clipboardPayload = PrepareCaptureClipboardPayload(persisted, copyRequested, out var clipboardPrepareError);
                if (!TryPostToAppDispatcher(() =>
                {
                    var copySucceeded = copyRequested && TryCopyCaptureOutputToClipboard(persisted.Output, persisted.FilePath, clipboardPayload, clipboardPrepareError);
                    LetNextCaptureStart();

                    if (!copyOnly && settings.RevealAfterCapture && persisted.FilePath != null)
                        ToastWindow.OpenFileLocation(persisted.FilePath);

                    if (persisted.PrivateInfoCheckFailed)
                    {
                        ToastWindow.ShowError(
                            "Private info was not hidden",
                            "OddSnap could not read the text in this screenshot, so it was not uploaded. Check it before you share it.");
                    }

                    bool willAiRedirect = useAiRedirect && persisted.FilePath != null && !persisted.PrivateInfoCheckFailed;
                    bool willUpload = !willAiRedirect && !persisted.PrivateInfoCheckFailed && UploadService.ShouldUploadScreenshot(
                        settings,
                        hasFilePath: persisted.FilePath != null,
                        useAiRedirect: useAiRedirect);

                    if (willAiRedirect)
                    {
                        persisted.Output.Dispose();
                        _ = StartAiRedirectAsync(persisted.FilePath!, persisted.HistoryEntry);
                    }
                    else if (willUpload)
                    {
                        // Don't show preview toast yet — upload handler will show result
                        persisted.Output.Dispose();
                        _ = UploadFileAsync(persisted.FilePath!, "Screenshot", persisted.HistoryEntry);
                    }
                    else
                    {
                        if (persisted.SaveError is not null)
                        {
                            // Stays until it is closed: there is no file to go back to.
                            ToastWindow.ShowImagePreview(persisted.Output, null, autoPin: true);
                            ShowNotSaved(persisted.SaveError);
                        }
                        else if (ShouldPreviewAfterCapture(action, persisted.FilePath, copySucceeded))
                        {
                            ToastWindow.ShowImagePreview(persisted.Output, persisted.FilePath, settings.AutoPinPreviews);
                        }
                        else
                        {
                            persisted.Output.Dispose();
                        }
                    }

                    if (!copyOnly)
                        ShowRecentCapturesAfterCapture();
                    ScheduleIdleMemoryTrim();
                }, DispatcherPriority.Normal, "capture.result-complete-post"))
                {
                    persisted.Output.Dispose();
                    LetNextCaptureStart(restoreUi: false);
                }
            }, TaskScheduler.Default);
    }

    /// <param name="document">What it was cut from, to correct it later.</param>
    private void HandleStickerResult(Bitmap result, string providerName, StickerDocument? document = null, bool fromEditor = false)
    {
        void LetNextCaptureStart(bool restoreUi = true)
        {
            if (fromEditor)
                return;
            if (restoreUi)
                ResetCapturing();
            else
                ResetCapturingWithoutUiRestore();
        }

        var settings = _settingsService!.Settings;
        if (!TryResolveCaptureOutputPath(
                () => $"{Helpers.FileNameTemplate.Format(settings.FileNameTemplate, result.Width, result.Height, _captureForegroundProcessName)}_sticker.png",
                CaptureImageFormat.Png,
                "Sticker error",
                "OddSnap could not prepare the sticker save path. Choose another save folder in Settings and try again.",
                out var requestedPath))
        {
            result.Dispose();
            return;
        }

        _ = PersistCaptureAsync(result, requestedPath, saveHistory: settings.SaveHistory, isSticker: true, providerName: providerName, sticker: document)
            .ContinueWith(task =>
            {
                if (task.IsFaulted)
                {
                    var error = task.Exception?.GetBaseException();
                    if (!TryPostToAppDispatcher(() =>
                    {
                        LetNextCaptureStart();
                        ShowCaptureProcessingFailed(
                            "Sticker error",
                            "OddSnap could not finish the sticker result. Try again, or check Settings -> Stickers.",
                            error?.Message ?? "Sticker processing failed");
                        ScheduleIdleMemoryTrim();
                    }, DispatcherPriority.Normal, "capture.sticker-result-failed-post"))
                    {
                        if (error is not null)
                            AppDiagnostics.LogError("capture.sticker-result-failed", error);
                        LetNextCaptureStart(restoreUi: false);
                    }
                    return;
                }

                var persisted = task.Result;
                var action = NormalizeAfterCaptureAction(settings.AfterCapture);
                var copyRequested = ShouldCopyAfterCapture(action);
                var clipboardPayload = PrepareCaptureClipboardPayload(persisted, copyRequested, out var clipboardPrepareError);
                if (!TryPostToAppDispatcher(() =>
                {
                    var copySucceeded = copyRequested && TryCopyCaptureOutputToClipboard(persisted.Output, persisted.FilePath, clipboardPayload, clipboardPrepareError);
                    LetNextCaptureStart();

                    if (settings.RevealAfterCapture && persisted.FilePath != null)
                        ToastWindow.OpenFileLocation(persisted.FilePath);

                    if (persisted.SaveError is not null)
                    {
                        ToastWindow.ShowImagePreview(persisted.Output, null, autoPin: true);
                        ShowNotSaved(persisted.SaveError);
                    }
                    else if (ShouldPreviewAfterCapture(action, persisted.FilePath, copySucceeded))
                    {
                        ToastWindow.ShowImagePreview(persisted.Output, persisted.FilePath, settings.AutoPinPreviews);
                    }
                    else
                    {
                        persisted.Output.Dispose();
                        ToastWindow.Show(copySucceeded ? "Sticker copied" : "Sticker ready");
                    }

                    if (persisted.FilePath != null && settings.AutoUploadScreenshots
                        && settings.ImageUploadDestination != UploadDestination.None)
                    {
                        _ = UploadFileAsync(persisted.FilePath, "Sticker", persisted.HistoryEntry);
                    }

                    ShowRecentCapturesAfterCapture();
                    ScheduleIdleMemoryTrim();
                }, DispatcherPriority.Normal, "capture.sticker-result-complete-post"))
                {
                    persisted.Output.Dispose();
                    LetNextCaptureStart(restoreUi: false);
                }
            }, TaskScheduler.Default);
    }

    private bool TryResolveCaptureOutputPath(
        Func<string> fileNameFactory,
        CaptureImageFormat format,
        string errorTitle,
        string errorRecovery,
        out string? requestedPath)
    {
        requestedPath = null;
        var settings = _settingsService!.Settings;
        if (!settings.SaveToFile)
            return true;

        try
        {
            var defaultPath = Helpers.CaptureSavePath.BuildAvailablePath(
                settings.SaveDirectory,
                fileNameFactory(),
                settings.SaveInMonthlyFolders);

            if (settings.AskForFileNameOnSave)
            {
                // SaveFileDialog must run on the WPF dispatcher thread.
                string? resolved = null;
                if (Dispatcher.CheckAccess())
                    resolved = ResolveSavePath(defaultPath, format);
                else
                    Dispatcher.Invoke(() => resolved = ResolveSavePath(defaultPath, format));
                requestedPath = resolved;
            }
            else
            {
                requestedPath = defaultPath;
            }

            if (requestedPath is null)
            {
                ResetCapturing();
                return false;
            }

            return true;
        }
        catch (Exception ex)
        {
            if (!TryPostToAppDispatcher(() =>
            {
                ResetCapturing();
                ShowCaptureProcessingFailed(errorTitle, errorRecovery, ex.Message);
                ScheduleIdleMemoryTrim();
            }, DispatcherPriority.Normal, "capture.resolve-save-path-failed-post"))
            {
                AppDiagnostics.LogError("capture.resolve-save-path", ex);
                ResetCapturingWithoutUiRestore();
            }
            return false;
        }
    }

    private Task<PersistedCaptureResult> PersistCaptureAsync(
        Bitmap source,
        string? requestedPath,
        bool saveHistory,
        bool isSticker,
        string? providerName,
        BackdropStyle? backdrop = null,
        DrawingDocument? document = null,
        bool replacing = false,
        StickerDocument? sticker = null)
    {
        var settings = _settingsService!.Settings;
        int maxLongEdge = settings.CaptureMaxLongEdge;
        // The file being replaced, or a type picked in the save window, can be another one than the setting.
        var captureFormat = (requestedPath is null ? null : CaptureOutputService.FormatOf(requestedPath)) ?? CaptureOutputService.ForNewCapture(settings.CaptureImageFormat);
        bool fillSeeThrough = !isSticker && !KeepsSeeThrough(captureFormat) && KeepsSeeThrough(settings.CaptureImageFormat);
        bool keepDrawings = settings.KeepDrawingsChangeable;
        long maxBytes = settings.MaxScreenshotMegabytes > 0 && !replacing && !isSticker ? settings.MaxScreenshotMegabytes * 1_000_000L : long.MaxValue;
        int jpegQuality = settings.JpegQuality;
        var privateKeywords = settings.HidePrivateInfo && !isSticker ? settings.PrivateInfoKeywords : null;
        bool findPrivateInfo = settings.HidePrivateInfo && settings.FindPrivateInfo && !isSticker;
        var ocrLanguageTag = settings.OcrLanguageTag;

        return Task.Run(async () =>
        {
            Bitmap? ownedSource = source;
            Bitmap? output = null;
            bool privateInfoCheckFailed = false;
            try
            {
                // First, before the image reaches a file, the history, the clipboard or an upload.
                if (findPrivateInfo || !string.IsNullOrWhiteSpace(privateKeywords))
                {
                    try
                    {
                        int hidden = await PrivateInfoHider.HideAsync(ownedSource, privateKeywords, ocrLanguageTag, findPrivateInfo).ConfigureAwait(false);
                        if (hidden > 0 && document is not null)
                        {
                            // What is kept for later must not show it either.
                            document.Original = null;
                            await PrivateInfoHider.HideAsync(document.Picture, privateKeywords, ocrLanguageTag, findPrivateInfo).ConfigureAwait(false);
                            if (document.Backdrop is { } below)
                                await PrivateInfoHider.HideAsync(below.Picture, privateKeywords, ocrLanguageTag, findPrivateInfo).ConfigureAwait(false);
                        }
                    }
                    catch (Exception ex)
                    {
                        privateInfoCheckFailed = true;
                        keepDrawings = false;
                        AppDiagnostics.LogError("capture.hide-private-info", ex);
                    }
                }

                if (backdrop is not null)
                {
                    try
                    {
                        var onBackdrop = BackdropRenderer.Render(ownedSource, backdrop);
                        ownedSource.Dispose();
                        ownedSource = onBackdrop;
                        if (document is not null)
                            document = document.WithBackdrop(backdrop, BackdropRenderer.Render(document.Picture, backdrop));
                    }
                    catch (Exception ex)
                    {
                        // The plain screenshot is better than none.
                        AppDiagnostics.LogError("capture.backdrop", ex);
                    }
                }

                if (maxLongEdge > 0 && Math.Max(ownedSource.Width, ownedSource.Height) > maxLongEdge)
                {
                    output = CaptureOutputService.PrepareBitmap(ownedSource, maxLongEdge);
                }
                else
                {
                    output = ownedSource;
                    ownedSource = null;
                }

                string? filePath = requestedPath;
                ArraySegment<byte>? png = null;
                Services.HistoryEntry? historyEntry = null;
                Exception? saveError = null;

                if (requestedPath != null)
                {
                    try
                    {
                        var directory = Path.GetDirectoryName(requestedPath);
                        if (string.IsNullOrWhiteSpace(directory))
                            throw new InvalidOperationException("Save path must include a directory.");

                        Directory.CreateDirectory(directory);
                        // Found by the old content of the file, and only gone once the new one is there.
                        var replacedDrawings = replacing ? DrawingStore.FilesFor(requestedPath) : [];
                        if (!replacing && captureFormat == CaptureImageFormat.Webp && !WebpCodec.CanHold(output.Size))
                        {
                            captureFormat = CaptureImageFormat.Png; // a long scrolling capture
                            requestedPath = Helpers.CaptureSavePath.GetAvailablePath(Path.ChangeExtension(requestedPath, CaptureOutputService.GetExtension(captureFormat)));
                        }

                        if (fillSeeThrough)
                            CaptureOutputService.FillSeeThrough(output);
                        if (isSticker || captureFormat == CaptureImageFormat.Png)
                            png = CaptureOutputService.SavePng(output, requestedPath);
                        else
                            CaptureOutputService.SaveBitmap(output, requestedPath, captureFormat, jpegQuality);
                        DrawingStore.DeleteFiles(replacedDrawings);

                        filePath = requestedPath;
                        if (new FileInfo(requestedPath).Length > maxBytes)
                        {
                            png = null; // the file is not this picture any more
                            var (smaller, extension) = ImageFitter.Fit(output, maxBytes);
                            File.Delete(requestedPath);
                            filePath = Helpers.CaptureSavePath.GetAvailablePath(Path.ChangeExtension(requestedPath, extension));
                            File.WriteAllBytes(filePath, smaller);
                        }
                    }
                    catch (Exception ex)
                    {
                        // A full disk or a folder that is not there. The picture can still be copied and saved elsewhere.
                        AppDiagnostics.LogError("capture.save", ex);
                        saveError = ex;
                        filePath = null;
                        png = null;
                    }
                }

                if (saveHistory && saveError is null)
                {
                    try
                    {
                        var historyService = EnsureHistoryService();
                        if (filePath != null && !isSticker)
                        {
                            historyEntry = historyService.TrackExistingCapture(
                                filePath,
                                output.Width,
                                output.Height,
                                isSticker ? HistoryKind.Sticker : HistoryKind.Image,
                                providerName);
                        }
                        else
                        {
                            historyEntry = isSticker
                                ? historyService.SaveStickerEntry(output, providerName)
                                : historyService.SaveCapture(output);
                            filePath = historyEntry.FilePath;
                        }
                    }
                    catch (Exception ex)
                    {
                        AppDiagnostics.LogError("capture.history", ex);
                        if (filePath is null)
                            saveError = ex; // history was the only place it would have been kept
                    }
                }

                if (replacing && filePath is not null)
                    SettingsMediaCache.ForgetThumb(filePath);
                if (keepDrawings && filePath is not null && sticker is not null)
                {
                    try
                    {
                        DrawingStore.SaveSticker(filePath, sticker);
                    }
                    catch (Exception ex)
                    {
                        AppDiagnostics.LogWarning("capture.keep-sticker", ex.Message, ex);
                    }
                }

                if (keepDrawings && filePath is not null && document is { } made && (made.Drawings.Length > 0 || made.Backdrop is not null || made.Original is not null))
                {
                    try
                    {
                        DrawingStore.Save(filePath, made);
                    }
                    catch (Exception ex)
                    {
                        // The capture itself is fine, it just can't be taken apart again.
                        AppDiagnostics.LogWarning("capture.keep-drawings", ex.Message, ex);
                    }
                }

                if (historyEntry is not null)
                {
                    try
                    {
                        SettingsWindow.WarmRecentHistoryThumbs(new[] { historyEntry }, maxCount: 1);
                    }
                    catch (Exception ex)
                    {
                        AppDiagnostics.LogWarning("capture.persist.warm-thumbnail", ex.Message, ex);
                    }
                }

                var result = new PersistedCaptureResult
                {
                    Output = output,
                    PrivateInfoCheckFailed = privateInfoCheckFailed,
                    FilePath = filePath,
                    HistoryEntry = historyEntry,
                    SaveError = saveError,
                    Png = png
                };
                output = null;
                return result;
            }
            catch
            {
                output?.Dispose();
                throw;
            }
            finally
            {
                ownedSource?.Dispose();
                document?.Dispose();
            }
        });
    }


    private static AfterCaptureAction NormalizeAfterCaptureAction(AfterCaptureAction action) =>
        Enum.IsDefined(typeof(AfterCaptureAction), action)
            ? action
            : AfterCaptureAction.PreviewAndCopy;

    internal static bool ShouldCopyAfterCapture(AfterCaptureAction action) =>
        action is AfterCaptureAction.CopyToClipboard or AfterCaptureAction.PreviewAndCopy;

    internal static bool ShouldPreviewAfterCapture(AfterCaptureAction action, string? filePath, bool copied) =>
        WantsPreview(action) || (filePath is null && !copied);

    internal static bool WantsPreview(AfterCaptureAction action) =>
        action is AfterCaptureAction.PreviewAndCopy or AfterCaptureAction.PreviewOnly;

    private static ClipboardService.ImageClipboardPayload? PrepareCaptureClipboardPayload(
        PersistedCaptureResult persisted,
        bool copyRequested,
        out Exception? prepareError)
    {
        prepareError = null;
        if (!copyRequested)
            return null;

        try
        {
            return ClipboardService.PrepareImageClipboardPayload(persisted.Output, persisted.FilePath, persisted.Png);
        }
        catch (Exception ex)
        {
            prepareError = ex;
            AppDiagnostics.LogWarning("capture.clipboard.prepare", $"Failed to prepare capture clipboard data: {ex.Message}", ex);
            return null;
        }
    }

    private static bool TryCopyCaptureOutputToClipboard(
        Bitmap output,
        string? filePath,
        ClipboardService.ImageClipboardPayload? preparedPayload = null,
        Exception? prepareError = null)
    {
        try
        {
            if (prepareError is not null)
            {
                throw new InvalidOperationException(
                    "OddSnap could not prepare the image data for the clipboard. Try saving or dragging the preview instead.",
                    prepareError);
            }

            if (preparedPayload is not null)
                ClipboardService.CopyPreparedImageToClipboard(preparedPayload);
            else
                ClipboardService.CopyToClipboard(output, filePath);

            return true;
        }
        catch (Exception ex)
        {
            ToastWindow.ShowError(
                "Copy failed",
                $"OddSnap could not copy the capture. The result flow will continue.\n{ex.Message}");
            return false;
        }
    }

    private static void ShowCaptureProcessingFailed(string title, string recoveryMessage, string details)
    {
        ToastWindow.ShowError(
            title,
            LocalizationService.Translate(recoveryMessage) + "\n" + details);
    }

    private static void ShowNotSaved(Exception error) => ShowCaptureProcessingFailed(
        "Save failed",
        "OddSnap could not save the preview. Choose another folder or check write permissions.",
        error.Message);

    private void HandleOcrResult(Bitmap result)
    {
        if (!TryPostToAppDispatcherAsync(async () =>
        {
            try
            {
                var langTag = _settingsService?.Settings.OcrLanguageTag;
                string text = await OcrService.RecognizeAsync(result, langTag);
                if (!string.IsNullOrWhiteSpace(text))
                {
                    SoundService.PlayTextSound();

                    if (_settingsService!.Settings.SaveHistory)
                        EnsureHistoryService().SaveOcrEntry(text);

                    if (_settingsService.Settings.OcrAutoCopyToClipboard)
                    {
                        var copied = TryCopyCaptureTextToClipboard(text);
                        ToastWindow.Show(copied
                            ? ToastSpec.Standard("OCR copied", ToastSpec.CompactTextPreview(text)) with { SuppressSound = true }
                            : ToastSpec.Standard("OCR ready", "Clipboard copy failed."));
                        if (!copied)
                        {
                            var window = new OcrResultWindow(text, _settingsService);
                            window.Show();
                        }
                    }
                    else
                    {
                        var window = new OcrResultWindow(text, _settingsService);
                        window.Show();
                    }
                }
                else
                {
                    ToastWindow.Show("OCR", "No text found");
                }
            }
            catch (Exception ex)
            {
                ShowCaptureProcessingFailed(
                    "OCR error",
                    "OddSnap could not read text from this capture. Try a clearer region, or check Settings -> OCR.",
                    ex.Message);
            }
            finally { result.Dispose(); }
            ScheduleIdleMemoryTrim();
        }, DispatcherPriority.Normal, "capture.ocr-post"))
        {
            result.Dispose();
        }
    }

}
