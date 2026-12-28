using System.Drawing;
using System.Drawing.Imaging;
using System.Diagnostics;
using System.IO;
using System.Windows;
using System.Threading.Tasks;
using Microsoft.Win32;
using OddSnap.Capture;
using OddSnap.Models;
using OddSnap.Services;
using OddSnap.UI;
using SaveFileDialog = Microsoft.Win32.SaveFileDialog;

namespace OddSnap;

public partial class App
{
    private static readonly UploadDestination[] GoogleLensFallbackHosts =
    {
        UploadDestination.Litterbox,
        UploadDestination.TmpFiles,
        UploadDestination.Uguu,
        UploadDestination.Gofile,
        UploadDestination.ImgBB,
        UploadDestination.Imgur,
        UploadDestination.Catbox
    };
    private const int GoogleLensTotalUploadTimeoutSeconds = 60;
    private const int GoogleLensPerHostUploadTimeoutSeconds = 18;

    private static string CleanErrorMessage(string? msg)
    {
        if (string.IsNullOrWhiteSpace(msg)) return "Unknown error";
        // Strip HTML responses (Imgur etc. return full HTML error pages)
        if (msg.Contains('<') && msg.Contains('>'))
        {
            // Try to extract just the title or first text content
            var titleMatch = System.Text.RegularExpressions.Regex.Match(msg, @"<title>([^<]+)</title>");
            if (titleMatch.Success) return titleMatch.Groups[1].Value.Trim();
            // Strip all tags
            var stripped = System.Text.RegularExpressions.Regex.Replace(msg, @"<[^>]+>", " ").Trim();
            stripped = System.Text.RegularExpressions.Regex.Replace(stripped, @"\s+", " ");
            if (stripped.Length > 120) stripped = stripped[..120] + "...";
            return stripped.Length > 0 ? stripped : "Server returned an error";
        }
        if (msg.Length > 150) return msg[..150] + "...";
        return msg;
    }

    private static string BuildUploadFailureToastBody(string? savedFileName, string providerName, string error, bool isRateLimit)
    {
        var providerLabel = string.IsNullOrWhiteSpace(providerName) ? "Upload" : providerName;
        var detail = $"{providerLabel}: {error}";
        var recovery = isRateLimit
            ? "Try another upload destination or wait before retrying."
            : LocalizationService.Format("Check {0} settings or try another upload destination.", providerLabel);

        return string.IsNullOrWhiteSpace(savedFileName)
            ? $"{detail}\n{recovery}"
            : LocalizationService.Format("Saved to {0}", savedFileName) + $"\n{detail}\n{recovery}";
    }

    private static string BuildUploadUnexpectedErrorToastBody(string? savedFileName, string error)
    {
        var detail = string.IsNullOrWhiteSpace(error) ? "Upload failed." : error;
        const string recovery = "The file is still saved. Check Settings -> Uploads, then retry from History or try another destination.";

        return string.IsNullOrWhiteSpace(savedFileName)
            ? $"{detail}\n{recovery}"
            : LocalizationService.Format("Saved to {0}", savedFileName) + $"\n{detail}\n{recovery}";
    }

    private async Task UploadFileAsync(string filePath, string label, Services.HistoryEntry? historyEntry = null)
    {
        Interlocked.Increment(ref _activeUploadCount);
        try
        {
            var dest = _settingsService!.Settings.ImageUploadDestination;
            var settings = _settingsService.Settings.ImageUploadSettings;
            if (UploadService.IsAiChatDestination(dest))
            {
                await RunAiRedirectCoreAsync(filePath, historyEntry, settings, settings.AiChatProvider);
                return;
            }

            // Validate destination setup before attempting upload.
            var configurationError = UploadService.GetConfigurationError(dest, settings);
            if (!string.IsNullOrWhiteSpace(configurationError))
            {
                var saved = filePath != null ? Path.GetFileName(filePath) : null;
                var body = saved != null ? LocalizationService.Format("Saved to {0}", saved) + $"\n{configurationError}" : configurationError;
                SaveUploadFailure(filePath, historyEntry, UploadService.GetName(dest), configurationError);
                ToastWindow.ShowActionable("Upload setup needed", body, "Open Upload Settings",
                    () => ShowSettings(navigate: window => window.OpenUploads(stickers: false)), warning: true, filePath);
                return;
            }

            SoundService.PlayUploadStartSound();
            var result = await UploadService.UploadAsync(filePath, dest, settings);

            if (result.Success)
            {
                SoundService.PlayUploadDoneSound();

                var entry = historyEntry ?? _historyService?.Entries.FirstOrDefault(e =>
                    string.Equals(e.FilePath, filePath, StringComparison.OrdinalIgnoreCase));
                if (entry != null)
                {
                    entry.UploadUrl = result.Url;
                    var providerName = string.IsNullOrWhiteSpace(result.ProviderName)
                        ? UploadService.GetName(dest)
                        : result.ProviderName;
                    var previousProvider = entry.UploadProvider;
                    entry.UploadProvider = providerName;
                    if (string.IsNullOrWhiteSpace(previousProvider))
                    {
                        var currentName = Path.GetFileName(entry.FilePath);
                        var prefix = providerName.ToLowerInvariant() + "_";
                        entry.FileName = currentName.StartsWith(prefix, StringComparison.OrdinalIgnoreCase)
                            ? currentName
                            : prefix + currentName;
                    }
                    entry.UploadError = null;
                    EnsureHistoryService().UpdateEntry(entry);
                }

                var host = Uri.TryCreate(result.Url, UriKind.Absolute, out var uploadUri)
                    ? uploadUri.Host
                    : "link";
                try
                {
                    ClipboardService.CopyTextToClipboard(result.Url);
                    ToastWindow.Show(ToastSpec.Standard("Uploaded", string.Format(LocalizationService.Translate("Link copied · {0}"), host), filePath) with { SuppressSound = true });
                }
                catch (Exception ex)
                {
                    ToastWindow.ShowError("Copy failed", BuildUploadCopyFailureToastBody(ex.Message), filePath);
                }
            }
            else
            {
                var providerName = UploadService.GetName(dest);
                AppDiagnostics.LogWarning("upload.toast-failed", $"{providerName} upload failed for {Path.GetFileName(filePath)}: {result.Error}");
                var errTitle = result.IsRateLimit ? "Upload rate-limited" : "Upload failed";
                var errMsg = CleanErrorMessage(result.Error);
                SaveUploadFailure(filePath, historyEntry, providerName, errMsg);
                var saved = filePath != null ? Path.GetFileName(filePath) : null;
                var body = BuildUploadFailureToastBody(saved, providerName, errMsg, result.IsRateLimit);
                ToastWindow.ShowError(errTitle, body, filePath);
            }
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError("upload.toast-error", ex, $"Unexpected upload error for {Path.GetFileName(filePath)}.");
            var errMsg = CleanErrorMessage(ex.Message);
            var saved = filePath != null ? Path.GetFileName(filePath) : null;
            var body = BuildUploadUnexpectedErrorToastBody(saved, errMsg);
            SaveUploadFailure(filePath, historyEntry, "Upload", errMsg);
            ToastWindow.ShowError("Upload error", body, filePath);
        }
        finally
        {
            Interlocked.Decrement(ref _activeUploadCount);
            ScheduleIdleMemoryTrim();
        }
    }

    private void SaveUploadFailure(string? filePath, Services.HistoryEntry? historyEntry, string providerName, string error)
    {
        try
        {
            if (string.IsNullOrWhiteSpace(filePath))
                return;

            var entry = historyEntry ?? _historyService?.Entries.FirstOrDefault(e =>
                string.Equals(e.FilePath, filePath, StringComparison.OrdinalIgnoreCase));
            if (entry is null)
                return;

            entry.UploadProvider = string.IsNullOrWhiteSpace(providerName) ? "Upload" : providerName;
            entry.UploadError = string.IsNullOrWhiteSpace(error) ? "Upload failed" : error;
            EnsureHistoryService().UpdateEntry(entry);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError("upload.history-failure", ex);
        }
    }

    private void SaveUploadSuccess(string? filePath, Services.HistoryEntry? historyEntry, string url, string providerName)
    {
        try
        {
            if (string.IsNullOrWhiteSpace(filePath) || string.IsNullOrWhiteSpace(url))
                return;

            var entry = historyEntry ?? _historyService?.Entries.FirstOrDefault(e =>
                string.Equals(e.FilePath, filePath, StringComparison.OrdinalIgnoreCase));
            if (entry is null)
                return;

            entry.UploadUrl = url;
            entry.UploadProvider = string.IsNullOrWhiteSpace(providerName) ? "Upload" : providerName;
            entry.UploadError = null;
            EnsureHistoryService().UpdateEntry(entry);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError("upload.history-success", ex);
        }
    }

    /// <summary>Opens a saved capture in the chosen site, from a capture's menu.</summary>
    internal void OpenInAiTool(Services.HistoryEntry entry, AiChatProvider provider)
    {
        if (!File.Exists(entry.FilePath))
        {
            ToastWindow.ShowError("File missing", "This capture was moved or deleted.");
            return;
        }

        _ = StartAiRedirectAsync(entry.FilePath, entry, provider);
    }

    private async Task StartAiRedirectAsync(string filePath, Services.HistoryEntry? historyEntry = null, AiChatProvider? provider = null)
    {
        try
        {
            var settings = _settingsService!.Settings.ImageUploadSettings;
            await RunAiRedirectCoreAsync(filePath, historyEntry, settings, provider ?? settings.AiChatProvider);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError("ai-redirect.error", ex, $"Unexpected AI redirect error for {Path.GetFileName(filePath)}.");
            ToastWindow.ShowError(
                "AI Redirect failed",
                BuildAiRedirectFailureToastBody(CleanErrorMessage(ex.Message)),
                filePath);
        }
        finally
        {
            ScheduleIdleMemoryTrim();
        }
    }

    private async Task RunAiRedirectCoreAsync(
        string filePath,
        Services.HistoryEntry? historyEntry,
        UploadSettings settings,
        AiChatProvider provider)
    {
        SoundService.PlayUploadStartSound();
        Bitmap? previewBitmap = null;
        try
        {
            var providerName = UploadService.GetAiChatProviderName(provider);
            if (provider == AiChatProvider.GoogleLens)
            {
                var lensUpload = await TryUploadForGoogleLensAsync(filePath, settings);
                if (!lensUpload.Success || string.IsNullOrWhiteSpace(lensUpload.Url))
                {
                    var errMsg = CleanErrorMessage(lensUpload.Error);
                    var saved = Path.GetFileName(filePath);
                    SaveUploadFailure(filePath, historyEntry, providerName, errMsg);
                    ToastWindow.ShowError(
                        "Google Lens upload failed",
                        string.Format(LocalizationService.Translate("Saved to {0}"), saved) + "\n" + errMsg,
                        filePath);
                    return;
                }

                var lensUrl = UploadService.BuildGoogleLensUrl(lensUpload.Url);
                SaveUploadSuccess(filePath, historyEntry, lensUpload.Url, lensUpload.ProviderName);
                if (!OpenExternalUrl(lensUrl))
                    return;

                SoundService.PlayUploadDoneSound();
                ToastWindow.Show(ToastSpec.Standard("Google Lens Ready", string.Format(LocalizationService.Translate("Opened from {0}."), lensUpload.ProviderName), filePath) with { SuppressSound = true });
                return;
            }

            var startUrl = UploadService.BuildAiChatStartUrl(provider);
            if (string.IsNullOrWhiteSpace(startUrl))
            {
                var errMsg = LocalizationService.Translate("Choose an AI Redirect provider in Settings -> Uploads.");
                var saved = Path.GetFileName(filePath);
                SaveUploadFailure(filePath, historyEntry, providerName, errMsg);
                ToastWindow.ShowError(
                    "AI Redirect not configured",
                    string.Format(LocalizationService.Translate("Saved to {0}"), saved) + "\n" + errMsg,
                    filePath);
                return;
            }

            if (!OpenExternalUrl(startUrl))
                return;

            SoundService.PlayUploadDoneSound();
            previewBitmap = await TryLoadPreviewBitmapAsync(filePath);
            if (previewBitmap is not null)
            {
                var copySucceeded = TryCopyAiRedirectImageToClipboard(previewBitmap, filePath);
                ToastWindow.Show(ToastSpec.ImagePreview(
                    previewBitmap,
                    "AI Redirect Ready",
                    copySucceeded
                        ? LocalizationService.Format("Opened {0}. This toast is pinned so you can drag the image in or press Ctrl+V.", providerName)
                        : LocalizationService.Format("Opened {0}. Clipboard copy failed; drag the image from this pinned toast.", providerName),
                    filePath,
                    autoPin: true,
                    transparentShell: false,
                    showOverlayButtons: true,
                    clickActionUrl: startUrl,
                    clickActionLabel: providerName) with
                { SuppressSound = true });
                previewBitmap = null;
            }
            else
            {
                ToastWindow.Show(ToastSpec.Standard("AI Redirect Ready", string.Format(LocalizationService.Translate("Opened {0}. Use Ctrl+V in the chat box."), providerName), filePath) with { SuppressSound = true });
            }
        }
        finally
        {
            previewBitmap?.Dispose();
        }
    }

    private static bool OpenExternalUrl(string url)
    {
        if (string.IsNullOrWhiteSpace(url))
        {
            ToastWindow.ShowError("Open failed", "No browser URL was generated for the upload.");
            return false;
        }

        try
        {
            using var process = Process.Start(new ProcessStartInfo
            {
                FileName = url,
                UseShellExecute = true
            });
            if (process is null)
            {
                ToastWindow.ShowError("Open failed", "Windows did not open the browser.");
                return false;
            }

            return true;
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("upload.external-url-open", $"Failed to open external URL: {ex.Message}", ex);
            ToastWindow.ShowError(
                "Open failed",
                $"OddSnap could not open the browser for this upload. Copy the upload link from the toast or History and open it manually.\n{ex.Message}");
            return false;
        }
    }

    private static string BuildUploadCopyFailureToastBody(string details)
    {
        const string recovery = "Upload succeeded, but OddSnap could not copy the link. Open History and copy the upload link manually.";
        return string.IsNullOrWhiteSpace(details) ? recovery : $"{recovery}\n{details}";
    }

    private static string BuildAiRedirectFailureToastBody(string details)
    {
        const string recovery = "OddSnap could not finish AI Redirect. Check Settings -> Uploads, then retry from the saved file.";
        return string.IsNullOrWhiteSpace(details) ? recovery : $"{recovery}\n{details}";
    }

    private static bool TryCopyAiRedirectImageToClipboard(Bitmap previewBitmap, string filePath)
    {
        try
        {
            ClipboardService.CopyToClipboard(previewBitmap, filePath);
            return true;
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("ai-redirect.copy-failed", $"Clipboard image copy failed for {Path.GetFileName(filePath)}: {ex.Message}");
            return false;
        }
    }

    private string? ResolveSavePath(string defaultPath, CaptureImageFormat format)
    {
        if (!_settingsService!.Settings.AskForFileNameOnSave)
            return defaultPath;

        var initialDirectory = Path.GetDirectoryName(defaultPath);
        if (!string.IsNullOrWhiteSpace(initialDirectory))
            Directory.CreateDirectory(initialDirectory);

        var dlg = new SaveFileDialog
        {
            InitialDirectory = initialDirectory,
            FileName = Path.GetFileName(defaultPath),
            Filter = format switch
            {
                CaptureImageFormat.Jpeg => "JPEG image|*.jpg;*.jpeg|PNG image|*.png|WebP image|*.webp|Bitmap image|*.bmp",
                CaptureImageFormat.Bmp => "Bitmap image|*.bmp|PNG image|*.png|JPEG image|*.jpg;*.jpeg|WebP image|*.webp",
                CaptureImageFormat.Webp => "WebP image|*.webp|PNG image|*.png|JPEG image|*.jpg;*.jpeg|Bitmap image|*.bmp",
                _ => "PNG image|*.png|JPEG image|*.jpg;*.jpeg|WebP image|*.webp|Bitmap image|*.bmp"
            },
            AddExtension = true,
            OverwritePrompt = true
        };

        RegionOverlayForm.CloseTransientUi();
        var owner = Application.Current?.Windows.OfType<Window>().FirstOrDefault(w => w.IsVisible && w.IsActive)
            ?? Application.Current?.Windows.OfType<Window>().FirstOrDefault(w => w.IsVisible);
        return owner is null
            ? (dlg.ShowDialog() == true ? dlg.FileName : null)
            : (dlg.ShowDialog(owner) == true ? dlg.FileName : null);
    }

    private static Task<Bitmap?> TryLoadPreviewBitmapAsync(string filePath)
        => Task.Run(() => TryLoadPreviewBitmap(filePath));

    private static Bitmap? TryLoadPreviewBitmap(string filePath)
    {
        try
        {
            return Helpers.BitmapPerf.LoadDetached(filePath);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("ai-redirect.preview-load", $"Failed to load AI Redirect preview image {Path.GetFileName(filePath)}: {ex.Message}", ex);
            return null;
        }
    }

    private static async Task<GoogleLensUploadAttempt> TryUploadForGoogleLensAsync(string filePath, UploadSettings settings)
    {
        var primary = UploadService.NormalizeAiChatUploadDestination(settings.AiChatUploadDestination);
        var candidates = new List<UploadDestination>();
        if (primary is not (UploadDestination.FileIo or UploadDestination.TempHosts))
            candidates.Add(primary);

        foreach (var fallback in GoogleLensFallbackHosts)
        {
            if (!candidates.Contains(fallback))
                candidates.Add(fallback);
        }

        var errors = new List<string>();
        var failed = new List<UploadDestination>();
        using var totalTimeout = new CancellationTokenSource(TimeSpan.FromSeconds(GoogleLensTotalUploadTimeoutSeconds));
        foreach (var candidate in UploadService.RecentlyFailedHosts.PutLast(candidates))
        {
            if (totalTimeout.IsCancellationRequested)
            {
                errors.Add(BuildGoogleLensTotalTimeoutMessage());
                break;
            }

            var configurationError = UploadService.GetConfigurationError(candidate, settings);
            if (!string.IsNullOrWhiteSpace(configurationError))
            {
                errors.Add($"{UploadService.GetName(candidate)}: {configurationError}");
                continue;
            }

            using var hostTimeout = CancellationTokenSource.CreateLinkedTokenSource(totalTimeout.Token);
            hostTimeout.CancelAfter(TimeSpan.FromSeconds(GoogleLensPerHostUploadTimeoutSeconds));

            var result = await UploadService.UploadAsync(filePath, candidate, settings, hostTimeout.Token, othersToTry: true);
            if (result.Success && !string.IsNullOrWhiteSpace(result.Url))
            {
                UploadService.RecentlyFailedHosts.Remember(failed, candidate);
                return new GoogleLensUploadAttempt
                {
                    Success = true,
                    Url = result.Url,
                    Destination = candidate,
                    ProviderName = string.IsNullOrWhiteSpace(result.ProviderName) ? UploadService.GetName(candidate) : result.ProviderName
                };
            }

            if (result.HostFailed || hostTimeout.IsCancellationRequested)
                failed.Add(candidate);

            if (hostTimeout.IsCancellationRequested)
            {
                errors.Add(totalTimeout.IsCancellationRequested
                    ? BuildGoogleLensTotalTimeoutMessage()
                    : LocalizationService.Format("{0}: timed out after {1} seconds.", UploadService.GetName(candidate), GoogleLensPerHostUploadTimeoutSeconds));

                if (totalTimeout.IsCancellationRequested)
                    break;
                continue;
            }

            errors.Add($"{UploadService.GetName(candidate)}: {CleanErrorMessage(result.Error)}");
        }

        return new GoogleLensUploadAttempt
        {
            Error = string.Join(" | ", errors.Where(error => !string.IsNullOrWhiteSpace(error))),
            Destination = primary
        };
    }

    private static string BuildGoogleLensTotalTimeoutMessage()
        => LocalizationService.Format("Google Lens upload timed out after {0} seconds. Check your connection or choose another Lens upload destination in Settings -> Uploads.", GoogleLensTotalUploadTimeoutSeconds);

    private sealed class GoogleLensUploadAttempt
    {
        public bool Success { get; init; }
        public string Url { get; init; } = "";
        public string Error { get; init; } = "";
        public UploadDestination Destination { get; init; }
        public string ProviderName { get; init; } = "";
    }
}
