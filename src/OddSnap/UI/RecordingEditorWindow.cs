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
using OddSnap.Models;
using OddSnap.Services;
using Wpf.Ui.Controls;
using Button = Wpf.Ui.Controls.Button;
using HorizontalAlignment = System.Windows.HorizontalAlignment;
using Image = System.Windows.Controls.Image;
using MenuItem = System.Windows.Controls.MenuItem;
using Orientation = System.Windows.Controls.Orientation;
using TextBlock = System.Windows.Controls.TextBlock;

namespace OddSnap.UI;

/// <summary>
/// Cut a recording, speed parts of it up, add captions and choose how large the file may get. Playing reads the
/// recording itself. The timeline, and looking for a place in it, use small pictures that are made once.
/// </summary>
internal sealed class RecordingEditorWindow : Window
{
    private const int MaxPictures = 600;
    private const double PicturesPerSecond = 12;

    private readonly string _path;
    private readonly RecordingInfo _info;
    private readonly long _fileSize;
    private readonly string _folder = System.IO.Path.Combine(System.IO.Path.GetTempPath(), $"oddsnap_edit_{Guid.NewGuid():N}");
    /// <summary>Where the small pictures are, in <see cref="_folder"/>.</summary>
    private string _pictures;
    private readonly double _perSecond;
    private readonly int _expected;
    private readonly Image _picture = new() { Stretch = Stretch.Uniform };
    private readonly CaptionPreview _caption;
    private readonly TimelineBar _bar;
    private readonly CaptionPanel _captions;
    private readonly Border _captionSide;
    private readonly TextBlock _status = new() { FontSize = 14, VerticalAlignment = VerticalAlignment.Center };
    private const double NarrowestWidth = 760;
    private readonly Grid _tools;
    private readonly DockPanel _footer;
    private readonly Button _play, _undo, _redo, _split, _remove, _speed, _captionButton, _delete, _size, _save, _saveCopy;
    private readonly DispatcherTimer _loading = new() { Interval = TimeSpan.FromMilliseconds(120) };
    private readonly DispatcherTimer _sharpening = new() { Interval = TimeSpan.FromMilliseconds(150) };
    private readonly RecordingPlayer _player;
    private WriteableBitmap? _screen;
    private CancellationTokenSource? _sharp;
    private double _playedSpeed;
    private bool _isPlaying;
    private readonly Stopwatch _played = new();
    private readonly RecordingSound _sound;
    private readonly CancellationTokenSource _closing = new();
    private readonly List<RecordingTimeline> _past = new(), _future = new();
    private string? _lastChange;
    private Process? _process;
    private int? _maxMegabytes;
    private int _ready;
    private int _shown = -1;
    private bool _busy;

    /// <summary>The file to go on with: the changed one, or the untouched original.</summary>
    public string ResultPath { get; private set; }

    public bool Saved { get; private set; }

    /// <summary>The recording is to be thrown away. The caller does that, once this window no longer needs the file.</summary>
    public bool Deleted { get; private set; }

    /// <summary>The file that was opened.</summary>
    public string Path => _path;

    /// <param name="isNew">It was just made. Closing the window keeps it as it is, and the button says so.</param>
    public RecordingEditorWindow(string path, RecordingInfo info, AppSettings settings, bool isNew = false)
    {
        _path = ResultPath = path;
        _info = info;
        _fileSize = new FileInfo(path).Length;
        _maxMegabytes = settings.MaxRecordingMegabytes > 0 ? settings.MaxRecordingMegabytes : null;
        _perSecond = Math.Min(PicturesPerSecond, MaxPictures / Math.Max(1, info.Duration.TotalSeconds));
        _expected = Math.Max(1, (int)Math.Round(info.Duration.TotalSeconds * _perSecond));
        _pictures = _folder;
        _sound = new RecordingSound(path, _folder, info.HasSound);
        _player = new RecordingPlayer(path, info.Fps);
        Title = T("Edit recording");
        Width = 1000;
        Height = 700;
        MinWidth = NarrowestWidth;
        Loaded += (_, _) => KeepRoomForTools();
        MinHeight = 480;
        WindowStartupLocation = WindowStartupLocation.CenterScreen;
        FontFamily = UiChrome.UiFontFamily;
        SetResourceReference(BackgroundProperty, "SolidBackgroundFillColorBaseBrush");
        SetResourceReference(ForegroundProperty, "TextFillColorPrimaryBrush");

        _bar = new TimelineBar(RecordingTimeline.Whole(info.Duration)) { Height = 64, Margin = new Thickness(24, 8, 24, 0) };
        AutomationProperties.SetName(_bar, T("Timeline"));
        _bar.PositionChanged += time => { StopPlaying(); ShowAt(time); };
        _bar.Changing += (timeline, change) => Change(timeline, change);
        _bar.PartSelected += UpdateButtons;

        _play = WindowParts.Tool(SymbolRegular.Play20, "Play", "Space", TogglePlaying);
        _split = WindowParts.Tool(SymbolRegular.SplitVertical20, "Split", "S", Split, showText: true);
        _remove = WindowParts.Tool(SymbolRegular.Delete20, "Remove part", "Del", RemoveOrRestore, showText: true);
        _speed = WindowParts.Tool(SymbolRegular.TopSpeed20, "Speed", null, ShowSpeeds, showText: true);
        _captionButton = WindowParts.Tool(SymbolRegular.ClosedCaption20, "Captions", null, ToggleCaptions, showText: true);
        _undo = WindowParts.Tool(SymbolRegular.ArrowUndo20, "Undo", "Ctrl+Z", () => Travel(_past, _future));
        _redo = WindowParts.Tool(SymbolRegular.ArrowRedo20, "Redo", "Ctrl+Y", () => Travel(_future, _past));
        if (!info.HasSound)
        {
            _captionButton.IsEnabled = false;
            _captionButton.ToolTip = T("This recording has no sound");
            ToolTipService.SetShowOnDisabled(_captionButton, true);
        }

        _tools = new Grid
        {
            Margin = new Thickness(24, 12, 24, 0),
            Children =
            {
                WindowParts.Row(8, _play, _split, _remove, _speed, _captionButton),
                WindowParts.Row(8, _undo, _redo),
            },
        };

        ((FrameworkElement)_tools.Children[1]).HorizontalAlignment = HorizontalAlignment.Right;

        _save = WindowParts.Answer("Save", async () => await SaveAsync(copy: false), does: true, tip: HotkeyFormatter.Shown("Ctrl+S"));
        _saveCopy = WindowParts.Answer("Save as new", async () => await SaveAsync(copy: true), tip: HotkeyFormatter.Shown("Ctrl+Shift+S"));
        _delete = WindowParts.Tool(SymbolRegular.Delete20, "Delete", null, Delete, showText: true);
        _delete.ToolTip = T("Move this recording to the Recycle Bin");
        _size = WindowParts.Tool(SymbolRegular.ArrowMinimize20, "Any size", null, ShowSizes, showText: true);
        _size.ToolTip = T("How large the file may get");
        _status.SetResourceReference(TextBlock.ForegroundProperty, "TextFillColorSecondaryBrush");
        AutomationProperties.SetLiveSetting(_status, AutomationLiveSetting.Polite);

        var footer = WindowParts.Footer(WindowParts.Row(8, _delete, _size, _status), WindowParts.Answer(isNew ? "Keep as is" : "Cancel", Close, cancels: true), _saveCopy, _save);
        _footer = (DockPanel)footer.Child!;

        _captions = new CaptionPanel(path, settings.CaptionModel, _closing.Token) { Margin = new Thickness(0, 20, 24, 0), ForResult = () => CaptionTrack.ForResult(UsedCaptions, _bar.Timeline) };
        _captions.Changed += () => { ShowCaption(); UpdateButtons(); };
        _captions.MomentChosen += time => { StopPlaying(); _bar.MoveTo(time); ShowAt(time); };
        _captionSide = new Border { Width = 300, Child = _captions, Visibility = Visibility.Collapsed };

        _caption = new CaptionPreview { Video = info.Size };
        // Nothing behind the picture: a recording of another shape than the window has no black bars.
        var stage = new Border { Margin = new Thickness(24, 20, 24, 0), Child = new Grid { Children = { _picture, _caption } } };
        DockPanel.SetDock(footer, Dock.Bottom);
        DockPanel.SetDock(_captionSide, Dock.Right);
        DockPanel.SetDock(_bar, Dock.Bottom);
        DockPanel.SetDock(_tools, Dock.Bottom);
        var layout = new DockPanel { Children = { footer, _captionSide, _bar, _tools, stage } };
        Content = layout;

        _loading.Tick += (_, _) => LoadPictures();
        _sharpening.Tick += (_, _) => { _sharpening.Stop(); _ = SharpenAsync(); };
        stage.SizeChanged += (_, _) => { if (!_isPlaying && _shown >= 0) SharpenSoon(); };
        PreviewKeyDown += OnKey;
        Loaded += (_, _) => Start();
        Closing += (_, e) =>
        {
            // While a file is being written this keeps the original, unless that has just been replaced. Only
            // SaveAsync knows, so it closes the window.
            _closing.Cancel();
            e.Cancel = _busy;
        };
        Closed += (_, _) => Cleanup();
        LocalizationService.ApplyTo(this);
        WindowReveal.ShowWhenDrawn(this);
        OddSnapUiCaptureVisibility.Track(this);
        UiScale.ApplyToWindow(this, layout, scaleWindowBounds: true);
        OddSnapWindowChrome.BlendTitleBar(this);
        UpdateButtons();
    }

    private static string T(string text) => LocalizationService.Translate(text);

    /// <summary>The window can't get so narrow that the two sides of a row lie on top of each other.</summary>
    private void KeepRoomForTools()
    {
        UpdateLayout();
        static double Row(System.Windows.Controls.Panel row) => 80 + row.Children.OfType<StackPanel>().Sum(side => side.Children.OfType<FrameworkElement>().Sum(item => item.DesiredSize.Width));
        double needed = Math.Max(Row(_footer), Row(_tools) + (ShowsCaptions ? _captionSide.Width : 0));
        MinWidth = Math.Min(SystemParameters.WorkArea.Width, Math.Max(NarrowestWidth, needed));
    }

    private bool ShowsCaptions => _captionSide.Visibility == Visibility.Visible;

    private IReadOnlyList<Caption> UsedCaptions => ShowsCaptions ? _captions.Captions : [];

    private long? MaxBytes => _maxMegabytes * 1_000_000L;

    private void Start()
    {
        try
        {
            StartMakingPictures();
            _sound.Prepare(_closing.Token);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("recording-editor.pictures", ex.Message, ex);
            _status.Text = T("This recording can't be shown, but it can still be edited.");
        }
    }

    private void StartMakingPictures()
    {
        Directory.CreateDirectory(_pictures);
        _process = RecordingTrimmer.StartMakingPictures(_path, _pictures, _perSecond, width: 960);
        _process.ErrorDataReceived += (_, _) => { };
        _process.BeginErrorReadLine();
        _loading.Start();
    }

    /// <summary>Nothing else may have the recording open while it is replaced.</summary>
    /// <returns>Whether the small pictures were not finished yet.</returns>
    private async Task<bool> LetGoOfRecordingAsync()
    {
        bool unfinished = _process is { HasExited: false };
        if (unfinished)
        {
            _loading.Stop();
            Stop(_process!);
            await _process!.WaitForExitAsync();
        }

        await _sound.StopPreparing();
        return unfinished;
    }

    /// <summary>After saving failed, the window goes on.</summary>
    private void ReadRecordingAgain(bool makePictures)
    {
        try
        {
            if (makePictures)
            {
                // In a new folder, as the last one of the old ones may be half a picture.
                _pictures = System.IO.Path.Combine(_folder, "again" + Guid.NewGuid().ToString("N"));
                _ready = 0;
                _process?.Dispose();
                StartMakingPictures();
            }

            _sound.Prepare(_closing.Token);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("recording-editor.pictures", ex.Message, ex);
        }
    }

    private static void Stop(Process process)
    {
        try { process.Kill(); }
        catch (Exception ex) when (ex is InvalidOperationException or System.ComponentModel.Win32Exception) { } // it already ended
    }

    private void LoadPictures()
    {
        bool finished = _process is null || _process.HasExited;
        int written = Directory.Exists(_pictures) ? Directory.GetFiles(_pictures, "*.jpg").Length : 0;
        // The newest one may still be incomplete.
        int ready = finished ? written : Math.Max(0, written - 1);
        for (; _ready < ready; _ready++)
        {
            if (_bar.Wants(_ready, _expected) && Load(_ready, 160) is { } small)
                _bar.AddPicture(_ready, _expected, small);
        }

        if (_shown < 0 && _ready > 0)
            ShowAt(_bar.Position);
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
            image.UriSource = new Uri(System.IO.Path.Combine(_pictures, $"{index + 1:D5}.jpg"));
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
        ShowCaption();
        _split.IsEnabled = !_busy && _bar.Timeline.CanSplitAt(time);
        SharpenSoon();
        if (_ready == 0)
            return;

        int index = Math.Clamp((int)(time.TotalSeconds * _perSecond), 0, _ready - 1);
        if (index == _shown || Load(index) is not { } image)
            return;
        _picture.Source = image;
        _shown = index;
    }

    /// <summary>The small pictures keep up with the mouse. Where it stops, the real one is shown.</summary>
    private void SharpenSoon()
    {
        _sharp?.Cancel();
        _sharpening.Stop();
        // While it is saved nothing else may have the file open, or the result can't take its place.
        if (_busy || _isPlaying)
            return;
        _sharpening.Start();
    }

    private async Task SharpenAsync()
    {
        if (_busy || _isPlaying || PictureSize() is not { IsEmpty: false } size)
            return;

        using var stop = CancellationTokenSource.CreateLinkedTokenSource(_closing.Token);
        _sharp = stop;
        // The very end has no picture of its own.
        var last = _info.Duration - TimeSpan.FromSeconds(1.5 / Math.Max(1, _info.Fps));
        var time = _bar.Position > last && last > TimeSpan.Zero ? last : _bar.Position;
        var frame = await RecordingPlayer.ReadOneAsync(_path, time, size, _info.Fps, stop.Token);
        if (_sharp == stop)
            _sharp = null;
        if (frame is not null && !stop.IsCancellationRequested && !_isPlaying)
            Draw(frame);
    }

    /// <summary>How many pixels of the screen the picture covers.</summary>
    private System.Drawing.Size PictureSize()
    {
        var stage = (FrameworkElement)_picture.Parent;
        double dpi = VisualTreeHelper.GetDpi(this).PixelsPerDip;
        double zoom = stage.ActualWidth < 1 ? 1 : stage.TransformToAncestor(this).TransformBounds(new Rect(0, 0, stage.ActualWidth, stage.ActualHeight)).Width / stage.ActualWidth;
        return stage.ActualWidth < 1 || stage.ActualHeight < 1 ? default : RecordingPlayer.FitInto(_info.Size, stage.ActualWidth * zoom * dpi, stage.ActualHeight * zoom * dpi);
    }

    private void Draw(PlayedFrame frame)
    {
        if (_screen is null || _screen.PixelWidth != frame.Size.Width || _screen.PixelHeight != frame.Size.Height)
            _screen = new WriteableBitmap(frame.Size.Width, frame.Size.Height, 96, 96, PixelFormats.Bgra32, null);
        _screen.WritePixels(new Int32Rect(0, 0, frame.Size.Width, frame.Size.Height), frame.Pixels, frame.Size.Width * 4, 0);
        if (_picture.Source != _screen)
            _picture.Source = _screen;
        _shown = int.MaxValue; // none of the small ones
    }

    private void ShowCaption() => _caption.Text = UsedCaptions.LastOrDefault(caption => caption.From <= _bar.Position && _bar.Position < caption.To)?.Text;

    /// <param name="change">Dragging a handle is one step to undo, however far it goes.</param>
    internal void Change(RecordingTimeline timeline, string? change = null)
    {
        if (_busy || timeline == _bar.Timeline)
            return;

        if (change is null || change != _lastChange)
            _past.Add(_bar.Timeline);
        _lastChange = change;
        _future.Clear();
        _bar.Timeline = timeline;
        UpdateButtons();
    }

    private void Travel(List<RecordingTimeline> from, List<RecordingTimeline> to)
    {
        if (_busy || from.Count == 0)
            return;

        StopPlaying();
        to.Add(_bar.Timeline);
        _bar.Timeline = from[^1];
        from.RemoveAt(from.Count - 1);
        _lastChange = null;
        UpdateButtons();
        ShowAt(_bar.Position);
    }

    internal void Split()
    {
        if (!_bar.Timeline.CanSplitAt(_bar.Position))
            return;

        StopPlaying();
        Change(_bar.Timeline.SplitAt(_bar.Position));
        _bar.SelectPart(_bar.Timeline.IndexAt(_bar.Position));
    }

    internal void RemoveOrRestore()
    {
        StopPlaying();
        Change(_bar.Timeline.WithPart(_bar.SelectedPart, removed: !_bar.Timeline.Parts[_bar.SelectedPart].Removed));
    }

    private void ShowSpeeds() => ShowMenu(_speed, RecordingTimeline.Speeds.Select(speed => (
        speed == 1 ? T("Normal") : $"{speed.ToString("0.##", System.Globalization.CultureInfo.CurrentCulture)}×",
        _bar.Timeline.Parts[_bar.SelectedPart].Speed == speed,
        (Action)(() => Change(_bar.Timeline.WithPart(_bar.SelectedPart, speed: speed, removed: false))))));

    private void ShowSizes() => ShowMenu(_size, FileSizes.Megabytes.Select(size => (string.Format(T("Up to {0} MB"), size), _maxMegabytes == size, (Action)(() => SetSize(size))))
        .Prepend((T("Any size"), _maxMegabytes is null, () => SetSize(null))));

    internal void SetSize(int? megabytes)
    {
        _maxMegabytes = megabytes;
        UpdateButtons();
    }

    private static void ShowMenu(Button owner, IEnumerable<(string Label, bool Current, Action Choose)> items)
    {
        var menu = new ContextMenu { PlacementTarget = owner, Placement = System.Windows.Controls.Primitives.PlacementMode.Top };
        foreach (var (label, current, choose) in items)
        {
            var item = new MenuItem { Header = label, IsCheckable = true, IsChecked = current };
            item.Click += (_, _) => choose();
            menu.Items.Add(item);
        }

        menu.IsOpen = true;
    }

    internal void ToggleCaptions()
    {
        _captionSide.Visibility = ShowsCaptions ? Visibility.Collapsed : Visibility.Visible;
        _captionButton.Appearance = ShowsCaptions ? ControlAppearance.Primary : ControlAppearance.Secondary;
        ShowCaption();
        UpdateButtons();
        KeepRoomForTools();
        if (ShowsCaptions)
            _ = _captions.StartAsync();
    }

    private void UpdateButtons()
    {
        var timeline = _bar.Timeline;
        var part = timeline.Parts[_bar.SelectedPart];
        _undo.IsEnabled = _past.Count > 0 && !_busy;
        _redo.IsEnabled = _future.Count > 0 && !_busy;
        _split.IsEnabled = !_busy && timeline.CanSplitAt(_bar.Position);
        _speed.IsEnabled = !_busy;
        // Without a split, the only part is everything.
        _remove.IsEnabled = !_busy && timeline.Parts.Count > 1 && (part.Removed || timeline.WithPart(_bar.SelectedPart, removed: true) != timeline);
        _remove.Content = part.Removed ? T("Put part back") : T("Remove part");
        _size.Content = _maxMegabytes is { } size ? string.Format(T("Up to {0} MB"), size) : T("Any size");
        AutomationProperties.SetName(_size, _size.Content.ToString()!);
        _size.IsEnabled = _delete.IsEnabled = !_busy;

        bool changed = !timeline.IsWhole || UsedCaptions.Any(caption => caption.Text.Trim().Length > 0) || _fileSize > MaxBytes;
        _save.IsEnabled = _saveCopy.IsEnabled = changed && !_busy;
        if (!_busy)
            _status.Text = string.Format(T("{0} of {1}"), TimelineBar.Format(timeline.ResultLength), TimelineBar.Format(_info.Duration)) + " · " + FileSizes.Format(_fileSize);
    }

    internal void TogglePlaying()
    {
        if (_isPlaying)
        {
            StopPlaying();
            return;
        }

        if (_bar.Timeline.NextKept(_bar.Position + TimeSpan.FromMilliseconds(60)) is null && _bar.Timeline.NextKept(TimeSpan.Zero) is { } first)
            _bar.MoveTo(first.Time);
        if (_bar.Timeline.NextKept(_bar.Position) is not { } start)
            return;

        _sharpening.Stop();
        _sharp?.Cancel();
        _isPlaying = true;
        PlayFrom(start.Time, start.Speed);
        CompositionTarget.Rendering += PlayOn;
        _play.Icon = new SymbolIcon(SymbolRegular.Pause20, 20);
        AutomationProperties.SetName(_play, T("Pause"));
    }

    private void StopPlaying()
    {
        _sound.Stop();
        if (!_isPlaying)
            return;
        _isPlaying = false;
        CompositionTarget.Rendering -= PlayOn;
        _player.Stop();
        _play.Icon = new SymbolIcon(SymbolRegular.Play20, 20);
        AutomationProperties.SetName(_play, T("Play"));
    }

    private void PlayFrom(TimeSpan time, double speed)
    {
        _playedSpeed = speed;
        _bar.MoveTo(time);
        _player.Play(time, speed, PictureSize());
        _played.Restart();
    }

    private void PlayOn(object? sender, EventArgs e)
    {
        var passed = _played.Elapsed;
        _played.Restart();
        var reached = _bar.Position + passed * _playedSpeed;
        // On a slow PC it takes longer instead of leaving the sound without its picture.
        bool waits = _player.ReadUntil is var read && reached >= read;
        if (waits)
            reached = read > _bar.Position ? read : _bar.Position;
        if (_bar.Timeline.NextKept(reached) is not { } next)
        {
            StopPlaying();
            return;
        }

        if (next.Time > reached || next.Speed != _playedSpeed)
        {
            // Over a cut, or into a part with another speed.
            _sound.Stop();
            PlayFrom(next.Time, next.Speed);
            return;
        }

        _bar.MoveTo(next.Time);
        ShowCaption();
        _split.IsEnabled = !_busy && _bar.Timeline.CanSplitAt(next.Time);
        // Only at normal speed: faster speech is hard to follow without changing its pitch, which the result does.
        _sound.Follow(next.Time, play: next.Speed == 1 && !waits);
        if (_player.Take(next.Time) is not { } frame)
        {
            // Better than nothing until it has begun, and when the recording can't be read further.
            if (_screen is null || _player.EndedAt is { } end && next.Time > end + TimeSpan.FromSeconds(0.5))
                ShowAt(next.Time);
            return;
        }

        Draw(frame);
        _player.Return(frame);
    }

    private void OnKey(object sender, System.Windows.Input.KeyEventArgs e)
    {
        // With Ctrl this is AltGr, which types letters: ś in Polish is AltGr+S.
        if (Keyboard.Modifiers.HasFlag(ModifierKeys.Alt))
            return;

        bool control = Keyboard.Modifiers.HasFlag(ModifierKeys.Control), shift = Keyboard.Modifiers.HasFlag(ModifierKeys.Shift);
        if (control && e.Key == Key.S)
        {
            if (_save.IsEnabled)
                _ = SaveAsync(copy: shift);
            e.Handled = true;
            return;
        }

        if (e.OriginalSource is System.Windows.Controls.Primitives.TextBoxBase)
            return; // typing a caption

        var step = TimeSpan.FromSeconds(shift ? 1 : 1 / _perSecond);
        switch (e.Key)
        {
            case Key.Z when control: Travel(shift ? _future : _past, shift ? _past : _future); break;
            case Key.Y when control: Travel(_future, _past); break;
            case Key.Space when e.OriginalSource is not System.Windows.Controls.Primitives.ButtonBase || e.OriginalSource == _play: TogglePlaying(); break;
            case Key.S: Split(); break;
            case Key.Delete or Key.Back when _remove.IsEnabled: RemoveOrRestore(); break;
            case Key.Left or Key.Right: GoTo(_bar.Position + (e.Key == Key.Left ? -step : step)); break;
            case Key.Home: GoTo(_bar.Timeline.Start); break;
            case Key.End: GoTo(_bar.Timeline.End); break;
            case Key.I: Change(_bar.Timeline.WithStart(_bar.Position)); break;
            case Key.O: Change(_bar.Timeline.WithEnd(_bar.Position)); break;
            default: return;
        }

        e.Handled = true;
    }

    internal void GoTo(TimeSpan time)
    {
        StopPlaying();
        _bar.MoveTo(time);
        _bar.SelectPart(_bar.Timeline.IndexAt(_bar.Position));
        ShowAt(_bar.Position);
    }

    internal void Delete()
    {
        if (_busy)
            return;

        Deleted = true;
        Close();
    }

    internal async Task SaveAsync(bool copy)
    {
        if (_busy)
            return;

        StopPlaying();
        _busy = true;
        SharpenSoon(); // stops the one that is being read
        UpdateButtons();
        _status.Text = T("Saving...");
        _bar.IsEnabled = _captions.IsEnabled = _captionButton.IsEnabled = _play.IsEnabled = false;
        string output = copy ? CaptureSavePath.GetAvailablePath(System.IO.Path.Combine(System.IO.Path.GetDirectoryName(_path)!, $"{System.IO.Path.GetFileNameWithoutExtension(_path)}-edited{System.IO.Path.GetExtension(_path)}")) : _path;
        var plan = new RecordingExporter.Plan(_bar.Timeline, [.. UsedCaptions], MaxBytes);
        var progress = new Progress<double>(done =>
        {
            if (_busy)
                _status.Text = string.Format(T("Saving, {0}%"), Percent.Of(done));
        });
        bool makePictures = false;
        try
        {
            if (!copy)
                makePictures = await LetGoOfRecordingAsync();
            await Task.Run(() =>
            {
                // Cutting only the ends is much faster without encoding everything again.
                if (plan is { Captions.Count: 0, MaxBytes: null, Timeline.OnlyEndsCut: true })
                    RecordingTrimmer.Trim(_path, output, plan.Timeline.Kept[0].From, plan.Timeline.Kept[0].Length, _closing.Token);
                else
                    RecordingExporter.Export(_path, output, plan, progress, _closing.Token);
            });
            ResultPath = output;
            Saved = true;
            _busy = false;
            Close();
        }
        catch (OperationCanceledException)
        {
            _busy = false;
            Close();
        }
        catch (Exception ex)
        {
            if (ex is not RecordingTooLongException)
                AppDiagnostics.LogError("recording-editor.save", ex);
            _busy = false;
            if (_closing.IsCancellationRequested)
            {
                Close();
                return;
            }

            ReadRecordingAgain(makePictures);
            _bar.IsEnabled = _captions.IsEnabled = _play.IsEnabled = true;
            _captionButton.IsEnabled = _info.HasSound;
            UpdateButtons();
            _status.Text = ex is RecordingTooLongException ? ex.Message : T("Saving failed. The recording is unchanged.");
        }
    }

    private static readonly List<Task> CleanUps = [];

    /// <summary>When the files that closed windows made for themselves are deleted.</summary>
    internal static Task CleanedUp
    {
        get
        {
            lock (CleanUps)
                return Task.WhenAll(CleanUps);
        }
    }

    internal string Folder => _folder;
    internal bool HasReadRecording => _process is { HasExited: true } && _sound.Making.IsCompleted;

    private void Cleanup()
    {
        _loading.Stop();
        _sharpening.Stop();
        CompositionTarget.Rendering -= PlayOn;
        _player.Dispose();
        _sound.Dispose();
        var process = _process;
        _process = null;
        string folder = _folder;
        var sound = _sound.StopPreparing();
        var cleanUp = Task.Run(async () =>
        {
            if (process is not null)
            {
                Stop(process);
                await process.WaitForExitAsync().ConfigureAwait(false);
                process.Dispose();
            }

            await sound.ConfigureAwait(false);
            for (int attempt = 1; Directory.Exists(folder); attempt++)
            {
                try
                {
                    Directory.Delete(folder, recursive: true);
                }
                catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
                {
                    if (attempt == 20)
                    {
                        AppDiagnostics.LogWarning("recording-editor.cleanup", ex.Message, ex);
                        return;
                    }

                    await Task.Delay(100).ConfigureAwait(false);
                }
            }
        });
        lock (CleanUps)
        {
            CleanUps.RemoveAll(done => done.IsCompleted);
            CleanUps.Add(cleanUp);
        }
    }
}
