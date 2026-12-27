using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using OddSnap.Models;
using OddSnap.Helpers;
using OddSnap.Services;

namespace OddSnap.UI;

public partial class SettingsWindow
{
    private void UpdateCaptureFormatControls()
    {
        var isJpeg = (CaptureImageFormat)CaptureFormatCombo.SelectedIndex == CaptureImageFormat.Jpeg;
        JpegQualityPanel.Visibility = isJpeg ? Visibility.Visible : Visibility.Collapsed;
    }

    private void SaveHistoryCheck_Changed(object sender, RoutedEventArgs e)
    {
        // Recent captures come from the history, so they need it.
        if (CapturePanelPage.Page is not null)
            ShowRecentCapturesCheck.IsEnabled = SaveHistoryCheck.IsChecked == true;
        if (!IsLoaded || _suppressHistoryPreferenceChange) return;

        var previous = _settingsService.Settings.SaveHistory;
        var selected = SaveHistoryCheck.IsChecked == true;
        UpdateHistoryPreference(
            "settings.save-history",
            "Save capture history",
            previous,
            selected,
            value => _settingsService.Settings.SaveHistory = value,
            value => SaveHistoryCheck.IsChecked = value);
    }

    private void ShowRecentCapturesCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressHistoryPreferenceChange) return;
        UpdateHistoryPreference(
            "settings.recent-captures",
            "Show recent captures after capture",
            _settingsService.Settings.ShowRecentCapturesAfterCapture,
            ShowRecentCapturesCheck.IsChecked == true,
            value => _settingsService.Settings.ShowRecentCapturesAfterCapture = value,
            value => ShowRecentCapturesCheck.IsChecked = value);
    }

    private void OpenEditorAfterCaptureCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressHistoryPreferenceChange) return;
        UpdateHistoryPreference(
            "settings.open-editor-after-capture",
            "Open editor after capture",
            _settingsService.Settings.OpenEditorAfterCapture,
            OpenEditorAfterCaptureCheck.IsChecked == true,
            value => _settingsService.Settings.OpenEditorAfterCapture = value,
            value => OpenEditorAfterCaptureCheck.IsChecked = value);
    }

    private void KeepDrawingsCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressHistoryPreferenceChange) return;
        UpdateHistoryPreference(
            "settings.keep-drawings",
            "Keep drawings changeable",
            _settingsService.Settings.KeepDrawingsChangeable,
            KeepDrawingsCheck.IsChecked == true,
            value => _settingsService.Settings.KeepDrawingsChangeable = value,
            value => KeepDrawingsCheck.IsChecked = value);
        if (!_settingsService.Settings.KeepDrawingsChangeable)
            _ = Task.Run(DrawingStore.Clear);
    }

    private void RecycleClearedFilesCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressHistoryPreferenceChange) return;
        UpdateHistoryPreference(
            "settings.recycle-cleared-files",
            "Also delete the saved files",
            _settingsService.Settings.HistoryRetentionRecyclesFiles,
            RecycleClearedFilesCheck.IsChecked == true,
            value => _settingsService.Settings.HistoryRetentionRecyclesFiles = value,
            value => RecycleClearedFilesCheck.IsChecked = value,
            value => _historyService.RecycleClearedFiles = value);
    }

    private void HistoryRetentionCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded || _suppressHistoryPreferenceChange) return;

        var previous = _settingsService.Settings.HistoryRetention;
        var selected = (HistoryRetentionPeriod)Math.Clamp(HistoryRetentionCombo.SelectedIndex, 0, 4);
        UpdateHistoryPreference(
            "settings.history-retention",
            "History retention",
            previous,
            selected,
            value => _settingsService.Settings.HistoryRetention = value,
            value =>
            {
                HistoryRetentionCombo.SelectedIndex = (int)value;
                _historyService.RetentionPeriod = value;
            },
            value => _historyService.PruneByRetention(value));
    }

    private void UpdateHistoryPreference<T>(
        string diagnosticKey,
        string label,
        T previous,
        T current,
        Action<T> setValue,
        Action<T> restoreUi,
        Action<T>? applySuccess = null)
    {
        try
        {
            setValue(current);
            _settingsService.Save();
            applySuccess?.Invoke(current);
            SetHistoryPreferenceStatus(string.Empty);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError(diagnosticKey, ex);
            setValue(previous);
            try
            {
                _settingsService.Save();
            }
            catch (Exception rollbackEx)
            {
                AppDiagnostics.LogError($"{diagnosticKey}-rollback", rollbackEx);
            }

            _suppressHistoryPreferenceChange = true;
            try
            {
                restoreUi(previous);
            }
            finally
            {
                _suppressHistoryPreferenceChange = false;
            }

            SetHistoryPreferenceStatus(FormatSettingReverted(label));
            ToastWindow.ShowError(
                string.Format(LocalizationService.Translate("{0} failed"), LocalizationService.Translate(label)),
                LocalizationService.Translate("The previous history setting was restored. Check Settings -> Recording and try again.") + "\n" + ex.Message);
        }
    }

    private void SetHistoryPreferenceStatus(string message)
    {
        HistoryPreferenceStatusText.Text = message;
        HistoryPreferenceStatusText.Visibility = string.IsNullOrWhiteSpace(message)
            ? Visibility.Collapsed
            : Visibility.Visible;
    }

    private void MuteSoundsCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressGeneralPreferenceChange) return;

        var previous = _settingsService.Settings.MuteSounds;
        var selected = MuteSoundsCheck.IsChecked == true;
        UpdateGeneralPreference(
            "settings.mute-sounds",
            "Mute sounds",
            previous,
            selected,
            value => _settingsService.Settings.MuteSounds = value,
            value => MuteSoundsCheck.IsChecked = value,
            value => SoundService.Muted = value);
    }

    private void DisableAnimationsCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressGeneralPreferenceChange) return;

        var previous = _settingsService.Settings.DisableAnimations;
        var selected = DisableAnimationsCheck.IsChecked == true;
        UpdateGeneralPreference(
            "settings.disable-animations",
            "Disable animations",
            previous,
            selected,
            value => _settingsService.Settings.DisableAnimations = value,
            value => DisableAnimationsCheck.IsChecked = value,
            value => Motion.Disabled = value);
    }

    private void SoundPackCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded || _suppressGeneralPreferenceChange) return;
        if (SoundPackCombo.SelectedItem is not ComboBoxItem { Tag: string tag } ||
            !Enum.TryParse<SoundPack>(tag, out var selected)) return;

        // Custom needs a file; ask for one (cancelling keeps the current pack).
        if (selected == SoundPack.Custom && string.IsNullOrWhiteSpace(_settingsService.Settings.CustomCaptureSoundPath))
        {
            if (!TryChooseCustomCaptureSound())
            {
                SelectSoundPackInCombo(_settingsService.Settings.SoundPack);
                return;
            }
        }

        UpdateGeneralPreference(
            "settings.sound-pack",
            "Sound pack",
            _settingsService.Settings.SoundPack,
            selected,
            value => _settingsService.Settings.SoundPack = value,
            SelectSoundPackInCombo,
            value =>
            {
                SoundService.SetPack(value);
                UpdateSoundPackUi();
                ShowCaptureSound(play: true);
            });
    }

    private void RecordingFormatCombo_Changed(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded || _suppressRecordingPreferenceChange) return;

        var previous = _settingsService.Settings.RecordingFormat;
        var selected = (RecordingFormat)Math.Clamp(RecordingFormatCombo.SelectedIndex, 0, 3);
        UpdateRecordingPreference(
            "settings.recording-format",
            "Recording format",
            previous,
            selected,
            value => _settingsService.Settings.RecordingFormat = value,
            value =>
            {
                RecordingFormatCombo.SelectedIndex = (int)value;
                SelectRecordingFps(value == RecordingFormat.GIF
                    ? _settingsService.Settings.GifFps
                    : _settingsService.Settings.RecordingFps);
                UpdateRecordingFormatVisibility();
            },
            value =>
            {
                SelectRecordingFps(value == RecordingFormat.GIF
                    ? _settingsService.Settings.GifFps
                    : _settingsService.Settings.RecordingFps);
                UpdateRecordingFormatVisibility();
            });
    }

    private void UpdateRecordingFormatVisibility()
    {
        bool isGif = RecordingFormatCombo.SelectedIndex == 0;
        var videoOnlyVisibility = isGif ? Visibility.Collapsed : Visibility.Visible;
        AudioSettingsLabel.Visibility = videoOnlyVisibility;
        VideoOnlySettings.Visibility = videoOnlyVisibility;
        // GIF and WebM are always made by the processor, and so is everything on Linux and macOS.
        RecordingEncoderCard.Visibility = OperatingSystem.IsWindows() && (RecordingFormat)RecordingFormatCombo.SelectedIndex is RecordingFormat.MP4 or RecordingFormat.MKV
            ? Visibility.Visible
            : Visibility.Collapsed;
    }

    private void RecordingQualityCombo_Changed(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded || _suppressRecordingPreferenceChange) return;

        var previous = _settingsService.Settings.RecordingQuality;
        var selected = (RecordingQuality)Math.Clamp(RecordingQualityCombo.SelectedIndex, 0, 3);
        UpdateRecordingPreference(
            "settings.recording-quality",
            "Recording resolution",
            previous,
            selected,
            value => _settingsService.Settings.RecordingQuality = value,
            value => RecordingQualityCombo.SelectedIndex = (int)value);
    }

    private void RecordingEncoderCombo_Changed(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded || _suppressRecordingPreferenceChange) return;
        if (RecordingEncoderCombo.SelectedItem is not ComboBoxItem { Tag: string tag }) return;

        UpdateRecordingPreference(
            "settings.recording-encoder",
            "Encoder",
            _settingsService.Settings.RecordingEncoder,
            Enum.Parse<RecordingEncoder>(tag),
            value => _settingsService.Settings.RecordingEncoder = value,
            value => SelectComboByTag(RecordingEncoderCombo, value.ToString()));
    }

    private void RecordingFpsCombo_Changed(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded || _suppressRecordingPreferenceChange) return;
        if (RecordingFpsCombo.SelectedItem is not ComboBoxItem item || item.Tag is not string tag)
            return;

        if (!int.TryParse(tag, out int fps))
            return;

        var isGif = _settingsService.Settings.RecordingFormat == RecordingFormat.GIF;
        var previous = isGif ? _settingsService.Settings.GifFps : _settingsService.Settings.RecordingFps;
        UpdateRecordingPreference(
            "settings.recording-fps",
            "Recording FPS",
            previous,
            fps,
            value =>
            {
                if (isGif)
                    _settingsService.Settings.GifFps = value;
                else
                    _settingsService.Settings.RecordingFps = value;
            },
            SelectRecordingFps);
    }

    private void SelectRecordingFps(int fps)
    {
        RecordingFpsCombo.SelectedIndex = fps switch
        {
            15 => 0,
            24 => 1,
            30 => 2,
            60 => 3,
            _ => 2
        };
    }

    private bool _recordingDevicesListed;

    /// <summary>Asking Windows for microphones, speakers and cameras is slow, so only do it for this page.</summary>
    private void ListRecordingDevices()
    {
        if (_recordingDevicesListed || _settingsService is null)
            return;

        _recordingDevicesListed = true;
        _ = PopulateAudioDevicesAsync();
        _ = PopulateWebcamDevicesAsync();
        _ = RefreshFfmpegCardAsync();
    }

    private void FfmpegInstaller_Changed()
        => _ = TryPostToSettingsDispatcher(() =>
        {
            _ = RefreshFfmpegCardAsync();
            RefreshDependenciesIfShown(checkForUpdates: !FfmpegInstaller.IsInstalling);
        }, System.Windows.Threading.DispatcherPriority.Background, "settings.ffmpeg-post");

    private async Task RefreshFfmpegCardAsync()
    {
        bool found = await Task.Run(() => Capture.VideoRecorder.FindFfmpeg() is not null);
        if (_isClosed)
            return;

        FfmpegCard.Visibility = found ? Visibility.Collapsed : Visibility.Visible;
        FfmpegStatusText.Text = LocalizationService.Translate(FfmpegInstaller.IsInstalling
            ? "This can take a minute. You can keep working."
            : "Free, and only needed once. Windows downloads and installs it for you.");
        InstallFfmpegButton.Content = LocalizationService.Translate(FfmpegInstaller.IsInstalling ? "Cancel" : "Install");
    }

    private void InstallFfmpegButton_Click(object sender, RoutedEventArgs e)
    {
        if (FfmpegInstaller.IsInstalling)
            FfmpegInstaller.Cancel();
        else
            _ = FfmpegInstaller.InstallAsync();
    }

    /// <summary>
    /// Windows takes around a tenth of a second for the name of each device, so they are read in the
    /// background; the page shows at once and the lists fill in when they are known.
    /// </summary>
    private async Task PopulateAudioDevicesAsync()
    {
        // Both lists at once: each name is a separate wait on Windows.
        var micsTask = Task.Run(AudioService.GetMicrophones);
        var outputsTask = Task.Run(AudioService.GetDesktopAudioDevices);
        var defaultMicTask = Task.Run(AudioService.GetDefaultMicrophoneId);
        var defaultOutputTask = Task.Run(AudioService.GetDefaultDesktopAudioId);
        await Task.WhenAll(micsTask, outputsTask, defaultMicTask, defaultOutputTask);
        var (mics, outputs, defaultMicId, defaultOutputId) = (micsTask.Result, outputsTask.Result, defaultMicTask.Result, defaultOutputTask.Result);
        if (_isClosed)
            return;

        var wasSuppressed = _suppressRecordingPreferenceChange;
        _suppressRecordingPreferenceChange = true;
        try
        {
            TryLoadSettingsSection("settings.populate-audio-devices", () => PopulateAudioDevices(mics, outputs, defaultMicId, defaultOutputId));
        }
        finally
        {
            _suppressRecordingPreferenceChange = wasSuppressed;
        }
    }

    private void PopulateAudioDevices(
        List<AudioService.AudioDevice> mics, List<AudioService.AudioDevice> outputs, string? defaultMicId, string? defaultOutputId)
    {
        MicDeviceCombo.Items.Clear();
        var preferredMicId = _settingsService.Settings.MicrophoneDeviceId ?? defaultMicId;
        foreach (var mic in mics)
        {
            var item = CreateAudioDeviceItem(mic.Name, mic.Id, "MicrophoneDevice");
            MicDeviceCombo.Items.Add(item);
            if (mic.Id == preferredMicId)
                MicDeviceCombo.SelectedItem = item;
        }
        if (MicDeviceCombo.SelectedIndex < 0 && MicDeviceCombo.Items.Count > 0)
            MicDeviceCombo.SelectedIndex = 0;
        ShowWhetherFound(MicDeviceCombo, MicDeviceText, "Capture audio from the selected input device.", "No microphone found");

        DesktopAudioDeviceCombo.Items.Clear();
        var preferredDesktopAudioId = _settingsService.Settings.DesktopAudioDeviceId ?? defaultOutputId;
        foreach (var dev in outputs)
        {
            var item = CreateAudioDeviceItem(dev.Name, dev.Id, "DesktopAudioDevice");
            DesktopAudioDeviceCombo.Items.Add(item);
            if (dev.Id == preferredDesktopAudioId)
                DesktopAudioDeviceCombo.SelectedItem = item;
        }
        if (DesktopAudioDeviceCombo.SelectedIndex < 0 && DesktopAudioDeviceCombo.Items.Count > 0)
            DesktopAudioDeviceCombo.SelectedIndex = 0;
        ShowWhetherFound(DesktopAudioDeviceCombo, DesktopAudioDeviceText, "Capture system audio from the selected output device.", "No audio output found");
    }

    /// <summary>Says that there is nothing to choose, instead of showing an empty box.</summary>
    private static void ShowWhetherFound(System.Windows.Controls.ComboBox devices, TextBlock description, string text, string noneFound)
    {
        bool any = devices.Items.Count > 0;
        devices.Visibility = any ? Visibility.Visible : Visibility.Collapsed;
        LocalizationService.SetLocalizedText(description, new LocalizedTextSegment(any ? text : noneFound));
    }

    /// <summary>A long name ends in "…" where the box does.</summary>
    private static readonly DataTemplate OneLine = CreateOneLine();

    private static DataTemplate CreateOneLine()
    {
        var text = new FrameworkElementFactory(typeof(TextBlock));
        text.SetBinding(TextBlock.TextProperty, new System.Windows.Data.Binding());
        text.SetValue(TextBlock.TextTrimmingProperty, TextTrimming.CharacterEllipsis);
        var template = new DataTemplate { VisualTree = text };
        template.Seal();
        return template;
    }

    private static ComboBoxItem CreateAudioDeviceItem(string name, string id, string kind)
    {
        // The device name comes from Windows (it is already localized by the
        // operating system), so it is data: shown as-is and never translated.
        // Only the surrounding prose is localized, via the shared combo helper.
        var item = new ComboBoxItem { Content = name, Tag = id, ContentTemplate = OneLine };
        LocalizationService.SetSkipContentLocalization(item, true);
        SettingsComboSource.Set(item, new SettingsComboItemSource(kind, name));
        ApplySettingsComboItemMetadata(item);
        return item;
    }

    private void RecordMicCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressRecordingPreferenceChange) return;

        var previous = _settingsService.Settings.RecordMicrophone;
        var selected = RecordMicCheck.IsChecked == true;
        UpdateRecordingPreference(
            "settings.record-microphone",
            "Microphone recording",
            previous,
            selected,
            value => _settingsService.Settings.RecordMicrophone = value,
            value => RecordMicCheck.IsChecked = value);
    }

    private void RecordDesktopAudioCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded || _suppressRecordingPreferenceChange) return;

        var previous = _settingsService.Settings.RecordDesktopAudio;
        var selected = RecordDesktopAudioCheck.IsChecked == true;
        UpdateRecordingPreference(
            "settings.record-desktop-audio",
            "Desktop audio recording",
            previous,
            selected,
            value => _settingsService.Settings.RecordDesktopAudio = value,
            value => RecordDesktopAudioCheck.IsChecked = value);
    }

    private void MicDeviceCombo_Changed(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded || _suppressRecordingPreferenceChange) return;
        if (MicDeviceCombo.SelectedItem is not ComboBoxItem item)
            return;

        var previous = _settingsService.Settings.MicrophoneDeviceId;
        var selected = item.Tag as string;
        UpdateRecordingPreference(
            "settings.microphone-device",
            "Microphone device",
            previous,
            selected,
            value => _settingsService.Settings.MicrophoneDeviceId = value,
            SelectMicDeviceById);
    }

    private void DesktopAudioDeviceCombo_Changed(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded || _suppressRecordingPreferenceChange) return;
        if (DesktopAudioDeviceCombo.SelectedItem is not ComboBoxItem item)
            return;

        var previous = _settingsService.Settings.DesktopAudioDeviceId;
        var selected = item.Tag as string;
        UpdateRecordingPreference(
            "settings.desktop-audio-device",
            "Desktop audio device",
            previous,
            selected,
            value => _settingsService.Settings.DesktopAudioDeviceId = value,
            SelectDesktopAudioDeviceById);
    }

    private void UpdateRecordingPreference<T>(
        string diagnosticKey,
        string label,
        T previous,
        T current,
        Action<T> setValue,
        Action<T> restoreUi,
        Action<T>? applySuccessUi = null)
    {
        try
        {
            setValue(current);
            _settingsService.Save();
            SetRecordingPreferenceStatus(string.Empty);
            if (applySuccessUi != null)
            {
                _suppressRecordingPreferenceChange = true;
                try
                {
                    applySuccessUi(current);
                }
                finally
                {
                    _suppressRecordingPreferenceChange = false;
                }
            }
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError(diagnosticKey, ex);
            setValue(previous);
            try
            {
                _settingsService.Save();
            }
            catch (Exception rollbackEx)
            {
                AppDiagnostics.LogError($"{diagnosticKey}-rollback", rollbackEx);
            }

            _suppressRecordingPreferenceChange = true;
            try
            {
                restoreUi(previous);
            }
            finally
            {
                _suppressRecordingPreferenceChange = false;
            }

            SetRecordingPreferenceStatus(FormatSettingReverted(label));
            ToastWindow.ShowError(
                string.Format(LocalizationService.Translate("{0} failed"), LocalizationService.Translate(label)),
                LocalizationService.Translate("The previous recording setting was restored. Check Settings -> Recording and try again.") + "\n" + ex.Message);
        }
    }

    private void SetRecordingPreferenceStatus(string message)
    {
        RecordingPreferenceStatusText.Text = message;
        RecordingPreferenceStatusText.Visibility = string.IsNullOrWhiteSpace(message)
            ? Visibility.Collapsed
            : Visibility.Visible;
    }

    private void SelectMicDeviceById(string? deviceId)
    {
        SelectComboItemByTag(MicDeviceCombo, deviceId);
    }

    private void SelectDesktopAudioDeviceById(string? deviceId)
    {
        SelectComboItemByTag(DesktopAudioDeviceCombo, deviceId);
    }

    private static void SelectComboItemByTag(System.Windows.Controls.ComboBox comboBox, string? tag)
    {
        foreach (var item in comboBox.Items.OfType<ComboBoxItem>())
        {
            if (string.Equals(item.Tag as string, tag, StringComparison.Ordinal))
            {
                comboBox.SelectedItem = item;
                return;
            }
        }

        if (comboBox.Items.Count > 0)
            comboBox.SelectedIndex = 0;
    }

    private void Hyperlink_Navigate(object sender, System.Windows.Navigation.RequestNavigateEventArgs e)
    {
        OpenSupportUrl(e.Uri.AbsoluteUri);
        e.Handled = true;
    }

    private void AboutLink_Click(object sender, RoutedEventArgs e)
    {
        if (sender is FrameworkElement { Tag: string url })
            OpenSupportUrl(url);
    }

    private void Tutorial_Click(object sender, RoutedEventArgs e)
        => new TutorialWindow(_settingsService.Settings) { Owner = this }.ShowDialog();

    private void KoFiSupport_Click(object sender, RoutedEventArgs e) => OpenSupportUrl("https://ko-fi.com/T6T71X9ZAM");

    private void PayPalSupport_Click(object sender, RoutedEventArgs e) => OpenSupportUrl("https://www.paypal.com/paypalme/9KGFX");

    private static bool OpenSupportUrl(string url)
    {
        if (string.IsNullOrWhiteSpace(url))
        {
            ToastWindow.ShowError("Open failed", "No support link is available.");
            return false;
        }

        if (!Uri.TryCreate(url.Trim(), UriKind.Absolute, out var uri) ||
            (uri.Scheme != Uri.UriSchemeHttp && uri.Scheme != Uri.UriSchemeHttps))
        {
            ToastWindow.ShowError("Open failed", "The support link is not a valid web link.");
            return false;
        }

        try
        {
            using var process = System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo
            {
                FileName = uri.AbsoluteUri,
                UseShellExecute = true
            });
            if (process is null)
            {
                ToastWindow.ShowError("Open failed", "Windows did not open the support link. Copy the link from Settings -> About and open it manually.");
                return false;
            }

            return true;
        }
        catch (Exception ex)
        {
            ToastWindow.ShowError(
                "Open failed",
                $"OddSnap could not open the support link. Copy the link from Settings -> About and open it manually.\n{ex.Message}");
            return false;
        }
    }
}
