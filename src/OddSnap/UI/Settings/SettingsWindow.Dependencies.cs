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

    private sealed record DependencyRow(string Name, Border Card, TextBlock Title, TextBlock Detail, System.Windows.Controls.ProgressBar Bar, Hyperlink Link, string LinkText, Button Button)
    {
        public Action? Clicked { get; set; }
    }

    private DependencyRow? _ffmpegRow, _pythonRow, _stickersRow, _translationRow, _captionsRow;
    private readonly Dictionary<string, string> _dependencyUpdates = new(StringComparer.OrdinalIgnoreCase);
    private bool _dependencyUpdatesChecked;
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
        {
            row.Title.Text = LocalizationService.Translate(row.Name);
            var linkText = LocalizationService.Translate(row.LinkText);
            ((Run)row.Link.Inlines.FirstInline).Text = linkText;
            System.Windows.Automation.AutomationProperties.SetName(row.Link, $"{linkText}: {row.Title.Text}");
        }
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
        // Quiet, because the button next to it is what most people need.
        var link = new Hyperlink(new Run()) { Style = (Style)FindResource("QuietLink") };
        link.RequestNavigate += Hyperlink_Navigate;
        var linkBlock = new TextBlock(link) { FontSize = 12, VerticalAlignment = VerticalAlignment.Center };
        Grid.SetColumn(text, 1);
        Grid.SetColumn(linkBlock, 2);
        Grid.SetColumn(button, 3);

        var grid = new Grid { Style = (Style)FindResource("SettingRow") };
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        grid.ColumnDefinitions.Add(new ColumnDefinition());
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        grid.Children.Add(icon);
        grid.Children.Add(text);
        grid.Children.Add(linkBlock);
        grid.Children.Add(button);

        var row = new DependencyRow(name, new Border { Style = (Style)FindResource("SettingCard"), Child = grid }, title, detail, bar, link, linkText, button);
        button.Click += (_, _) => row.Clicked?.Invoke();
        SetDownloadPage(row, page);
        DependenciesList.Children.Add(row.Card);
        return row;
    }

    /// <summary>Where to get it without OddSnap, or read about it when OddSnap needs its own copy.</summary>
    private static void SetDownloadPage(DependencyRow row, string page)
    {
        row.Link.NavigateUri = new Uri(page);
        row.Link.ToolTip = page;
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
        try
        {
            ShowStickerDependency();
            ShowCaptionDependency();
            // Looking for a translator can take a while, and nothing else needs it.
            _ = ShowTranslationDependencyAsync();

            using var timeout = new CancellationTokenSource(DependencyCheckTimeout);
            var ffmpegTask = Task.Run(() => DependencyService.GetFfmpegAsync(timeout.Token));
            var pythonTask = Task.Run(() => DependencyService.GetPythonAsync(timeout.Token));
            var (ffmpeg, python) = (await ffmpegTask, await pythonTask);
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

            foreach (var row in new[] { _ffmpegRow!, _pythonRow! }.Where(row => row.Detail.Text == LocalizationService.Translate("Checking...")))
                ShowDependency(row, LocalizationService.Translate("Update check failed"));
        }
    }

    private void ShowFfmpegDependency(InstalledDependency? ffmpeg)
    {
        if (FfmpegInstaller.IsInstalling)
            ShowProgress(_ffmpegRow!, PythonInstaller.Describe(FfmpegInstaller.Progress), FfmpegInstaller.Progress.Downloaded, FfmpegInstaller.CanCancel ? FfmpegInstaller.Cancel : null);
        else if (ffmpeg is null)
            ShowDependency(_ffmpegRow!, LocalizationService.Translate("Needed to record MP4, WebM and MKV."), "Install", () => _ = FfmpegInstaller.InstallAsync());
        else
            ShowInstalled(_ffmpegRow!, ffmpeg, id => _ = FfmpegInstaller.UpdateAsync(id));
    }

    private void ShowPythonDependency(InstalledDependency? python)
    {
        // The store has a page for each version.
        SetDownloadPage(_pythonRow!, python is { FromStore: true } && python.Version.StartsWith("3.13.", StringComparison.Ordinal) ? StorePython313Page : PythonPage);
        if (IsRunning(PythonJobKey, out var job))
            ShowRunning(_pythonRow!, PythonJobKey, job);
        else if (python is null)
            ShowDependency(_pythonRow!, LocalizationService.Translate("Needed for stickers and offline translation."), "Install", () => StartPythonJob(null));
        else
            ShowInstalled(_pythonRow!, python, StartPythonJob);
    }

    private void ShowInstalled(DependencyRow row, InstalledDependency installed, Action<string> update)
    {
        if (installed.PackageId is { } id && _dependencyUpdates.TryGetValue(id, out var available))
        {
            ShowDependency(row, string.Format(LocalizationService.Translate("Version {0}. {1} is available."), installed.Version, available), "Update", () => update(id));
            return;
        }

        var text = installed switch
        {
            { FromStore: true } => "Version {0}. Updates come from the Microsoft Store.",
            { PackageId: null } => "Version {0}. Updates come from the app that installed it.",
            _ => "Version {0}"
        };
        ShowDependency(row, string.Format(LocalizationService.Translate(text), installed.Version));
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
            ShowDependency(_stickersRow!, LocalizationService.Translate("Not installed"), "Install", () => StickerDownloadRembgBtn_Click(this, new RoutedEventArgs()));
    }

    private async Task ShowTranslationDependencyAsync()
    {
        var model = (TranslationModel)_settingsService.Settings.TranslationModel;
        // Google translates online, there is nothing to install.
        _translationRow!.Card.Visibility = model == TranslationModel.Google ? Visibility.Collapsed : Visibility.Visible;
        if (model == TranslationModel.Google)
            return;

        bool argos = model == TranslationModel.Argos;
        SetDownloadPage(_translationRow, argos ? "https://github.com/argosopentech/argos-translate" : "https://github.com/OpenNMT/CTranslate2");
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
            ShowDependency(_translationRow, LocalizationService.Translate("Not installed"), "Install", () =>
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
            ShowDependency(_captionsRow!, LocalizationService.Translate("Installed"));
        else
            ShowDependency(_captionsRow!, LocalizationService.Translate("Not installed"), "Install", () => _ = InstallCaptionsAsync(model));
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

    private static void ShowComesWithOddSnap(DependencyRow row, string version)
        => ShowDependency(row, string.Format(LocalizationService.Translate("Version {0}. Updates come with OddSnap."), version));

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
