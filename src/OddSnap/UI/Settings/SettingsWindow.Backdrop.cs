using System.Drawing;
using System.IO;
using System.Windows;
using OddSnap.Helpers;
using OddSnap.Services;

namespace OddSnap.UI;

/// <summary>Capture page: the automatic background.</summary>
public partial class SettingsWindow
{
    private void LoadBackdropSettings()
    {
        AddBackdropCheck.IsChecked = _settingsService.Settings.AddBackdrop;
        BackdropLookCard.Visibility = _settingsService.Settings.AddBackdrop ? Visibility.Visible : Visibility.Collapsed;
    }

    private void AddBackdropCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressGeneralPreferenceChange)
            return;

        UpdateGeneralPreference(
            "settings.add-backdrop",
            "Add a background to screenshots",
            _settingsService.Settings.AddBackdrop,
            AddBackdropCheck.IsChecked == true,
            value =>
            {
                _settingsService.Settings.AddBackdrop = value;
                BackdropLookCard.Visibility = value ? Visibility.Visible : Visibility.Collapsed;
            },
            value => AddBackdropCheck.IsChecked = value);
    }

    private void BackdropLookButton_Click(object sender, RoutedEventArgs e)
    {
        using var sample = GetBackdropSample();
        var window = new BackdropWindow(sample, _settingsService.Settings.Backdrop, "Save") { Owner = this };
        window.ShowDialog();
        if (!window.Accepted)
            return;

        _settingsService.Settings.Backdrop = window.Look;
        _settingsService.Save();
    }

    /// <summary>The newest screenshot shows best what a look will do. Without one, a picture of this window has to do.</summary>
    private Bitmap GetBackdropSample()
    {
        try
        {
            if (_historyService.ImageEntries.FirstOrDefault(entry => File.Exists(entry.FilePath)) is { } last)
                return BitmapPerf.LoadDetached(last.FilePath);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("settings.backdrop-sample", ex.Message, ex);
        }

        var content = (FrameworkElement)Content;
        var picture = new System.Windows.Media.Imaging.RenderTargetBitmap((int)content.ActualWidth, (int)content.ActualHeight, 96, 96, System.Windows.Media.PixelFormats.Pbgra32);
        picture.Render(content);
        using var stream = new MemoryStream();
        var encoder = new System.Windows.Media.Imaging.PngBitmapEncoder { Frames = { System.Windows.Media.Imaging.BitmapFrame.Create(picture) } };
        encoder.Save(stream);
        using var loaded = new Bitmap(stream);
        var result = new Bitmap(loaded.Width, loaded.Height);
        using var g = Graphics.FromImage(result);
        g.Clear(Theme.IsDark ? Color.FromArgb(32, 32, 32) : Color.FromArgb(243, 243, 243));
        g.DrawImage(loaded, 0, 0, loaded.Width, loaded.Height);
        return result;
    }
}
