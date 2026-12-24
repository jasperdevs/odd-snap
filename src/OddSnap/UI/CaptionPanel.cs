using System.IO;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using OddSnap.Helpers;
using OddSnap.Services;
using Wpf.Ui.Controls;
using Brushes = System.Windows.Media.Brushes;
using Button = Wpf.Ui.Controls.Button;
using HorizontalAlignment = System.Windows.HorizontalAlignment;
using Orientation = System.Windows.Controls.Orientation;
using ProgressBar = System.Windows.Controls.ProgressBar;
using TextBlock = System.Windows.Controls.TextBlock;

namespace OddSnap.UI;

/// <summary>Writes captions for a recording, and shows them as a list in which every word can be corrected.</summary>
internal sealed class CaptionPanel : DockPanel
{
    private readonly string _recording;
    private readonly CaptionModel _model;
    private readonly CancellationToken _closing;
    private readonly StackPanel _list = new();
    private readonly StackPanel _notice = new() { Margin = new Thickness(0, 4, 0, 0) };
    private readonly Button _saveFile;
    private readonly List<Caption> _captions = new();
    private bool _busy;

    public IReadOnlyList<Caption> Captions => _captions;

    public event Action? Changed;

    /// <summary>The user wants to see the moment of a caption.</summary>
    public event Action<TimeSpan>? MomentChosen;

    /// <summary>Asks for the captions as they come in the finished recording.</summary>
    public Func<IReadOnlyList<Caption>>? ForResult { get; set; }

    public CaptionPanel(string recording, CaptionModel model, CancellationToken closing)
    {
        _recording = recording;
        _model = model;
        _closing = closing;
        var title = new TextBlock { Text = T("Captions"), FontSize = 14, FontWeight = FontWeights.SemiBold, Margin = new Thickness(0, 0, 0, 8) };
        SetDock(title, Dock.Top);
        SetDock(_notice, Dock.Top);
        _saveFile = new Button { Content = T("Save as .srt file"), Height = Sizes.ControlHeight, HorizontalAlignment = HorizontalAlignment.Stretch, Margin = new Thickness(0, 12, 0, 0), Visibility = Visibility.Collapsed };
        _saveFile.Click += (_, _) => SaveFile();
        SetDock(_saveFile, Dock.Bottom);
        Children.Add(title);
        Children.Add(_notice);
        Children.Add(_saveFile);
        Children.Add(new ScrollViewer { VerticalScrollBarVisibility = ScrollBarVisibility.Auto, Content = _list, Padding = new Thickness(0, 0, 12, 0), Margin = new Thickness(0, 0, -12, 0) });
    }

    private static string T(string text) => LocalizationService.Translate(text);

    /// <summary>Starts when the panel is first opened.</summary>
    public async Task StartAsync()
    {
        if (_busy || _captions.Count > 0)
            return;

        if (!CaptionService.IsReady(_model))
        {
            var download = new Button { Content = string.Format(T("Download, {0} MB"), CaptionService.MegabytesOf(_model)), Height = Sizes.ControlHeight, Appearance = ControlAppearance.Primary, HorizontalAlignment = HorizontalAlignment.Stretch, Margin = new Thickness(0, 12, 0, 0) };
            download.Click += async (_, _) => await WriteAsync();
            Notice(T("OddSnap writes down what is said, on this PC. Nothing is uploaded. It needs a speech model, which is downloaded once."), download);
            return;
        }

        await WriteAsync();
    }

    private async Task WriteAsync()
    {
        _busy = true;
        var bar = new ProgressBar { Height = 4, Maximum = 1, Margin = new Thickness(0, 12, 0, 0) };
        var progress = new Progress<double>(done => bar.Value = done);
        try
        {
            if (!CaptionService.IsReady(_model))
            {
                Notice(T("Downloading the speech model..."), bar);
                await Task.Run(() => CaptionService.DownloadAsync(_model, progress, _closing), _closing);
            }

            bar.Value = 0;
            Notice(T("Listening..."), bar);
            Show(await Task.Run(() => CaptionService.TranscribeAsync(_recording, _model, progress, _closing), _closing));
        }
        catch (OperationCanceledException)
        {
            // The window was closed.
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError("captions.write", ex);
            var again = new Button { Content = T("Try again"), Height = Sizes.ControlHeight, HorizontalAlignment = HorizontalAlignment.Stretch, Margin = new Thickness(0, 12, 0, 0) };
            again.Click += async (_, _) => await WriteAsync();
            Notice(T("Captions could not be made.") + "\n" + ex.Message, again);
        }
        finally
        {
            _busy = false;
        }
    }

    internal void Show(IReadOnlyList<Caption> captions)
    {
        _captions.Clear();
        _captions.AddRange(captions);
        _list.Children.Clear();
        if (captions.Count == 0)
        {
            Notice(T("No one is speaking in this recording."));
        }
        else
        {
            Notice(T("Click a text to correct it. Empty ones are left out."));
            for (int i = 0; i < captions.Count; i++)
                _list.Children.Add(CreateRow(i));
        }

        _saveFile.Visibility = captions.Count > 0 ? Visibility.Visible : Visibility.Collapsed;
        Changed?.Invoke();
    }

    private StackPanel CreateRow(int index)
    {
        var caption = _captions[index];
        var time = new TextBlock { Text = TimelineBar.Format(caption.From), FontSize = 12, Margin = new Thickness(2, 0, 0, 4) };
        time.SetResourceReference(TextBlock.ForegroundProperty, "TextFillColorSecondaryBrush");
        var box = new Wpf.Ui.Controls.TextBox { Text = caption.Text, TextWrapping = TextWrapping.Wrap, TextAlignment = TextAlignment.Left, AcceptsReturn = false, ClearButtonEnabled = false, MaxLength = 300 };
        AutomationProperties.SetName(box, string.Format(T("Caption at {0}"), TimelineBar.Format(caption.From)));
        box.GotKeyboardFocus += (_, _) => MomentChosen?.Invoke(_captions[index].From + TimeSpan.FromMilliseconds(50));
        box.TextChanged += (_, _) =>
        {
            _captions[index] = _captions[index] with { Text = box.Text };
            Changed?.Invoke();
        };
        box.PreviewKeyDown += (_, e) =>
        {
            if (e.Key is not (Key.Enter or Key.Return))
                return;
            box.MoveFocus(new TraversalRequest(FocusNavigationDirection.Next));
            e.Handled = true;
        };
        return new StackPanel { Margin = new Thickness(0, 8, 0, 0), Children = { time, box } };
    }

    private void Notice(string text, UIElement? below = null)
    {
        _notice.Children.Clear();
        var line = new TextBlock { Text = text, FontSize = 12, TextWrapping = TextWrapping.Wrap };
        line.SetResourceReference(TextBlock.ForegroundProperty, "TextFillColorSecondaryBrush");
        AutomationProperties.SetLiveSetting(line, AutomationLiveSetting.Polite);
        _notice.Children.Add(line);
        if (below is not null)
            _notice.Children.Add(below);
    }

    private void SaveFile()
    {
        var dialog = new Microsoft.Win32.SaveFileDialog
        {
            FileName = Path.GetFileNameWithoutExtension(_recording) + ".srt",
            InitialDirectory = Path.GetDirectoryName(_recording),
            Filter = "SubRip (*.srt)|*.srt",
        };
        if (dialog.ShowDialog(Window.GetWindow(this)) != true || ForResult is not { } captions)
            return;

        try
        {
            File.WriteAllText(dialog.FileName, CaptionTrack.ToSrt(captions()));
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            ToastWindow.ShowError("Save failed", ex.Message);
        }
    }
}

/// <summary>Draws a caption over the preview, the way it will look in the recording.</summary>
internal sealed class CaptionPreview : FrameworkElement
{
    private string? _text;

    public CaptionPreview() => LocalizationService.SetIsLeftToRight(this, true);

    public System.Drawing.Size Video { get; set; }

    public string? Text
    {
        get => _text;
        set
        {
            if (_text == value)
                return;
            _text = value;
            InvalidateVisual();
        }
    }

    protected override void OnRender(DrawingContext drawing)
    {
        if (string.IsNullOrWhiteSpace(_text) || Video.Width < 1 || Video.Height < 1 || ActualWidth < 1 || ActualHeight < 1)
            return;

        var layout = CaptionTrack.Arrange(_text, Video);
        double scale = Math.Min(ActualWidth / Video.Width, ActualHeight / Video.Height);
        drawing.PushTransform(new TranslateTransform((ActualWidth - Video.Width * scale) / 2, (ActualHeight - Video.Height * scale) / 2));
        drawing.PushTransform(new ScaleTransform(scale, scale));
        double radius = layout.FontSize * 0.35;
        drawing.DrawRoundedRectangle(new SolidColorBrush(System.Windows.Media.Color.FromArgb(199, 15, 15, 16)), null, new Rect(layout.Box.X, layout.Box.Y, layout.Box.Width, layout.Box.Height), radius, radius);
        var typeface = new Typeface(new System.Windows.Media.FontFamily("Segoe UI"), FontStyles.Normal, FontWeights.SemiBold, FontStretches.Normal);
        for (int i = 0; i < layout.Lines.Length; i++)
        {
            var line = new FormattedText(layout.Lines[i], System.Globalization.CultureInfo.CurrentUICulture, System.Windows.FlowDirection.LeftToRight, typeface, layout.FontSize, Brushes.White, VisualTreeHelper.GetDpi(this).PixelsPerDip);
            drawing.DrawText(line, new System.Windows.Point(layout.Box.X + (layout.Box.Width - line.Width) / 2, layout.Middle(i) - line.Height / 2));
        }

        drawing.Pop();
        drawing.Pop();
    }
}
