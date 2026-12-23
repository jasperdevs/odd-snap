using System.Diagnostics;
using System.IO;
using System.Windows;
#if !STORE
using Velopack;
using Velopack.Sources;
#endif
using OddSnap.Services;

namespace OddSnap.UI;

public partial class SettingsWindow
{
#if !STORE
    private const int VelopackUpdateCheckTimeoutSeconds = 20;
    private const int VelopackUpdateStallTimeoutSeconds = 60;

    private CancellationTokenSource? _updateDownload;
    private bool _updateDownloadCancelled;
#endif

    private async void CheckUpdatesButton_Click(object sender, RoutedEventArgs e)
    {
        RefreshDependenciesIfShown(checkForUpdates: true);
        if (PackagedApp.IsPackaged)
        {
            OpenStoreUpdates();
            return;
        }

        await RefreshUpdateStatusAsync(true);
    }

#if STORE
    // The button only shows for updates that OddSnap installs itself.
    private void DownloadUpdateButton_Click(object sender, RoutedEventArgs e)
    {
    }
#else
    private async void DownloadUpdateButton_Click(object sender, RoutedEventArgs e)
    {
        if (_updateDownload is { } download)
        {
            _updateDownloadCancelled = true;
            DownloadUpdateButton.IsEnabled = false;
            download.Cancel();
            return;
        }

        if (_latestUpdate is null || _updateActionInProgress)
            return;

        _updateActionInProgress = true;
        DownloadUpdateButton.IsEnabled = false;
        try
        {
            await InstallUpdateAsync();
        }
        catch (Exception ex)
        {
            if (_isClosed)
                return;

            UpdateStatusText.Text = LocalizationService.Translate("Update failed");
            UpdateDetailText.Text = LocalizationService.Translate("Try checking again, or open the latest release manually.");
            SetLoadingTextShimmer(UpdateStatusText, false, isTitle: true);
            ToastWindow.ShowError(
                LocalizationService.Translate("Update failed"),
                LocalizationService.Translate("OddSnap could not finish the update. Try checking again, or open the release manually from Settings -> About.") + "\n" + ex.Message);
        }
        finally
        {
            ResetUpdateActionGuardAfterCooldown();
        }
    }
#endif

    private async Task RefreshUpdateStatusAsync(bool isManualCheck)
    {
        if (_updateCheckInFlight || _isClosed)
            return;

        // The Microsoft Store updates the packaged app.
        if (PackagedApp.IsPackaged)
        {
            UpdateDetailText.Text = $"{LocalizationService.Format("Version {0}", UpdateService.GetCurrentVersionLabel().TrimStart('v'))} · Microsoft Store";
            return;
        }

        _updateCheckInFlight = true;
        CheckUpdatesButton.IsEnabled = false;
        CheckUpdatesButton.Content = LocalizationService.Translate("Checking...");
        CheckUpdatesButton.Visibility = Visibility.Visible;
        DownloadUpdateButton.Visibility = Visibility.Collapsed;
        ShowCurrentBuild(UpdateState.Unknown);

        try
        {
            _latestUpdate = await UpdateService.CheckForUpdatesAsync(forceRefresh: isManualCheck);
            if (_isClosed)
                return;

            ShowCurrentBuild(_latestUpdate.IsUpdateAvailable ? UpdateState.Available : UpdateState.UpToDate);
            if (_latestUpdate.IsUpdateAvailable)
            {
                DownloadUpdateButton.Content = CanInstallUpdate()
                    ? LocalizationService.Translate("Update")
                    : LocalizationService.Translate("Open release");
                DownloadUpdateButton.ToolTip = _latestUpdate.StatusMessage;
                DownloadUpdateButton.Visibility = Visibility.Visible;
                CheckUpdatesButton.Visibility = Visibility.Collapsed;
            }
            else if (isManualCheck)
            {
                ToastWindow.Show("OddSnap is up to date", UpdateService.GetCurrentVersionLabel());
            }
        }
        catch (Exception ex)
        {
            if (_isClosed)
                return;

            _latestUpdate = null;
            // With the actual reason (offline, GitHub rate limit, timeout...).
            UpdateDetailText.Text = $"{LocalizationService.Translate("Update check failed")} · {ex.Message}";
            if (isManualCheck)
            {
                ToastWindow.ShowError(
                    LocalizationService.Translate("Update check failed"),
                    LocalizationService.Translate("OddSnap could not check GitHub Releases. Check your connection and try again.") + "\n" + ex.Message);
            }
        }
        finally
        {
            _updateCheckInFlight = false;
            if (!_isClosed)
            {
                CheckUpdatesButton.IsEnabled = true;
                if (!_updateActionInProgress)
                    DownloadUpdateButton.IsEnabled = true;
                CheckUpdatesButton.Content = LocalizationService.Translate("Check now");
            }
        }
    }

    private static void OpenStoreUpdates()
    {
        try
        {
            using var process = Process.Start(new ProcessStartInfo("ms-windows-store://downloadsandupdates") { UseShellExecute = true });
        }
        catch (Exception ex)
        {
            ToastWindow.ShowError(LocalizationService.Translate("Open failed"), ex.Message);
        }
    }

    private void ShowCurrentBuild(UpdateState state)
    {
        UpdateStatusText.Text = "OddSnap";
        SetLoadingTextShimmer(UpdateStatusText, false, isTitle: true);
        SetTextWithLink(
            UpdateDetailText,
            DescribeVersion(state),
            UpdateService.GetCurrentVersionLabel().TrimStart('v'),
            "https://github.com/jasperdevs/odd-snap/releases/latest",
            LocalizationService.Translate("Manual download"));
    }

    private static bool OpenExternalUrl(string url)
    {
        if (string.IsNullOrWhiteSpace(url))
        {
            ToastWindow.ShowError(
                LocalizationService.Translate("Open failed"),
                LocalizationService.Translate("No update link is available."));
            return false;
        }

        if (!Uri.TryCreate(url.Trim(), UriKind.Absolute, out var uri) ||
            (uri.Scheme != Uri.UriSchemeHttp && uri.Scheme != Uri.UriSchemeHttps))
        {
            ToastWindow.ShowError(
                LocalizationService.Translate("Open failed"),
                LocalizationService.Translate("The update link is not a valid web link."));
            return false;
        }

        try
        {
            using var process = System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo
            {
                FileName = uri.AbsoluteUri,
                UseShellExecute = true
            });
            if (process is null)
            {
                ToastWindow.ShowError(
                    LocalizationService.Translate("Open failed"),
                    LocalizationService.Translate("Windows did not open the update link. Copy the link from Settings -> About and open it manually."));
                return false;
            }

            return true;
        }
        catch (Exception ex)
        {
            ToastWindow.ShowError(
                LocalizationService.Translate("Open failed"),
                LocalizationService.Translate("OddSnap could not open the update link. Copy the link from Settings -> About and open it manually.") + "\n" + ex.Message);
            return false;
        }
    }

#if !STORE
    private async Task InstallUpdateAsync()
    {
        if (_latestUpdate is null || _isClosed)
            return;

        var latestUpdate = _latestUpdate;

        if (_updateCheckInFlight)
            return;

        if (!CanInstallUpdate())
        {
            var opened = OpenExternalUrl(latestUpdate.DownloadUrl);
            UpdateStatusText.Text = opened
                ? LocalizationService.Translate("Release opened")
                : LocalizationService.Translate("Open release failed");
            UpdateDetailText.Text = opened
                ? LocalizationService.Translate("Use the installer from GitHub Releases to update this build.")
                : LocalizationService.Translate("Windows did not open the release link. Try checking again or open GitHub Releases manually.");
            return;
        }

        _updateCheckInFlight = true;
        CheckUpdatesButton.IsEnabled = false;
        DownloadUpdateButton.IsEnabled = false;
        CheckUpdatesButton.Content = LocalizationService.Translate("Checking...");
        DownloadUpdateButton.Content = LocalizationService.Translate("Updating...");
        UpdateStatusText.Text = LocalizationService.Translate("Preparing update...");
        UpdateDetailText.Text = LocalizationService.Translate("OddSnap will close, update, and reopen automatically.");
        SetLoadingTextShimmer(UpdateStatusText, true, isTitle: true);

        try
        {
            var manager = CreateVelopackUpdateManager();
            var update = await WaitForUpdateOperationAsync(
                manager.CheckForUpdatesAsync(),
                TimeSpan.FromSeconds(VelopackUpdateCheckTimeoutSeconds),
                LocalizationService.Format("Automatic update check timed out after {0} seconds.", VelopackUpdateCheckTimeoutSeconds));
            if (_isClosed)
                return;

            if (update is null)
            {
                ShowCurrentBuild(UpdateState.UpToDate);
                DownloadUpdateButton.Visibility = Visibility.Collapsed;
                CheckUpdatesButton.Visibility = Visibility.Visible;
                return;
            }

            UpdateStatusText.Text = LocalizationService.Translate("Downloading update...");
            SetLoadingTextShimmer(UpdateStatusText, true, isTitle: true);
            // Cancel only when the download stalls, not after a fixed total time:
            // a full package on a slow connection can legitimately take minutes.
            using var downloadTimeout = new CancellationTokenSource(TimeSpan.FromSeconds(VelopackUpdateStallTimeoutSeconds));
            _updateDownloadCancelled = false;
            _updateDownload = downloadTimeout;
            UpdateProgressBar.Value = 0;
            UpdateProgressBar.Visibility = Visibility.Visible;
            DownloadUpdateButton.Content = LocalizationService.Translate("Cancel");
            DownloadUpdateButton.IsEnabled = true;
            await manager.DownloadUpdatesAsync(update, progress =>
            {
                try { downloadTimeout.CancelAfter(TimeSpan.FromSeconds(VelopackUpdateStallTimeoutSeconds)); }
                catch (ObjectDisposedException) { }

                if (_isClosed)
                    return;

                _ = TryPostToSettingsDispatcher(() =>
                {
                    if (_isClosed || _updateDownload is null)
                        return;

                    UpdateProgressBar.Value = progress;
                    UpdateStatusText.Text = string.Format(LocalizationService.Translate("Downloading update... {0}%"), progress);
                    UpdateDetailText.Text = LocalizationService.Translate("Keep OddSnap open until the download finishes.");
                }, diagnosticKey: "settings.update-download-progress");
            }, downloadTimeout.Token);
            _updateDownload = null;
            DownloadUpdateButton.IsEnabled = false;
            downloadTimeout.Token.ThrowIfCancellationRequested();
            if (_isClosed)
                return;

            if (Application.Current is App app && !await app.PrepareToLeaveAsync())
            {
                ShowCurrentBuild(UpdateState.Available);
                DownloadUpdateButton.Content = LocalizationService.Translate("Update");
                return;
            }

            ToastWindow.Show("Updating OddSnap", "OddSnap will close, update, and reopen.");
            manager.ApplyUpdatesAndRestart(update);
        }
        catch (OperationCanceledException) when (_updateDownloadCancelled)
        {
            if (_isClosed)
                return;

            ShowCurrentBuild(UpdateState.Available);
            DownloadUpdateButton.Content = LocalizationService.Translate("Update");
        }
        catch (OperationCanceledException ex) when (!_isClosed)
        {
            UpdateStatusText.Text = LocalizationService.Translate("Update timed out");
            SetLoadingTextShimmer(UpdateStatusText, false, isTitle: true);
            ToastWindow.ShowError(
                LocalizationService.Translate("Update timed out"),
                string.Format(LocalizationService.Translate("The update download stopped making progress for {0} seconds. OddSnap will open the latest setup download so you can install it manually."), VelopackUpdateStallTimeoutSeconds) + "\n" + ex.Message);
            var opened = OpenExternalUrl(latestUpdate.DownloadUrl);
            UpdateDetailText.Text = opened
                ? LocalizationService.Translate("Opened the latest setup download so you can install it manually.")
                : LocalizationService.Translate("Automatic update timed out and Windows did not open the fallback download.");
        }
        catch (Exception ex)
        {
            if (_isClosed)
                return;

            UpdateStatusText.Text = LocalizationService.Translate("Update failed");
            SetLoadingTextShimmer(UpdateStatusText, false, isTitle: true);
            ToastWindow.ShowError(
                LocalizationService.Translate("Update failed"),
                LocalizationService.Translate("OddSnap could not install the update automatically. OddSnap will try to open the latest setup download.") + "\n" + ex.Message);
            var opened = OpenExternalUrl(latestUpdate.DownloadUrl);
            UpdateDetailText.Text = opened
                ? LocalizationService.Translate("Opened the latest setup download so you can install it manually.")
                : LocalizationService.Translate("Automatic update failed and Windows did not open the fallback download.");
        }
        finally
        {
            _updateDownload = null;
            UpdateProgressBar.Visibility = Visibility.Collapsed;
            _updateCheckInFlight = false;
            if (!_isClosed)
            {
                CheckUpdatesButton.IsEnabled = true;
                if (!_updateActionInProgress)
                    DownloadUpdateButton.IsEnabled = true;
                CheckUpdatesButton.Content = LocalizationService.Translate("Check now");
            }
        }
    }

    private static async Task<T> WaitForUpdateOperationAsync<T>(Task<T> operation, TimeSpan timeout, string timeoutMessage)
    {
        using var timeoutCts = new CancellationTokenSource();
        var timeoutTask = Task.Delay(timeout, timeoutCts.Token);
        var completed = await Task.WhenAny(operation, timeoutTask);
        if (completed == operation)
        {
            timeoutCts.Cancel();
            return await operation;
        }

        _ = operation.ContinueWith(
            task =>
            {
                if (task.Exception is not null)
                    AppDiagnostics.LogWarning("settings.update.late-fault", task.Exception.GetBaseException().Message, task.Exception.GetBaseException());
            },
            TaskContinuationOptions.OnlyOnFaulted | TaskContinuationOptions.ExecuteSynchronously);

        throw new TimeoutException(timeoutMessage);
    }

    private void ResetUpdateActionGuardAfterCooldown()
    {
        RunAfterSettingsCooldown(UpdateActionCooldownMs, () =>
        {
            _updateActionInProgress = false;
            if (!_updateCheckInFlight)
                DownloadUpdateButton.IsEnabled = true;
        }, "settings.update-cooldown");
    }
#endif

    private static bool CanInstallUpdate()
    {
        return !InstallService.LooksLikeBuildOutputPath(InstallService.GetRunningAppDirectory());
    }

#if !STORE
    private static UpdateManager CreateVelopackUpdateManager()
    {
        return new UpdateManager(new SimpleWebSource(UpdateService.LatestFilesUrl), new UpdateOptions
        {
            ExplicitChannel = UpdateService.GetRuntimeChannel()
        });
    }
#endif
}
