using System.IO;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using OddSnap.Helpers;
using OddSnap.Services;
using Wpf.Ui.Controls;
using Button = Wpf.Ui.Controls.Button;
using HorizontalAlignment = System.Windows.HorizontalAlignment;
using Orientation = System.Windows.Controls.Orientation;
using TextBlock = System.Windows.Controls.TextBlock;

namespace OddSnap.UI;

/// <summary>Saves a copy of a capture that fits into a limit, like the one for a message or an email.</summary>
internal sealed class ShrinkWindow : Window
{
    private readonly string _path;
    private readonly bool _recording;
    private readonly long _size;
    private readonly Wpf.Ui.Controls.TextBox _limit = new() { ClearButtonEnabled = false, MaxLength = 6, Width = 96 };
    private readonly TextBlock _status = new() { FontSize = 13, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(24, 12, 24, 0), MinHeight = 36 };
    private readonly Button _save;
    private readonly StackPanel _choices;
    private readonly CancellationTokenSource _closing = new();

    /// <summary>The smaller copy, once there is one.</summary>
    public string? ResultPath { get; private set; }

    public ShrinkWindow(string path, bool recording)
    {
        _path = path;
        _recording = recording;
        _size = new FileInfo(path).Length;
        Title = T("Make smaller");
        Width = 440;
        SizeToContent = SizeToContent.Height;
        ResizeMode = ResizeMode.NoResize;
        WindowStartupLocation = WindowStartupLocation.CenterScreen;
        FontFamily = UiChrome.UiFontFamily;
        SetResourceReference(BackgroundProperty, "SolidBackgroundFillColorBaseBrush");
        SetResourceReference(ForegroundProperty, "TextFillColorPrimaryBrush");

        var now = new TextBlock { Text = string.Format(T("It is {0} now. Make it fit into:"), FileSizes.Format(_size)), FontSize = 14, Margin = new Thickness(24, 20, 24, 12) };
        AutomationProperties.SetName(_limit, T("Megabytes"));
        _limit.TextChanged += (_, _) => Update();
        var presets = new WrapPanel { Margin = new Thickness(0, 0, 0, 8) };
        foreach (int megabytes in FileSizes.Megabytes.Where(size => size * 1_000_000L < _size))
        {
            var preset = new Button { Content = $"{megabytes} MB", MinWidth = 64, Margin = new Thickness(0, 0, 6, 6), HorizontalContentAlignment = HorizontalAlignment.Center };
            preset.Click += (_, _) => _limit.Text = megabytes.ToString(System.Globalization.CultureInfo.CurrentCulture);
            presets.Children.Add(preset);
        }

        var own = new StackPanel { Orientation = Orientation.Horizontal, Children = { _limit, new TextBlock { Text = "MB", VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(8, 0, 0, 0) } } };
        _choices = new StackPanel { Margin = new Thickness(24, 0, 24, 0), Children = { presets, own } };
        _status.SetResourceReference(TextBlock.ForegroundProperty, "TextFillColorSecondaryBrush");
        AutomationProperties.SetLiveSetting(_status, AutomationLiveSetting.Polite);

        _save = new Button { Content = T("Save as new"), Appearance = ControlAppearance.Primary, MinWidth = 112, IsDefault = true, Margin = new Thickness(8, 0, 0, 0) };
        _save.Click += async (_, _) => await SaveAsync();
        var cancel = new Button { Content = T("Cancel"), MinWidth = 112, IsCancel = true };
        cancel.Click += (_, _) => Close();
        var footer = new Border
        {
            Padding = new Thickness(24, 16, 24, 16),
            Margin = new Thickness(0, 8, 0, 0),
            BorderThickness = new Thickness(0, 1, 0, 0),
            Child = new StackPanel { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Right, Children = { cancel, _save } },
        };
        footer.SetResourceReference(Border.BorderBrushProperty, "DividerStrokeColorDefaultBrush");
        var layout = new StackPanel { Children = { now, _choices, _status, footer } };
        Content = layout;

        double start = FileSizes.Megabytes.LastOrDefault(size => size <= 10 && size * 1_000_000L < _size) is > 0 and var fits ? fits : Math.Max(0.01, Math.Round(_size / 2_000_000d, 2));
        _limit.Text = start.ToString("0.##", System.Globalization.CultureInfo.CurrentCulture);
        Loaded += (_, _) => { _limit.Focus(); _limit.SelectAll(); };
        Closing += (_, _) => _closing.Cancel();
        OddSnapUiCaptureVisibility.Track(this);
        WindowReveal.ShowWhenDrawn(this);
        UiScale.ApplyToWindow(this, layout, scaleWindowBounds: false);
        SourceInitialized += (_, _) =>
        {
            var hwnd = new System.Windows.Interop.WindowInteropHelper(this).Handle;
            Native.Dwm.TrySetImmersiveDarkMode(hwnd, Theme.IsDark);
            Native.Dwm.TryBlendTitleBar(hwnd, Theme.Contrast is null && TryFindResource("SolidBackgroundFillColorBaseBrush") is System.Windows.Media.SolidColorBrush background
                ? background.Color
                : null);
        };
        Update();
    }

    private static string T(string text) => LocalizationService.Translate(text);

    private long? Read() =>
        double.TryParse(_limit.Text, System.Globalization.NumberStyles.Float, System.Globalization.CultureInfo.CurrentCulture, out double megabytes) && megabytes >= 0.01 && megabytes * 1_000_000 < _size
            ? (long)(megabytes * 1_000_000)
            : null;

    private void Update()
    {
        _save.IsEnabled = Read() is not null;
        _status.Text = _recording
            ? T("It gets a lower quality first, then fewer pixels if that is not enough.")
            : T("It becomes a JPEG if needed, with fewer pixels if that is not enough.");
    }

    private async Task SaveAsync()
    {
        if (Read() is not { } limit)
            return;

        _save.IsEnabled = _choices.IsEnabled = false;
        _status.Text = T("Saving...");
        var progress = new Progress<double>(done => _status.Text = string.Format(T("Saving, {0}%"), (int)(done * 100)));
        try
        {
            ResultPath = await Task.Run(() => _recording ? ShrinkRecording(limit, progress) : ShrinkPicture(limit));
            Close();
        }
        catch (OperationCanceledException)
        {
            // Closed meanwhile.
        }
        catch (Exception ex)
        {
            if (ex is not RecordingTooLongException)
                AppDiagnostics.LogError("shrink", ex);
            _save.IsEnabled = _choices.IsEnabled = true;
            _status.Text = ex.Message;
        }
    }

    private string NewPath(string extension) =>
        CaptureSavePath.GetAvailablePath(Path.Combine(Path.GetDirectoryName(_path)!, $"{Path.GetFileNameWithoutExtension(_path)}-small{extension}"));

    private string ShrinkRecording(long limit, IProgress<double> progress)
    {
        var info = RecordingExporter.Read(_path) ?? throw new InvalidDataException(T("OddSnap could not open this recording."));
        string path = NewPath(Path.GetExtension(_path));
        RecordingExporter.Export(_path, path, new RecordingExporter.Plan(RecordingTimeline.Whole(info.Duration), [], limit), progress, _closing.Token);
        return path;
    }

    private string ShrinkPicture(long limit)
    {
        using var picture = BitmapPerf.LoadDetached(_path);
        var (file, extension) = ImageFitter.Fit(picture, limit);
        _closing.Token.ThrowIfCancellationRequested();
        string path = NewPath(extension);
        File.WriteAllBytes(path, file);
        return path;
    }
}
