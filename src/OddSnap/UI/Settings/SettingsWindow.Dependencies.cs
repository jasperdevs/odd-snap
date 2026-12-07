using System.Windows;
using System.Windows.Controls;
using System.Windows.Documents;
using OddSnap.AppModel.Jobs;
using OddSnap.Models;
using OddSnap.Services;
using Button = System.Windows.Controls.Button;

namespace OddSnap.UI;

/// <summary>
/// About: the programs OddSnap uses but does not come with. What stickers, translation and captions need is on
/// their own pages, where you choose between models.
/// </summary>
public partial class SettingsWindow
{
    private const string PythonJobKey = "runtime:python";
    private const string PythonPage = "https://www.python.org/downloads/windows/";
    private const string StorePython313Page = "https://apps.microsoft.com/detail/9pnrbtzxmb4z";
    private static readonly TimeSpan DependencyCheckTimeout = TimeSpan.FromSeconds(60);

    private sealed record DependencyRow(string Name, Border Card, TextBlock Title, TextBlock Detail, System.Windows.Controls.ProgressBar Bar, Button Button)
    {
        /// <summary>Where to get it without OddSnap, or read about it when OddSnap needs its own copy.</summary>
        public required string Page { get; set; }
        public Action? Clicked { get; set; }
    }

    private DependencyRow? _ffmpegRow, _pythonRow;
    private UpdateState _ffmpegState, _pythonState;
    private bool _dependencyUpdatesChecked;
    private bool _checkingDependencies;
    private int _dependencyRefresh;

    private void EnsureDependencyRows()
    {
        if (_ffmpegRow is null)
        {
            _ffmpegRow = AddDependencyRow("FFmpeg", "\uE714", "https://ffmpeg.org/download.html");
            _pythonRow = AddDependencyRow("Python", "\uE943", PythonPage);
            InvalidateSearchIndex();
        }

        _ffmpegRow.Title.ToolTip = LocalizationService.Translate("Needed to record MP4, WebM and MKV.");
        _pythonRow!.Title.ToolTip = LocalizationService.Translate("Needed for stickers and offline translation.");

        // Again for a new language.
        foreach (var row in new[] { _ffmpegRow, _pythonRow })
            row.Title.Text = LocalizationService.Translate(row.Name);
    }

    private void LoadDependencies()
    {
        EnsureDependencyRows();
        _ = RefreshDependenciesAsync(checkForUpdates: !_dependencyUpdatesChecked);
    }

    private DependencyRow AddDependencyRow(string name, string glyph, string page)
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

        var row = new DependencyRow(name, new Border { Style = (Style)FindResource("SettingCard"), Child = grid }, title, detail, bar, button) { Page = page };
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

    /// <summary>Every row says the same: the version, which links to where it comes from, and whether that is the newest.</summary>
    private void ShowVersion(DependencyRow row, string version, UpdateState state, string action, Action? clicked)
    {
        ShowDependency(row, "", action, clicked);
        SetTextWithLink(row.Detail, DescribeVersion(state), version, row.Page, LocalizationService.Translate("Manual download"));
    }

    /// <summary>{0} is the version.</summary>
    private static string DescribeVersion(UpdateState state)
    {
        var version = LocalizationService.Translate("Version {0}");
        return state switch
        {
            UpdateState.UpToDate => $"{version} · {LocalizationService.Translate("Up to date")}",
            UpdateState.Available => $"{version} · {LocalizationService.Translate("Update available")}",
            UpdateState.Failed => $"{version} · {LocalizationService.Translate("Update check failed")}",
            _ => version
        };
    }

    private void ShowMissing(DependencyRow row, Action install)
    {
        ShowDependency(row, "", "Install", install);
        SetTextWithLink(row.Detail, $"{LocalizationService.Translate("Not installed")} · {{0}}", LocalizationService.Translate("Website"), row.Page, LocalizationService.Translate("Manual download"));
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
        if (_isClosed || _pythonRow is null || AboutTab.IsChecked != true)
            return;

        // Every step of an install ends up here. Only look everything up again when it is done.
        if (!IsRunning(key, out var job))
            RefreshDependenciesIfShown(checkForUpdates: true); // stickers and translation can install Python
        else if (key == PythonJobKey)
            ShowRunning(_pythonRow, job);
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

            var ffmpegState = ffmpeg is null ? UpdateState.Unknown : await Task.Run(() => DependencyService.CheckAsync(ffmpeg, FfmpegInstaller.PackageId, timeout.Token));
            var pythonState = python is null ? UpdateState.Unknown : await Task.Run(() => DependencyService.CheckAsync(python, $"Python.Python.{string.Join('.', python.Version.Split('.').Take(2))}", timeout.Token));
            if (Outdated())
                return;

            _checkingDependencies = false;
            _dependencyUpdatesChecked = true;
            (_ffmpegState, _pythonState) = (ffmpegState, pythonState);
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
            ShowMissing(_ffmpegRow!, () => _ = FfmpegInstaller.InstallAsync());
        else
            ShowInstalled(_ffmpegRow!, ffmpeg, _ffmpegState, () => _ = FfmpegInstaller.UpdateAsync(ffmpeg.PackageId!));
    }

    private void ShowPythonDependency(InstalledDependency? python)
    {
        // The store has a page for each version.
        _pythonRow!.Page = python is { FromStore: true } && python.Version.StartsWith("3.13.", StringComparison.Ordinal) ? StorePython313Page : PythonPage;
        if (IsRunning(PythonJobKey, out var job))
            ShowRunning(_pythonRow!, job);
        else if (python is null)
            ShowMissing(_pythonRow!, () => StartPythonJob(null));
        else
            ShowInstalled(_pythonRow!, python, _pythonState, () => StartPythonJob(python));
    }

    private void ShowInstalled(DependencyRow row, InstalledDependency installed, UpdateState state, Action update)
    {
        if (_checkingDependencies)
            ShowVersion(row, installed.Version, UpdateState.Unknown, "Checking...", null);
        else if (state != UpdateState.Available)
            ShowVersion(row, installed.Version, state, "Check now", CheckDependencies);
        else
            // A copy that was put there by hand can only be replaced by hand.
            ShowVersion(row, installed.Version, state, "Update", installed.PackageId is null ? () => OpenSupportUrl(row.Page) : update);
    }

    /// <param name="update">The Python to update, or null to install one.</param>
    private void StartPythonJob(InstalledDependency? update)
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
    }

    private static bool IsRunning(string key, out AppJobSnapshot job)
        => BackgroundRuntimeJobService.TryGetSnapshot(key, out job) && job.IsRunning;

    private static void ShowRunning(DependencyRow row, AppJobSnapshot job)
        => ShowProgress(
            row,
            job.Status,
            PythonInstaller.Progress.Downloaded,
            BackgroundRuntimeJobService.CanCancel(PythonJobKey) && PythonInstaller.CanCancel ? () => BackgroundRuntimeJobService.Cancel(PythonJobKey) : null);
}
