using System.IO;
using System.Windows;
using System.Windows.Threading;
using OddSnap.Models;
using OddSnap.Services;

namespace OddSnap.UI;

/// <summary>General page: sound pack, including the Custom pack (the user's own capture sound).</summary>
public partial class SettingsWindow
{
    internal static string AudioFileFilter =>
        $"{LocalizationService.Translate("Audio files")} (*.wav;*.mp3;*.m4a;*.wma;*.flac;*.aac)|*.wav;*.mp3;*.m4a;*.wma;*.flac;*.aac|{LocalizationService.Translate("All files")} (*.*)|*.*";

    private void FastCaptureCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressGeneralPreferenceChange) return;
        UpdateGeneralPreference(
            "settings.fast-capture",
            "Fast capture",
            _settingsService.Settings.FastCapture,
            FastCaptureCheck.IsChecked == true,
            value => _settingsService.Settings.FastCapture = value,
            value => FastCaptureCheck.IsChecked = value);
    }

    private void WriteDiagnosticLogsCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressGeneralPreferenceChange) return;
        UpdateGeneralPreference(
            "settings.diagnostic-logs",
            "Diagnostic logs",
            _settingsService.Settings.WriteDiagnosticLogs,
            WriteDiagnosticLogsCheck.IsChecked == true,
            value => _settingsService.Settings.WriteDiagnosticLogs = value,
            value => WriteDiagnosticLogsCheck.IsChecked = value,
            value => AppDiagnostics.Enabled = value);
    }

    private void SelectSoundPackInCombo(SoundPack pack)
    {
        var previous = _suppressGeneralPreferenceChange;
        _suppressGeneralPreferenceChange = true;
        try
        {
            SelectComboByTag(SoundPackCombo, pack.ToString());
        }
        finally
        {
            _suppressGeneralPreferenceChange = previous;
        }
    }

    private void UpdateSoundPackUi()
    {
        var path = _settingsService.Settings.CustomCaptureSoundPath;
        bool custom = _settingsService.Settings.SoundPack == SoundPack.Custom && !string.IsNullOrWhiteSpace(path);
        SoundPackDescription.Text = custom
            ? Path.GetFileName(path)
            : LocalizationService.Translate("Choose the sounds OddSnap plays.");
        ChooseCaptureSoundButton.Visibility = custom ? Visibility.Visible : Visibility.Collapsed;
        ShowCaptureSound(play: false);
    }

    private int _soundShown;

    /// <summary>Reading a file takes a moment, and another sound may be chosen meanwhile.</summary>
    private async void ShowCaptureSound(bool play)
    {
        int shown = ++_soundShown;
        var path = _settingsService.Settings.CustomCaptureSoundPath;
        try
        {
            var wav = await Task.Run(() => SoundService.GetCaptureSound(path));
            if (shown != _soundShown)
                return;
            CaptureSoundWave.Show(wav);
            if (!play)
                return;
            SoundService.Preview(wav);
            CaptureSoundWave.Play(SoundService.GetLength(wav));
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("settings.sound-wave", "Could not show the capture sound.", ex);
        }
    }

    private DispatcherTimer? _volumeTimer;

    private void SoundVolumeSlider_ValueChanged(object sender, RoutedPropertyChangedEventArgs<double> e)
    {
        SoundVolumeText.Text = $"{e.NewValue:0}%";
        if (!IsLoaded || _suppressGeneralPreferenceChange) return;

        // Saved and heard once the slider rests, not at every step.
        if (_volumeTimer is null)
        {
            _volumeTimer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(250) };
            _volumeTimer.Tick += (_, _) => SaveSoundVolume(play: true);
            Closed += (_, _) =>
            {
                if (_volumeTimer.IsEnabled)
                    SaveSoundVolume(play: false);
            };
        }

        _volumeTimer.Stop();
        _volumeTimer.Start();
    }

    private void SaveSoundVolume(bool play)
    {
        _volumeTimer?.Stop();
        UpdateGeneralPreference(
            "settings.sound-volume",
            "Sound volume",
            _settingsService.Settings.SoundVolume,
            (int)Math.Round(SoundVolumeSlider.Value),
            value => _settingsService.Settings.SoundVolume = value,
            value => SoundVolumeSlider.Value = value,
            value => SoundService.Volume = value);
        if (play)
            ShowCaptureSound(play: true);
    }

    private void ChooseCaptureSoundButton_Click(object sender, RoutedEventArgs e)
    {
        if (TryChooseCustomCaptureSound())
            ShowCaptureSound(play: true);
    }

    private void PreviewCaptureSoundButton_Click(object sender, RoutedEventArgs e) => ShowCaptureSound(play: true);

    /// <summary>Asks for an audio file and saves it as the custom capture sound. False when cancelled or unreadable.</summary>
    private bool TryChooseCustomCaptureSound()
    {
        var dialog = new Microsoft.Win32.OpenFileDialog
        {
            Title = LocalizationService.Translate("Choose a capture sound"),
            Filter = AudioFileFilter,
            CheckFileExists = true,
        };
        if (dialog.ShowDialog(this) != true)
            return false;

        // Check the file plays before saving it, so a bad file never silences captures.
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
            return false;
        }

        UpdateGeneralPreference(
            "settings.custom-capture-sound",
            "Custom sound",
            _settingsService.Settings.CustomCaptureSoundPath,
            dialog.FileName,
            value => _settingsService.Settings.CustomCaptureSoundPath = value,
            _ => UpdateSoundPackUi(),
            value =>
            {
                SoundService.SetCustomCaptureSound(value);
                UpdateSoundPackUi();
            });
        return true;
    }
}
