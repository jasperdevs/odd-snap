using System.Diagnostics;
using System.IO;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;
using OddSnap.Helpers;
using OddSnap.Services;
using Wpf.Ui.Controls;
using Button = Wpf.Ui.Controls.Button;
using HorizontalAlignment = System.Windows.HorizontalAlignment;
using Image = System.Windows.Controls.Image;
using Orientation = System.Windows.Controls.Orientation;
using TextBlock = System.Windows.Controls.TextBlock;

namespace OddSnap.UI;

/// <summary>Choose the start and end of a recording. Works from small pictures, so every format can be looked through.</summary>
internal sealed class TrimWindow : Window
{
    private const int MaxPictures = 600;
    private const double PicturesPerSecond = 12;

    private readonly string _path;
    private readonly TimeSpan _duration;
    private readonly string _folder = Path.Combine(Path.GetTempPath(), $"oddsnap_trim_{Guid.NewGuid():N}");
    private readonly double _perSecond;
    private readonly int _expected;
    private readonly Image _picture = new() { Stretch = Stretch.Uniform };
    private readonly TrimBar _bar;
    private readonly TextBlock _status = new() { FontSize = 13, VerticalAlignment = VerticalAlignment.Center };
    private readonly Button _play;
    private readonly Button _save;
    private readonly Button _saveCopy;
    private readonly DispatcherTimer _loading = new() { Interval = TimeSpan.FromMilliseconds(120) };
    private readonly DispatcherTimer _playing = new();
    private readonly CancellationTokenSource _closing = new();
    private Process? _process;
    private int _ready;
    private int _shown = -1;
    private bool _busy;

    /// <summary>The file to go on with: the trimmed one, or the untouched original.</summary>
    public string ResultPath { get; private set; }

    /// <summary>Whether a new file was made next to the original.</summary>
    public bool SavedCopy { get; private set; }

    public bool Saved { get; private set; }

    public TrimWindow(string path, TimeSpan duration)
    {
        _path = ResultPath = path;
        _duration = duration;
        _perSecond = Math.Min(PicturesPerSecond, MaxPictures / Math.Max(1, duration.TotalSeconds));
        _expected = Math.Max(1, (int)Math.Round(duration.TotalSeconds * _perSecond));
        Title = T("Trim recording");
        Width = 820;
        Height = 620;
        MinWidth = 520;
        MinHeight = 420;
        WindowStartupLocation = WindowStartupLocation.CenterScreen;
        FontFamily = UiChrome.UiFontFamily;
        SetResourceReference(BackgroundProperty, "SolidBackgroundFillColorBaseBrush");

        _bar = new TrimBar(duration) { Height = 64, Margin = new Thickness(24, 16, 24, 0) };
        AutomationProperties.SetName(_bar, T("Start and end of the recording"));
        _bar.PositionChanged += time => { StopPlaying(); ShowAt(time); };
        _bar.RangeChanged += UpdateStatus;

        _play = new Button { Icon = new SymbolIcon(SymbolRegular.Play24), MinWidth = 40, Margin = new Thickness(0, 0, 12, 0), ToolTip = T("Play (Space)") };
        AutomationProperties.SetName(_play, T("Play"));
        _play.Click += (_, _) => TogglePlaying();
        _save = new Button { Content = T("Save"), Appearance = ControlAppearance.Primary, MinWidth = 104, Margin = new Thickness(8, 0, 0, 0) };
        _save.Click += async (_, _) => await SaveAsync(copy: false);
        _saveCopy = new Button { Content = T("Save as new"), MinWidth = 104, Margin = new Thickness(8, 0, 0, 0) };
        _saveCopy.Click += async (_, _) => await SaveAsync(copy: true);
        var cancel = new Button { Content = T("Don't trim"), MinWidth = 104, IsCancel = true };
        cancel.Click += (_, _) => Close();
        _status.SetResourceReference(ForegroundProperty, "TextFillColorSecondaryBrush");
        AutomationProperties.SetLiveSetting(_status, AutomationLiveSetting.Polite);

        var left = new StackPanel { Orientation = Orientation.Horizontal, Children = { _play, _status } };
        var right = new StackPanel { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Right, Children = { cancel, _saveCopy, _save } };
        var buttons = new Grid { Children = { left, right } };
        var footer = new Border { Padding = new Thickness(24, 16, 24, 16), Margin = new Thickness(0, 16, 0, 0), BorderThickness = new Thickness(0, 1, 0, 0), Child = buttons };
        footer.SetResourceReference(Border.BorderBrushProperty, "DividerStrokeColorDefaultBrush");
        DockPanel.SetDock(footer, Dock.Bottom);
        DockPanel.SetDock(_bar, Dock.Bottom);
        var stage = new Border { Margin = new Thickness(24, 12, 24, 0), CornerRadius = new CornerRadius(4), Background = System.Windows.Media.Brushes.Black, Child = _picture };
        var layout = new DockPanel { Children = { footer, _bar, stage } };
        Content = layout;

        _loading.Tick += (_, _) => LoadPictures();
        _playing.Interval = TimeSpan.FromSeconds(1 / _perSecond);
        _playing.Tick += (_, _) => PlayNext();
        PreviewKeyDown += OnKey;
        Loaded += (_, _) => Start();
        Closing += (_, e) =>
        {
            // Closing while a file is being written cancels it and keeps the original.
            if (_busy)
                _closing.Cancel();
        };
        Closed += (_, _) => Cleanup();
        OddSnapUiCaptureVisibility.Track(this);
        WindowReveal.ShowWhenDrawn(this);
        UiScale.ApplyToWindow(this, layout, scaleWindowBounds: true);
        SourceInitialized += (_, _) =>
        {
            var hwnd = new System.Windows.Interop.WindowInteropHelper(this).Handle;
            Native.Dwm.TrySetImmersiveDarkMode(hwnd, Theme.IsDark);
            Native.Dwm.TryBlendTitleBar(hwnd, Theme.Contrast is null && TryFindResource("SolidBackgroundFillColorBaseBrush") is SolidColorBrush background
                ? background.Color
                : null);
        };
        UpdateStatus();
    }

    private static string T(string text) => LocalizationService.Translate(text);

    private void Start()
    {
        try
        {
            Directory.CreateDirectory(_folder);
            _process = RecordingTrimmer.StartMakingPictures(_path, _folder, _perSecond, width: 960);
            _process.ErrorDataReceived += (_, _) => { };
            _process.BeginErrorReadLine();
            _loading.Start();
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("trim.pictures", ex.Message, ex);
            _status.Text = T("This recording can't be shown, but it can still be trimmed.");
        }
    }

    private void LoadPictures()
    {
        bool finished = _process is null || _process.HasExited;
        int written = Directory.Exists(_folder) ? Directory.GetFiles(_folder, "*.jpg").Length : 0;
        // The newest one may still be incomplete.
        int ready = finished ? written : Math.Max(0, written - 1);
        for (; _ready < ready; _ready++)
        {
            if (_bar.Wants(_ready, _expected) && Load(_ready, 160) is { } small)
                _bar.AddPicture(_ready, _expected, small);
        }

        if (_shown < 0 && _ready > 0)
            ShowAt(_bar.Start);
        if (finished)
            _loading.Stop();
    }

    private BitmapImage? Load(int index, int width = 0)
    {
        try
        {
            var image = new BitmapImage();
            image.BeginInit();
            image.CacheOption = BitmapCacheOption.OnLoad;
            if (width > 0)
                image.DecodePixelWidth = width;
            image.UriSource = new Uri(Path.Combine(_folder, $"{index + 1:D5}.jpg"));
            image.EndInit();
            image.Freeze();
            return image;
        }
        catch (Exception ex) when (ex is IOException or NotSupportedException or UriFormatException)
        {
            return null;
        }
    }

    private void ShowAt(TimeSpan time)
    {
        if (_ready == 0)
            return;

        int index = Math.Clamp((int)(time.TotalSeconds * _perSecond), 0, _ready - 1);
        if (index == _shown || Load(index) is not { } image)
            return;
        _picture.Source = image;
        _shown = index;
    }

    private void UpdateStatus()
    {
        var length = _bar.End - _bar.Start;
        _status.Text = string.Format(T("{0} of {1}"), TrimBar.Format(length), TrimBar.Format(_duration));
        bool changed = length < _duration - TimeSpan.FromMilliseconds(20);
        _save.IsEnabled = _saveCopy.IsEnabled = changed && !_busy;
    }

    private void TogglePlaying()
    {
        if (_playing.IsEnabled)
        {
            StopPlaying();
            return;
        }

        if (_bar.Position >= _bar.End - TimeSpan.FromSeconds(1 / _perSecond) || _bar.Position < _bar.Start)
            _bar.MoveTo(_bar.Start);
        _playing.Start();
        _play.Icon = new SymbolIcon(SymbolRegular.Pause24);
        AutomationProperties.SetName(_play, T("Pause"));
    }

    private void StopPlaying()
    {
        _playing.Stop();
        _play.Icon = new SymbolIcon(SymbolRegular.Play24);
        AutomationProperties.SetName(_play, T("Play"));
    }

    private void PlayNext()
    {
        var next = _bar.Position + _playing.Interval;
        if (next >= _bar.End)
        {
            StopPlaying();
            next = _bar.End;
        }

        _bar.MoveTo(next);
        ShowAt(next);
    }

    private void OnKey(object sender, System.Windows.Input.KeyEventArgs e)
    {
        var step = TimeSpan.FromSeconds(Keyboard.Modifiers.HasFlag(ModifierKeys.Shift) ? 1 : 1 / _perSecond);
        switch (e.Key)
        {
            case Key.Space when e.OriginalSource is not System.Windows.Controls.Primitives.ButtonBase || e.OriginalSource == _play:
                TogglePlaying();
                break;
            case Key.Left or Key.Right:
                StopPlaying();
                _bar.MoveTo(_bar.Position + (e.Key == Key.Left ? -step : step));
                ShowAt(_bar.Position);
                break;
            case Key.I:
                _bar.SetStart(_bar.Position);
                break;
            case Key.O:
                _bar.SetEnd(_bar.Position);
                break;
            default:
                return;
        }

        e.Handled = true;
    }

    private async Task SaveAsync(bool copy)
    {
        if (_busy)
            return;

        StopPlaying();
        _busy = true;
        UpdateStatus();
        _status.Text = T("Trimming...");
        _bar.IsEnabled = false;
        string output = copy ? CaptureSavePath.GetAvailablePath(Path.Combine(Path.GetDirectoryName(_path)!, $"{Path.GetFileNameWithoutExtension(_path)}-trimmed{Path.GetExtension(_path)}")) : _path;
        var (start, length) = (_bar.Start, _bar.End - _bar.Start);
        try
        {
            await Task.Run(() => RecordingTrimmer.Trim(_path, output, start, length, _closing.Token));
            ResultPath = output;
            SavedCopy = copy;
            Saved = true;
            _busy = false;
            Close();
        }
        catch (OperationCanceledException)
        {
            _busy = false;
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError("trim.save", ex);
            _busy = false;
            _bar.IsEnabled = true;
            UpdateStatus();
            _status.Text = T("Trimming failed. The recording is unchanged.");
        }
    }

    private void Cleanup()
    {
        _loading.Stop();
        _playing.Stop();
        var process = _process;
        _process = null;
        string folder = _folder;
        _ = Task.Run(() =>
        {
            try
            {
                if (process is { HasExited: false })
                {
                    process.Kill();
                    process.WaitForExit(2000);
                }

                process?.Dispose();
                if (Directory.Exists(folder))
                    Directory.Delete(folder, recursive: true);
            }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or InvalidOperationException or System.ComponentModel.Win32Exception)
            {
                AppDiagnostics.LogWarning("trim.cleanup", ex.Message, ex);
            }
        });
    }
}
