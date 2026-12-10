using System.Windows;
using System.Windows.Controls;
using OddSnap.AppModel.Jobs;
using OddSnap.Helpers;
using OddSnap.Models;
using OddSnap.Services;

namespace OddSnap.UI;

public partial class SettingsWindow
{
    private UploadSettings ActiveUploadSettings => _settingsService.Settings.ImageUploadSettings;
    private StickerSettings ActiveStickerSettings => _settingsService.Settings.StickerUploadSettings;

    private void LoadUploadSettingsIntoUi(UploadSettings s)
    {
        EnsureProviderComboIcons();
        RebuildAiRedirectPanelUploadDestItems();
        SelectAiRedirectPanelProviderByValue((int)s.AiChatProvider);
        SelectAiRedirectPanelUploadDestByValue((int)UploadService.NormalizeAiChatUploadDestination(s.AiChatUploadDestination));
        AiRedirectLensUploadSyncCheck.IsChecked = s.AiChatUploadDestinationSynced;
        AiRedirectPanelHotkeyBox.Text = HotkeyFormatter.Format(_settingsService.Settings.AiRedirectHotkeyModifiers, _settingsService.Settings.AiRedirectHotkeyKey);
        ImgurClientIdBox.Text = s.ImgurClientId;
        ImgurTokenBox.Password = s.ImgurAccessToken ?? "";
        ImgBBKeyBox.Password = s.ImgBBApiKey ?? "";
        ImgPileTokenBox.Password = s.ImgPileApiToken ?? "";
        GyazoTokenBox.Password = s.GyazoAccessToken ?? "";
        DropboxTokenBox.Password = s.DropboxAccessToken ?? "";
        DropboxPathBox.Text = s.DropboxPathPrefix;
        GoogleDriveTokenBox.Password = s.GoogleDriveAccessToken ?? "";
        GoogleDriveFolderBox.Text = s.GoogleDriveFolderId;
        OneDriveTokenBox.Password = s.OneDriveAccessToken ?? "";
        OneDriveFolderBox.Text = s.OneDriveFolder;
        AzureBlobSasBox.Password = s.AzureBlobSasUrl ?? "";
        GitHubTokenBox.Password = s.GitHubToken ?? "";
        GitHubRepoBox.Text = s.GitHubRepo;
        GitHubBranchBox.Text = s.GitHubBranch;
        ImmichUrlBox.Text = s.ImmichBaseUrl;
        ImmichApiKeyBox.Password = s.ImmichApiKey ?? "";
        FtpUrlBox.Text = s.FtpUrl;
        FtpUsernameBox.Text = s.FtpUsername;
        FtpPasswordBox.Password = s.FtpPassword ?? "";
        FtpPublicUrlBox.Text = s.FtpPublicUrl;
        SftpHostBox.Text = s.SftpHost;
        SftpPortBox.Text = s.SftpPort.ToString();
        SftpUsernameBox.Text = s.SftpUsername;
        SftpPasswordBox.Password = s.SftpPassword ?? "";
        SftpRemotePathBox.Text = s.SftpRemotePath;
        SftpPublicUrlBox.Text = s.SftpPublicUrl;
        SftpHostKeyFingerprintBox.Text = s.SftpHostKeyFingerprint;
        WebDavUrlBox.Text = s.WebDavUrl;
        WebDavUsernameBox.Text = s.WebDavUsername;
        WebDavPasswordBox.Password = s.WebDavPassword ?? "";
        WebDavPublicUrlBox.Text = s.WebDavPublicUrl;
        S3EndpointBox.Text = s.S3Endpoint;
        S3BucketBox.Text = s.S3Bucket;
        S3RegionBox.Text = s.S3Region;
        S3AccessKeyBox.Text = s.S3AccessKey;
        S3SecretKeyBox.Password = s.S3SecretKey ?? "";
        S3PublicUrlBox.Text = s.S3PublicUrl;
        CustomUrlBox.Text = s.CustomUploadUrl;
        CustomFieldBox.Text = s.CustomFileFormName;
        CustomJsonPathBox.Text = s.CustomResponseUrlPath;
        CustomHeadersBox.Text = s.CustomHeaders;
    }

    private void LoadStickerSettingsIntoUi(StickerSettings s)
    {
        StickerProviderCombo.SelectedIndex = (int)s.Provider;
        StickerLocalExecutionCombo.SelectedIndex = (int)s.LocalExecutionProvider;
        SelectStickerEngine(StickerLocalCpuEngineCombo, s.LocalCpuEngine);
        SelectStickerEngine(StickerLocalGpuEngineCombo, s.LocalGpuEngine);
        StickerRemoveBgKeyBox.Password = s.RemoveBgApiKey ?? "";
        StickerPhotoroomKeyBox.Password = s.PhotoroomApiKey ?? "";
        StickerShadowCheck.IsChecked = s.AddShadow;
        StickerStrokeCheck.IsChecked = s.AddStroke;
        UpdateStickerProviderVisibility();
        UpdateStickerExecutionUi();
        UpdateLocalEngineUi();
    }

    internal void OpenUploads(bool stickers)
    {
        if (stickers)
        {
            StickersTab.IsChecked = true;
            StickerSettingsPanel.ScrollToTop();
            return;
        }

        UploadsTab.IsChecked = true;
        UploadsPanel.ScrollToTop();
    }

    // Most people want one of these; the rest is behind "Show more services".
    private static readonly HashSet<UploadDestination> CommonUploadDestinations =
    [
        UploadDestination.None, UploadDestination.TempHosts, UploadDestination.Imgur, UploadDestination.ImgBB,
        UploadDestination.Dropbox, UploadDestination.GoogleDrive, UploadDestination.OneDrive
    ];

    private bool _showAllUploadDestinations;

    private void UpdateUploadDestinationList()
    {
        bool showAll = _showAllUploadDestinations || !CommonUploadDestinations.Contains(_settingsService.Settings.ImageUploadDestination);
        foreach (var item in UploadDestCombo.Items.OfType<ComboBoxItem>())
        {
            bool visible = int.TryParse(item.Tag as string, out var value)
                ? showAll || CommonUploadDestinations.Contains((UploadDestination)value)
                : !showAll;
            item.Visibility = visible ? Visibility.Visible : Visibility.Collapsed;
        }
    }

    /// <summary>"Show more services" was chosen: list everything and keep the current service.</summary>
    private void ShowAllUploadDestinations()
    {
        _showAllUploadDestinations = true;
        UpdateUploadDestinationList();
        _suppressUploadDestChange = true;
        try
        {
            SelectUploadDestByTag((int)_settingsService.Settings.ImageUploadDestination);
        }
        finally
        {
            _suppressUploadDestChange = false;
        }

        Dispatcher.BeginInvoke(() => UploadDestCombo.IsDropDownOpen = true, System.Windows.Threading.DispatcherPriority.Input);
    }

    private void UpdateStickerProviderVisibility()
    {
        var provider = (StickerProvider)StickerProviderCombo.SelectedIndex;
        StickerRemoveBgPanel.Visibility = provider == StickerProvider.RemoveBg ? Visibility.Visible : Visibility.Collapsed;
        StickerPhotoroomPanel.Visibility = provider == StickerProvider.Photoroom ? Visibility.Visible : Visibility.Collapsed;
        StickerLocalCpuPanel.Visibility = provider == StickerProvider.LocalCpu ? Visibility.Visible : Visibility.Collapsed;
    }

    private void UpdateLocalEngineUi()
    {
        var executionProvider = (StickerExecutionProvider)StickerLocalExecutionCombo.SelectedIndex;
        var engine = executionProvider == StickerExecutionProvider.Gpu
            ? GetSelectedStickerEngine(StickerLocalGpuEngineCombo)
            : GetSelectedStickerEngine(StickerLocalCpuEngineCombo);
        StickerInstallDriversBtn.Visibility = Visibility.Collapsed;
        if (BackgroundRuntimeJobService.TryGetSnapshot(GetStickerRuntimeJobKey(executionProvider), out var runtimeJob) && runtimeJob.IsRunning)
        {
            StickerInstallDriversBtn.IsEnabled = false;
            StickerDownloadRembgBtn.IsEnabled = false;
            StickerOpenLocalEngineRepoBtn.IsEnabled = false;
            StickerRemoveAllModelsBtn.IsEnabled = false;
            StickerLocalEngineStatusText.Text = runtimeJob.Status;
            StickerLocalEngineProgress.IsIndeterminate = true;
            SetStickerDownloadUi(true, null, runtimeJob.Status);
            ShowInstallRunning(StickerDownloadRembgBtn, GetStickerRuntimeJobKey(executionProvider), removing: false);
            SetLoadingTextShimmer(StickerLocalEngineStatusText, true);
            SetLoadingTextShimmer(StickerLocalEngineProgressText, true);
            return;
        }

        if (BackgroundRuntimeJobService.TryGetSnapshot(GetStickerModelJobKey(engine), out var modelJob) && modelJob.IsRunning)
        {
            StickerInstallDriversBtn.IsEnabled = false;
            StickerLocalEngineStatusText.Text = modelJob.Status;
            StickerLocalEngineProgress.IsIndeterminate = true;
            SetStickerDownloadUi(true, null, modelJob.Status);
            ShowInstallRunning(StickerDownloadRembgBtn, GetStickerModelJobKey(engine), removing: false);
            SetLoadingTextShimmer(StickerLocalEngineStatusText, true);
            SetLoadingTextShimmer(StickerLocalEngineProgressText, true);
            return;
        }

        StickerLocalEngineProgress.IsIndeterminate = false;
        bool downloaded = LocalStickerEngineService.IsModelDownloaded(engine);
        var hasRuntimeStatus = RembgRuntimeService.TryGetCachedStatus(executionProvider, out var runtimeReady, out _);
        var hasRuntimeFailure = BackgroundRuntimeJobService.TryGetSnapshot(GetStickerRuntimeJobKey(executionProvider), out runtimeJob) &&
                                runtimeJob is { LastSucceeded: false } &&
                                !(hasRuntimeStatus && runtimeReady);
        AppJobSnapshot? modelFailureJob = BackgroundRuntimeJobService.TryGetSnapshot(GetStickerModelJobKey(engine), out var stickerModelJob)
            ? stickerModelJob
            : null;
        var hasModelFailure = !downloaded && modelFailureJob is { LastSucceeded: false };
        var stickerFailure = RuntimeJobFailureResolver.GetFailureMessage(
            hasModelFailure ? modelFailureJob : null,
            hasRuntimeFailure ? runtimeJob : null);

        string action = !downloaded ? "Download model" : !runtimeReady ? "Set up model" : "Remove model";
        StickerLocalEngineStatusText.Text = LocalizationService.Translate(!string.IsNullOrWhiteSpace(stickerFailure)
            ? "Sticker setup failed. Try again or select Copy details."
            : !downloaded && RembgRuntimeService.RunsInside(executionProvider) ? "Download a model to create stickers."
            : !downloaded ? "Download a model to create stickers. OddSnap also installs the required runtime."
            : !runtimeReady ? "The model is downloaded. Select Set up model to finish setup."
            : "Ready to create stickers.");
        StickerInstallDriversBtn.Content = LocalizationService.Translate("Uninstall rembg");
        // Only Python can be uninstalled. Where OddSnap runs the model itself, an older Python runtime can still go.
        StickerInstallDriversBtn.Visibility = runtimeReady && RembgRuntimeService.HasInstalledRuntime(executionProvider) ? Visibility.Visible : Visibility.Collapsed;
        StickerDownloadRembgBtn.Visibility = Visibility.Visible;
        StickerOpenLocalEngineRepoBtn.Content = LocalizationService.Translate("Open engine project");
        StickerDownloadRembgBtn.Content = LocalizationService.Translate(action);
        StickerDownloadRembgBtn.ToolTip = StickerDownloadRembgBtn.Content;
        System.Windows.Automation.AutomationProperties.SetName(StickerDownloadRembgBtn, LocalizationService.Translate(action));
        StickerRemoveAllModelsBtn.Visibility = RembgRuntimeService.HasAnyCachedModels() ? Visibility.Visible : Visibility.Collapsed;
        StickerCopyErrorBtn.Visibility = string.IsNullOrWhiteSpace(stickerFailure) ? Visibility.Collapsed : Visibility.Visible;
        StickerInstallDriversBtn.IsEnabled = true;
        SetStickerDownloadUi(false, null, null);
        SetLoadingTextShimmer(StickerLocalEngineStatusText, false);
        SetLoadingTextShimmer(StickerLocalEngineProgressText, false);

        if (!IsLoaded || _suppressStickerSettingChange)
            return;

        var previousExecutionProvider = ActiveStickerSettings.LocalExecutionProvider;
        var previousEngine = ActiveStickerSettings.LocalEngine;
        var previousCpuEngine = ActiveStickerSettings.LocalCpuEngine;
        var previousGpuEngine = ActiveStickerSettings.LocalGpuEngine;

        if (previousExecutionProvider == executionProvider && previousEngine == engine &&
            (executionProvider == StickerExecutionProvider.Gpu ? previousGpuEngine : previousCpuEngine) == engine)
            return;

        try
        {
            ActiveStickerSettings.LocalExecutionProvider = executionProvider;
            ActiveStickerSettings.LocalEngine = engine;
            if (executionProvider == StickerExecutionProvider.Gpu)
                ActiveStickerSettings.LocalGpuEngine = engine;
            else
                ActiveStickerSettings.LocalCpuEngine = engine;
            _settingsService.Save();
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError("settings.sticker-local-engine", ex);
            ActiveStickerSettings.LocalExecutionProvider = previousExecutionProvider;
            ActiveStickerSettings.LocalEngine = previousEngine;
            ActiveStickerSettings.LocalCpuEngine = previousCpuEngine;
            ActiveStickerSettings.LocalGpuEngine = previousGpuEngine;
            try
            {
                _settingsService.Save();
            }
            catch (Exception rollbackEx)
            {
                AppDiagnostics.LogError("settings.sticker-local-engine-rollback", rollbackEx);
            }

            _suppressStickerSettingChange = true;
            try
            {
                StickerLocalExecutionCombo.SelectedIndex = (int)previousExecutionProvider;
                SelectStickerEngine(StickerLocalCpuEngineCombo, previousCpuEngine);
                SelectStickerEngine(StickerLocalGpuEngineCombo, previousGpuEngine);
                UpdateStickerExecutionUi();
                UpdateLocalEngineUi();
            }
            finally
            {
                _suppressStickerSettingChange = false;
            }

            SetStickerRemovalStatus("Sticker local engine change was not saved. Previous engine restored.");
            ToastWindow.ShowError(
                "Sticker engine failed",
                $"The previous sticker engine was restored. Check Settings -> Stickers and try again.\n{ex.Message}");
        }
    }

    private static LocalStickerEngine GetSelectedStickerEngine(System.Windows.Controls.ComboBox combo)
    {
        if (combo.SelectedItem is ComboBoxItem item && item.Tag is string tag && Enum.TryParse(tag, out LocalStickerEngine engine))
            return engine;

        return LocalStickerEngine.BriaRmbg;
    }

    private static void SelectStickerEngine(System.Windows.Controls.ComboBox combo, LocalStickerEngine engine)
    {
        foreach (var item in combo.Items.OfType<ComboBoxItem>())
        {
            if (item.Tag is string tag && Enum.TryParse(tag, out LocalStickerEngine itemEngine) && itemEngine == engine)
            {
                combo.SelectedItem = item;
                return;
            }
        }

        combo.SelectedIndex = 0;
    }

    private void UpdateStickerExecutionUi()
    {
        var executionProvider = (StickerExecutionProvider)StickerLocalExecutionCombo.SelectedIndex;
        StickerLocalCpuEnginePanel.Visibility = executionProvider == StickerExecutionProvider.Cpu ? Visibility.Visible : Visibility.Collapsed;
        StickerLocalGpuEnginePanel.Visibility = executionProvider == StickerExecutionProvider.Gpu ? Visibility.Visible : Visibility.Collapsed;
        StickerLocalEngineStatusText.Text = RembgRuntimeService.GetRuntimeSummary(executionProvider);

        if (!IsLoaded || _suppressStickerSettingChange)
            return;

        UpdateLocalEngineUi();
    }

    private void SetStickerDownloadUi(bool isBusy, double? percent = null, string? message = null)
    {
        StickerDownloadRembgBtn.IsEnabled = !isBusy;
        StickerOpenLocalEngineRepoBtn.IsEnabled = !isBusy;
        StickerRemoveAllModelsBtn.IsEnabled = !isBusy;
        StickerCopyErrorBtn.IsEnabled = !isBusy;

        StickerLocalEngineProgress.Visibility = isBusy || percent.HasValue ? Visibility.Visible : Visibility.Collapsed;
        StickerLocalEngineProgress.IsIndeterminate = isBusy && !percent.HasValue;
        var statusMessage = StickerLocalEngineStatusText.Text ?? string.Empty;
        var duplicateMessage = !string.IsNullOrWhiteSpace(message) &&
                               string.Equals(message.Trim(), statusMessage.Trim(), StringComparison.Ordinal);
        StickerLocalEngineProgressText.Visibility = (!duplicateMessage && !string.IsNullOrWhiteSpace(message)) || percent.HasValue ? Visibility.Visible : Visibility.Collapsed;

        if (percent.HasValue)
            StickerLocalEngineProgress.Value = Math.Clamp(percent.Value, 0, 100);
        else
            StickerLocalEngineProgress.Value = 0;

        if (!duplicateMessage && !string.IsNullOrWhiteSpace(message))
            StickerLocalEngineProgressText.Text = message;
        else if (!isBusy)
            StickerLocalEngineProgressText.Text = string.Empty;
    }

    private bool TryGetStickerJobError(StickerExecutionProvider executionProvider, LocalStickerEngine engine, out string error)
    {
        var runtimeJob = BackgroundRuntimeJobService.TryGetSnapshot(GetStickerRuntimeJobKey(executionProvider), out var runtimeSnapshot)
            ? runtimeSnapshot
            : null;
        var modelJob = BackgroundRuntimeJobService.TryGetSnapshot(GetStickerModelJobKey(engine), out var modelSnapshot)
            ? modelSnapshot
            : null;
        var downloaded = LocalStickerEngineService.IsModelDownloaded(engine);
        var runtimeReady = RembgRuntimeService.TryGetCachedStatus(executionProvider, out var ready, out _) && ready;
        error = RuntimeJobFailureResolver.GetFailureDiagnosticMessage(
            downloaded ? null : modelJob,
            runtimeReady ? null : runtimeJob) ?? string.Empty;
        return !string.IsNullOrWhiteSpace(error);
    }
}
