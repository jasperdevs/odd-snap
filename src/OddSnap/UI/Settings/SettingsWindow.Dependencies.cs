using System.Windows;
using System.Windows.Controls;
using System.Windows.Documents;
using OddSnap.AppModel.Jobs;
using OddSnap.Models;
using OddSnap.Services;
using Button = System.Windows.Controls.Button;

namespace OddSnap.UI;

/// <summary>About: everything OddSnap can use but does not come with, its version, and a button to install or update it.</summary>
public partial class SettingsWindow
{
    private const string PythonJobKey = "runtime:python";
    private const string PythonPage = "https://www.python.org/downloads/windows/";
    private const string StorePython313Page = "https://apps.microsoft.com/detail/9pnrbtzxmb4z";
    private static readonly TimeSpan DependencyCheckTimeout = TimeSpan.FromSeconds(60);

    private sealed record DependencyRow(string Name, Border Card, TextBlock Title, TextBlock Detail, System.Windows.Controls.ProgressBar Bar, string LinkText, Button Button)
    {
        /// <summary>Where to get it without OddSnap, or read about it when OddSnap needs its own copy.</summary>
        public required string Page { get; set; }
        public Action? Clicked { get; set; }
    }

    private DependencyRow? _ffmpegRow, _pythonRow, _stickersRow, _translationRow, _captionsRow;
    private readonly Dictionary<string, string> _dependencyUpdates = new(StringComparer.OrdinalIgnoreCase);
    private bool _dependencyUpdatesChecked;
    private bool _checkingDependencies;
    private int _dependencyRefresh;
    private bool _updatingPython;

    private void EnsureDependencyRows()
    {
        if (_ffmpegRow is null)
        {
            _ffmpegRow = AddDependencyRow("FFmpeg", "\uE714", "https://ffmpeg.org/download.html");
            _pythonRow = AddDependencyRow("Python", "\uE943", PythonPage);
            _stickersRow = AddDependencyRow("Stickers", "\uE76E", "https://github.com/danielgatis/rembg", "Website");
            _translationRow = AddDependencyRow("Translation", "\uF2B7", "https://github.com/OpenNMT/CTranslate2", "Website");
            _captionsRow = AddDependencyRow("Captions", "\uE7F0", "https://huggingface.co/ggerganov/whisper.cpp/tree/main", "Website");
            InvalidateSearchIndex();
        }

        // Again for a new language.
        foreach (var row in new[] { _ffmpegRow, _pythonRow!, _stickersRow!, _translationRow!, _captionsRow! })
            row.Title.Text = LocalizationService.Translate(row.Name);
    }

    private void LoadDependencies()
    {
        EnsureDependencyRows();
        _ = RefreshDependenciesAsync(checkForUpdates: !_dependencyUpdatesChecked);
    }

    private DependencyRow AddDependencyRow(string name, string glyph, string page, string linkText = "Manual download")
    {
        var icon = new Border { Style = (Style)FindResource("SettingIconFrame"), Child = new TextBlock { Text = glyph, Style = (Style)FindResource("SettingIconGlyph") } };
        var detail = new TextBlock { Text = LocalizationService.Translate("Checking..."), Style = (Style)FindResource("SettingDescription"), TextWrapping = TextWrapping.Wrap };
        var text = new StackPanel { VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(0, 0, 16, 0) };
        var title = new TextBlock { Style = (Style)FindResource("SettingTitle") };
        text.Children.Add(title);
        text.Children.Add(detail);
        var bar = new System.Windows.Controls.ProgressBar { Height = 3, Margin = new Thickness(0, 6, 0, 0), Maximum = 1, Visibility = Visibility.Collapsed };
        text.Children.Add(bar);
        var button = new Button { VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(12, 0, 0, 0), Visibility = Visibility.Collapsed };
        Grid.SetColumn(text, 1);
        Grid.SetColumn(button, 2);

        var grid = new Grid { Style = (Style)FindResource("SettingRow") };
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        grid.ColumnDefinitions.Add(new ColumnDefinition());
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        grid.Children.Add(icon);
        grid.Children.Add(text);
        grid.Children.Add(button);

        var row = new DependencyRow(name, new Border { Style = (Style)FindResource("SettingCard"), Child = grid }, title, detail, bar, linkText, button) { Page = page };
        button.Click += (_, _) => row.Clicked?.Invoke();
        DependenciesList.Children.Add(row.Card);
        return row;
    }

    /// <summary>Shows a sentence in which one part, like the version, is a link.</summary>
    /// <param name="format">{0} is where the link goes.</param>
    private void SetTextWithLink(TextBlock target, string format, string linkText, string page, string meaning)
    {
        int at = format.IndexOf("{0}", StringComparison.Ordinal);
        var link = new Hyperlink(new Run(linkText)) { NavigateUri = new Uri(page), ToolTip = $"{meaning}\n{page}", Style = (Style)FindResource("QuietLink") };
        link.RequestNavigate += Hyperlink_Navigate;
        System.Windows.Automation.AutomationProperties.SetName(link, $"{meaning}: {linkText}");
        target.Inlines.Clear();
        target.Inlines.Add(new Run(format[..at]));
        target.Inlines.Add(link);
        target.Inlines.Add(new Run(format[(at + 3)..]));
    }

    /// <summary>Shows a version that links to where it comes from, and a button that is always there.</summary>
    /// <param name="format">{0} is the version.</param>
    private void ShowVersion(DependencyRow row, string format, string version, string action, Action? clicked)
    {
        ShowDependency(row, "", action, clicked);
        SetTextWithLink(row.Detail, format, version, row.Page, LocalizationService.Translate(row.LinkText));
    }

    /// <summary>There is no version to link, so the link follows what it is for.</summary>
    private void ShowMissing(DependencyRow row, string detail, Action install)
    {
        ShowDependency(row, "", "Install", install);
        var linkText = LocalizationService.Translate(row.LinkText);
        SetTextWithLink(row.Detail, $"{LocalizationService.Translate(detail).TrimEnd('.', '。', '।')} · {{0}}", linkText, row.Page, linkText);
    }

    /// <param name="action">What the button says, or null for no button.</param>
    private static void ShowDependency(DependencyRow row, string detail, string? action = null, Action? clicked = null)
    {
        row.Detail.Text = detail;
        row.Bar.Visibility = Visibility.Collapsed;
        row.Bar.IsIndeterminate = false;
        row.Clicked = clicked;
        row.Button.Visibility = action is null ? Visibility.Collapsed : Visibility.Visible;
        row.Button.IsEnabled = clicked is not null;
        if (action is null)
            return;

        row.Button.Content = LocalizationService.Translate(action);
        System.Windows.Automation.AutomationProperties.SetName(row.Button, $"{row.Button.Content}: {row.Title.Text}");
    }

    /// <param name="done">From 0 to 1, or null when that is not known.</param>
    private static void ShowProgress(DependencyRow row, string detail, double? done, Action? cancel)
    {
        ShowDependency(row, detail, "Cancel", cancel);
        row.Bar.Visibility = Visibility.Visible;
        row.Bar.IsIndeterminate = done is null;
        row.Bar.Value = done ?? 0;
    }

    private void FfmpegInstaller_ProgressChanged()
        => _ = TryPostToSettingsDispatcher(() =>
        {
            if (!FfmpegInstaller.IsInstalling)
                return;

            FfmpegStatusText.Text = PythonInstaller.Describe(FfmpegInstaller.Progress);
            if (_ffmpegRow is not null)
                ShowFfmpegDependency(null);
        }, System.Windows.Threading.DispatcherPriority.Background, "settings.ffmpeg-progress");

    private void RefreshDependenciesIfShown(bool checkForUpdates = false)
    {
        if (checkForUpdates)
            _dependencyUpdatesChecked = false;
        if (!_isClosed && AboutTab.IsChecked == true)
            LoadDependencies();
    }

    private void DependencyJobChanged(string key)
    {
        if (_isClosed || _ffmpegRow is null || AboutTab.IsChecked != true)
            return;

        // Every step of an install ends up here. Only look everything up again when it is done.
        if (!IsRunning(key, out var job))
            RefreshDependenciesIfShown(checkForUpdates: key == PythonJobKey);
        else if (key == PythonJobKey)
            ShowRunning(_pythonRow!, key, job);
        else if (key is ArgosTranslationJobKey or OpenSourceLocalTranslationJobKey)
            _ = ShowTranslationDependencyAsync();
        else
            ShowStickerDependency();
    }

    private async Task RefreshDependenciesAsync(bool checkForUpdates)
    {
        int refresh = ++_dependencyRefresh;
        bool Outdated() => _isClosed || refresh != _dependencyRefresh;
        InstalledDependency? ffmpeg = null, python = null;
        bool lookedUp = false;
        _checkingDependencies = checkForUpdates;
        try
        {
            ShowStickerDependency();
            ShowCaptionDependency();
            // Looking for a translator can take a while, and nothing else needs it.
            _ = ShowTranslationDependencyAsync();

            using var timeout = new CancellationTokenSource(DependencyCheckTimeout);
            var ffmpegTask = Task.Run(() => DependencyService.GetFfmpegAsync(timeout.Token));
            var pythonTask = Task.Run(() => DependencyService.GetPythonAsync(timeout.Token));
            (ffmpeg, python) = (await ffmpegTask, await pythonTask);
            lookedUp = true;
            if (Outdated())
                return;

            ShowFfmpegDependency(ffmpeg);
            ShowPythonDependency(python);
            if (!checkForUpdates)
                return;

            var found = new Dictionary<string, string>();
            foreach (var id in new[] { ffmpeg?.PackageId, python?.PackageId }.OfType<string>())
            {
                if (await Task.Run(() => WingetPackages.FindUpdateAsync(id, timeout.Token)) is { } version)
                    found[id] = version;
            }

            if (Outdated())
                return;

            _checkingDependencies = false;
            _dependencyUpdatesChecked = true;
            _dependencyUpdates.Clear();
            foreach (var (id, version) in found)
                _dependencyUpdates[id] = version;
            ShowFfmpegDependency(ffmpeg);
            ShowPythonDependency(python);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("settings.dependencies", ex.Message, ex);
            if (Outdated())
                return;

            _checkingDependencies = false;
            if (lookedUp)
            {
                ShowFfmpegDependency(ffmpeg);
                ShowPythonDependency(python);
                return;
            }

            foreach (var row in new[] { _ffmpegRow!, _pythonRow! })
                ShowDependency(row, LocalizationService.Translate("Update check failed"), "Check now", CheckDependencies);
        }
    }

    private void CheckDependencies() => RefreshDependenciesIfShown(checkForUpdates: true);

    private void ShowFfmpegDependency(InstalledDependency? ffmpeg)
    {
        if (FfmpegInstaller.IsInstalling)
            ShowProgress(_ffmpegRow!, PythonInstaller.Describe(FfmpegInstaller.Progress), FfmpegInstaller.Progress.Downloaded, FfmpegInstaller.CanCancel ? FfmpegInstaller.Cancel : null);
        else if (ffmpeg is null)
            ShowMissing(_ffmpegRow!, "Needed to record MP4, WebM and MKV.", () => _ = FfmpegInstaller.InstallAsync());
        else
            ShowInstalled(_ffmpegRow!, ffmpeg, id => _ = FfmpegInstaller.UpdateAsync(id));
    }

    private void ShowPythonDependency(InstalledDependency? python)
    {
        // The store has a page for each version.
        _pythonRow!.Page = python is { FromStore: true } && python.Version.StartsWith("3.13.", StringComparison.Ordinal) ? StorePython313Page : PythonPage;
        if (IsRunning(PythonJobKey, out var job))
            ShowRunning(_pythonRow!, PythonJobKey, job);
        else if (python is null)
            ShowMissing(_pythonRow!, "Needed for stickers and offline translation.", () => StartPythonJob(null));
        else
            ShowInstalled(_pythonRow!, python, StartPythonJob);
    }

    private void ShowInstalled(DependencyRow row, InstalledDependency installed, Action<string> update)
    {
        if (installed.PackageId is { } id && _dependencyUpdates.TryGetValue(id, out var available))
        {
            ShowVersion(row, LocalizationService.Translate("Version {0}. {1} is available.").Replace("{1}", available), installed.Version, "Update", () => update(id));
            return;
        }

        if (installed.FromStore)
        {
            // Only the store knows, and it has a page for exactly this.
            ShowVersion(row, LocalizationService.Translate("Version {0}. Updates come from the Microsoft Store."), installed.Version, "Check now", OpenStoreUpdates);
            return;
        }

        if (installed.PackageId is null)
        {
            ShowVersion(row, LocalizationService.Translate("Version {0}. Updates come from the app that installed it."), installed.Version, "Check now", () => OpenSupportUrl(row.Page));
            return;
        }

        var format = LocalizationService.Translate("Version {0}");
        if (_checkingDependencies)
            ShowVersion(row, format, installed.Version, "Checking...", null);
        else
            ShowVersion(row, _dependencyUpdatesChecked ? $"{format} · {LocalizationService.Translate("You're up to date")}" : format, installed.Version, "Check now", CheckDependencies);
    }

    private static void OpenStoreUpdates()
    {
        try
        {
            using var store = System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo("ms-windows-store://downloadsandupdates") { UseShellExecute = true });
        }
        catch (System.ComponentModel.Win32Exception ex)
        {
            ToastWindow.ShowError("Open failed", ex.Message);
        }
    }

    /// <param name="update">The package to update, or null to install Python.</param>
    private void StartPythonJob(string? update)
    {
        BackgroundRuntimeJobService.Start(
            new BackgroundRuntimeJobOptions(
                PythonJobKey,
                "Python",
                update is null ? "Installing Python..." : "Updating Python...",
                "Python is ready",
                update is null ? "You can install stickers and offline translation now." : "It is up to date.",
                update is null ? "Python was not installed" : "Python was not updated")
            { CanCancel = true },
            (progress, cancellationToken) => update is null
                ? PythonInstaller.EnsureInstalledAsync(cancellationToken, progress)
                : PythonInstaller.UpdateAsync(update, cancellationToken, progress));
        _updatingPython = update is not null;
    }

    private void ShowStickerDependency()
    {
        // The other ways to make stickers are online.
        bool local = ActiveStickerSettings.Provider == StickerProvider.LocalCpu;
        _stickersRow!.Card.Visibility = local ? Visibility.Visible : Visibility.Collapsed;
        if (!local)
            return;

        var provider = (StickerExecutionProvider)StickerLocalExecutionCombo.SelectedIndex;
        var engine = GetSelectedLocalStickerEngine();
        foreach (var key in new[] { GetStickerRuntimeJobKey(provider), GetStickerModelJobKey(engine) })
        {
            if (IsRunning(key, out var job))
            {
                ShowRunning(_stickersRow!, key, job);
                return;
            }
        }

        if (LocalStickerEngineService.IsModelDownloaded(engine) && RembgRuntimeService.TryGetCachedStatus(provider, out var ready, out _) && ready)
            ShowComesWithOddSnap(_stickersRow!, RembgRuntimeService.Version);
        else
            ShowMissing(_stickersRow!, "Not installed", () => StickerDownloadRembgBtn_Click(this, new RoutedEventArgs()));
    }

    private async Task ShowTranslationDependencyAsync()
    {
        var model = (TranslationModel)_settingsService.Settings.TranslationModel;
        // Google translates online, there is nothing to install.
        _translationRow!.Card.Visibility = model == TranslationModel.Google ? Visibility.Collapsed : Visibility.Visible;
        if (model == TranslationModel.Google)
            return;

        bool argos = model == TranslationModel.Argos;
        _translationRow.Page = argos ? "https://github.com/argosopentech/argos-translate" : "https://github.com/OpenNMT/CTranslate2";
        var key = argos ? ArgosTranslationJobKey : OpenSourceLocalTranslationJobKey;
        if (IsRunning(key, out var job))
        {
            ShowRunning(_translationRow, key, job);
            return;
        }

        // These report their own problems.
        await (argos ? RefreshArgosTranslationRuntimeStatusAsync() : RefreshOpenSourceTranslationRuntimeStatusAsync());
        if (_isClosed || IsRunning(key, out _))
            return;

        if (argos ? _argosInstalled : _openSourceLocalInstalled)
            ShowComesWithOddSnap(_translationRow, argos ? TranslationService.ArgosVersion : OpenSourceTranslationRuntimeService.Version);
        else
            ShowMissing(_translationRow, "Not installed", () =>
            {
                if (argos)
                    ArgosInstallBtn_Click(this, new RoutedEventArgs());
                else
                    OpenSourceLocalInstallBtn_Click(this, new RoutedEventArgs());
            });
    }

    private void ShowCaptionDependency()
    {
        var model = _settingsService.Settings.CaptionModel;
        if (_downloadingCaptionModel)
            ShowProgress(_captionsRow!, PythonInstaller.Describe(new InstallProgress(_captionModelProgress, Replacing: false)), _captionModelProgress, () => _captionModelDownload?.Cancel());
        else if (CaptionService.IsReady(model))
            ShowVersion(_captionsRow!, "{0}", LocalizationService.Translate("Installed"), "Check now", CheckEverything);
        else
            ShowMissing(_captionsRow!, "Not installed", () => _ = InstallCaptionsAsync(model));
    }

    private async Task InstallCaptionsAsync(CaptionModel model)
    {
        var download = DownloadCaptionModelAsync(evenWhenOff: true);
        var cancellation = _captionModelDownload?.Token ?? default;
        ShowCaptionDependency();
        await download;
        if (_isClosed)
            return;

        ShowCaptionDependency();
        if (!CaptionService.IsReady(model) && !cancellation.IsCancellationRequested)
            ToastWindow.ShowError("Captions were not installed", "Check your connection and try again.");
    }

    private void ShowComesWithOddSnap(DependencyRow row, string version)
        => ShowVersion(row, LocalizationService.Translate("Version {0}. Updates come with OddSnap."), version, "Check now", CheckEverything);

    /// <summary>What comes with OddSnap is new when OddSnap is.</summary>
    private void CheckEverything() => CheckUpdatesButton_Click(this, new RoutedEventArgs());

    private static bool IsRunning(string key, out AppJobSnapshot job)
        => BackgroundRuntimeJobService.TryGetSnapshot(key, out job) && job.IsRunning;

    private void ShowRunning(DependencyRow row, string key, AppJobSnapshot job)
    {
        var python = key == PythonJobKey ? PythonInstaller.Progress : default;
        // Stopping an update while the old version is being replaced could leave none at all.
        bool canCancel = BackgroundRuntimeJobService.CanCancel(key) && !(_updatingPython && python.Replacing);
        ShowProgress(row, job.Status, python.Downloaded, canCancel ? () => BackgroundRuntimeJobService.Cancel(key) : null);
    }
}
