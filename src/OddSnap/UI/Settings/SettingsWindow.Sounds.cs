using System.IO;
using System.Windows;
using OddSnap.Services;

namespace OddSnap.UI;

/// <summary>General page: custom capture sound (an audio file used instead of the pack's sound).</summary>
public partial class SettingsWindow
{
    private const string AudioFileFilter =
        "Audio files (*.wav;*.mp3;*.m4a;*.wma;*.flac;*.aac;*.ogg)|*.wav;*.mp3;*.m4a;*.wma;*.flac;*.aac;*.ogg|All files (*.*)|*.*";

    private void UpdateCustomCaptureSoundUi()
    {
        var path = _settingsService.Settings.CustomCaptureSoundPath;
        bool custom = !string.IsNullOrWhiteSpace(path);
        CustomCaptureSoundText.Text = custom
            ? Path.GetFileName(path)
            : LocalizationService.Translate("Uses the sound pack.");
        ResetCaptureSoundButton.Visibility = custom ? Visibility.Visible : Visibility.Collapsed;
    }

    private void ChooseCaptureSoundButton_Click(object sender, RoutedEventArgs e)
    {
        var dialog = new Microsoft.Win32.OpenFileDialog
        {
            Title = LocalizationService.Translate("Choose a capture sound"),
            Filter = AudioFileFilter,
            CheckFileExists = true,
        };
        if (dialog.ShowDialog(this) != true)
            return;

        // Check the file decodes before saving it, so a bad file never silences captures.
        try
        {
            _ = SoundService.LoadSoundFile(dialog.FileName);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("settings.custom-capture-sound", $"Could not read {dialog.FileName}.", ex);
            ToastWindow.ShowError(
                "Sound not supported",
                "OddSnap could not play this file. Try a WAV, MP3, M4A, WMA or FLAC file.");
            return;
        }

        SetCustomCaptureSound(dialog.FileName);
        SoundService.TryPreviewSoundFile(dialog.FileName);
    }

    private void ResetCaptureSoundButton_Click(object sender, RoutedEventArgs e)
    {
        SetCustomCaptureSound(null);
        SoundService.PlayCaptureSound();
    }

    private void PreviewCaptureSoundButton_Click(object sender, RoutedEventArgs e)
    {
        var path = _settingsService.Settings.CustomCaptureSoundPath;
        if (string.IsNullOrWhiteSpace(path) || !SoundService.TryPreviewSoundFile(path))
            SoundService.PlayCaptureSound();
    }

    private void SetCustomCaptureSound(string? path)
    {
        UpdateGeneralPreference(
            "settings.custom-capture-sound",
            "Capture sound",
            _settingsService.Settings.CustomCaptureSoundPath,
            path,
            value => _settingsService.Settings.CustomCaptureSoundPath = value,
            _ => UpdateCustomCaptureSoundUi(),
            value =>
            {
                SoundService.SetCustomCaptureSound(value);
                UpdateCustomCaptureSoundUi();
            });
    }
}
