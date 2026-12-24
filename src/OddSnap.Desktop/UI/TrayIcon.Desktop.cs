using Avalonia.Controls;
using OddSnap.Models;
using OddSnap.Services;
using SkiaSharp;
using AvaloniaTray = Avalonia.Controls.TrayIcon;

namespace OddSnap.UI;

/// <summary>In the menu bar on macOS, and in the panel on Linux, with the menu of the system.</summary>
public sealed partial class TrayIcon
{
    private readonly AvaloniaTray _icon = new();
    private readonly NativeMenu _menu = new();

    public TrayIcon(AppSettings? settings = null)
    {
        _settings = settings;
        MacOSProperties.SetIsTemplateIcon(_icon, true);
        _icon.Clicked += (_, _) => HandleClick();
        _icon.Menu = _menu;
        // Asked for right before it opens, where the system says so. It is also kept up to date for the ones that don't.
        _menu.NeedsUpdate += (_, _) => FillMenu();
        Refresh();
        _icon.IsVisible = true;
        // It only exists as one of the application.
        AvaloniaTray.SetIcons(Avalonia.Application.Current!, [_icon]);
        Toolkit.Desktop.Current.LookChanged += LookChanged;
    }

    /// <summary>A message in the notifications of the system.</summary>
    public void Notify(string title, string text)
    {
        if (!_disposed)
            Toolkit.Desktop.Current.Notify(title, text);
    }

    public void UpdateRecordingState(bool isRecording)
    {
        if (_disposed || isRecording == _isShowingRecording)
            return;
        _isShowingRecording = isRecording;
        Refresh();
    }

    public void RefreshLocalization() => Refresh();

    private void Refresh()
    {
        _icon.ToolTipText = _isShowingRecording ? T("OddSnap recording - click to stop, right-click for menu") : GetIdleToolTip();
        _icon.Icon = DrawIcon(_isShowingRecording);
        FillMenu();
    }

    private void FillMenu() => BuildMenu().PutInto(_menu);
    private void ShowMenu() => FillMenu(); // the system opens it

    private void HandleClick()
    {
        if (Capture.RecordingForm.Current is { } recording)
            recording.RequestStop();
        else
            ExecuteLeftClickAction();
    }

    private void LookChanged() => System.Windows.Application.Current?.Dispatcher.BeginInvoke(() =>
    {
        if (_disposed)
            return;
        Theme.OnSystemThemeChanged();
        Refresh();
    });

    private static WindowIcon DrawIcon(bool recording)
    {
        // The menu bar of macOS colors it by itself. The panel of GNOME is always dark.
        bool dark = Toolkit.Desktop.Current.IsDark || (Environment.GetEnvironmentVariable("XDG_CURRENT_DESKTOP") ?? "").Contains("GNOME", StringComparison.OrdinalIgnoreCase);
        const int size = 64;
        using var stream = System.Windows.Application.GetResourceStream(new Uri("pack://application:,,,/Assets/oddsnap_square.png", UriKind.Absolute)).Stream;
        using var logo = SKImage.FromEncodedData(stream);
        using var surface = SKSurface.Create(new SKImageInfo(size, size, SKColorType.Rgba8888, SKAlphaType.Premul));
        using var tint = new SKPaint { IsAntialias = true, ColorFilter = SKColorFilter.CreateBlendMode(dark && !OperatingSystem.IsMacOS() ? SKColors.White : SKColors.Black, SKBlendMode.SrcIn) };
        surface.Canvas.DrawImage(logo, new SKRect(0, 0, size, size), new SKSamplingOptions(SKCubicResampler.Mitchell), tint);
        if (recording)
        {
            using var clear = new SKPaint { IsAntialias = true, BlendMode = SKBlendMode.Clear };
            using var dot = new SKPaint { IsAntialias = true, Color = new SKColor(239, 68, 68) };
            surface.Canvas.DrawCircle(size - 13, size - 13, 13, clear);
            surface.Canvas.DrawCircle(size - 13, size - 13, 10, dot);
        }

        using var picture = surface.Snapshot();
        using var data = picture.Encode(SKEncodedImageFormat.Png, 100);
        return new WindowIcon(new MemoryStream(data.ToArray()));
    }

    public void Dispose()
    {
        if (_disposed)
            return;
        _disposed = true;
        Toolkit.Desktop.Current.LookChanged -= LookChanged;
        _icon.IsVisible = false;
        AvaloniaTray.GetIcons(Avalonia.Application.Current!)?.Remove(_icon);
        _icon.Dispose();
    }
}
