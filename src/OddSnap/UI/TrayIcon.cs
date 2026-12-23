using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Media.Imaging;
using System.Windows.Forms;
using Microsoft.Win32;
using OddSnap.Helpers;
using OddSnap.Models;
using OddSnap.Services;

namespace OddSnap.UI;

public sealed class TrayIcon : IDisposable
{
    private readonly NotifyIcon _notifyIcon;
    private AppSettings? _settings;
    private Icon? _defaultIcon;
    private Icon? _recordingIcon;
    private readonly UserPreferenceChangedEventHandler _themePreferenceHandler;
    private bool _isShowingRecording;
    private bool _disposed;

    public event Action? OnCapture;
    public event Action? OnFullScreenCapture;
    public event Action? OnOcr;
    public event Action? OnColorPicker;
    public event Action? OnGifRecord;
    public event Action? OnScrollCapture;
    public event Action? OnSettings;
    public event Action? OnHistory;
    public event Action? OnQuit;
    public event Action<string>? OnToolRequested;
    public event Action? OnRecentCaptures;
    public event Action? OnOpenPicture;
    public event Action? OnEditCopied;
    public event Action? OnPinCopied;

    public TrayIcon(AppSettings? settings = null)
    {
        _settings = settings;
        Theme.Refresh();
        _defaultIcon = CreateDefaultIcon();
        _notifyIcon = new NotifyIcon
        {
            Text = GetIdleToolTip(),
            Icon = _defaultIcon,
            Visible = true
        };

        _notifyIcon.MouseClick += (_, e) => HandleMouseClick(e.Button);

        _themePreferenceHandler = (_, e) =>
        {
            if (e.Category is UserPreferenceCategory.Color or UserPreferenceCategory.General or UserPreferenceCategory.VisualStyle or UserPreferenceCategory.Accessibility)
                RefreshTrayIconThemeOnUiThread();
        };
        SystemEvents.UserPreferenceChanged += _themePreferenceHandler;
    }

    /// <summary>A message in Windows' own notifications, without its sound.</summary>
    public void Notify(string title, string text)
    {
        if (_disposed)
            return;

        try
        {
            // Windows Forms always asks for the sound, so its icon is asked for directly.
            const BindingFlags hidden = BindingFlags.Instance | BindingFlags.NonPublic;
            if (typeof(NotifyIcon).GetField("_window", hidden)?.GetValue(_notifyIcon) is NativeWindow { Handle: not 0 } window &&
                typeof(NotifyIcon).GetField("_id", hidden)?.GetValue(_notifyIcon) is { } id &&
                Native.Shell32.ShowNotification(window.Handle, Convert.ToUInt32(id), title, text))
                return;
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("tray.notify", ex.Message, ex);
        }

        _notifyIcon.ShowBalloonTip(5000, title, text, ToolTipIcon.None);
    }

    public void UpdateSettings(AppSettings? settings)
    {
        if (_disposed)
            return;

        _settings = settings;
        RefreshLocalization();
    }

    public void UpdateRecordingState(bool isRecording)
    {
        if (_disposed)
            return;

        if (isRecording == _isShowingRecording) return;
        _isShowingRecording = isRecording;
        if (isRecording)
        {
            _recordingIcon ??= CreateRecordingIcon();
            _notifyIcon.Icon = _recordingIcon;
            _notifyIcon.Text = T("OddSnap recording - click to stop, right-click for menu");
        }
        else
        {
            _notifyIcon.Icon = _defaultIcon;
            _notifyIcon.Text = GetIdleToolTip();
        }
    }

    public void RefreshLocalization()
    {
        _notifyIcon.Text = _isShowingRecording
            ? T("OddSnap recording - click to stop, right-click for menu")
            : GetIdleToolTip();

    }

    // Built fresh each time so the record item, hotkey hints, and language are always current.
    private TrayMenu BuildMenu()
    {
        Theme.Refresh();
        var menu = new TrayMenu();
        bool isRec = Capture.RecordingForm.Current != null;
        var iconColor = Theme.IsDark ? Color.FromArgb(235, 255, 255, 255) : Color.FromArgb(230, 0, 0, 0);
        System.Windows.Media.ImageSource? Icon(string id) => FluentIcons.GetImage(id, iconColor);

        foreach (var tool in Helpers.ToolbarLayout.GetOrderedCaptureActions(_settings ?? new AppSettings()))
        {
            var id = tool.Id;
            if (id == "_record" && isRec)
            {
                menu.Add(T("Stop recording"), null, Icon("stopSquare"), () => RequestTool(id));
                bool paused = Capture.RecordingForm.Current?.IsPaused == true;
                menu.Add(T(paused ? "Resume" : "Pause"), null, Icon(paused ? "play" : "pause"), () => Capture.RecordingForm.Current?.RequestTogglePause());
            }
            else
                menu.Add(T(tool.Label), HotkeyHint(id), Icon(Helpers.ToolbarLayout.GetActionIcon(id)), () => RequestTool(id));
        }
        menu.AddSeparator();
        menu.Add(T("Open image..."), null, Icon("addImage"), () => OnOpenPicture?.Invoke());
        if (ClipboardService.HasPicture())
        {
            menu.Add(T("Edit copied image"), null, Icon("edit"), () => OnEditCopied?.Invoke());
            menu.Add(T("Pin copied image"), null, Icon("pin"), () => OnPinCopied?.Invoke());
        }
        menu.AddSeparator();
        menu.Add(T("Settings"), null, Icon("gear"), () => OnSettings?.Invoke());
        menu.Add(T("Recent captures"), null, Icon("folder"), () => OnRecentCaptures?.Invoke());
        menu.Add(T("History"), null, Icon("folder"), () => OnHistory?.Invoke());
        menu.AddSeparator();
        menu.Add(T("Quit"), null, Icon("close"), () => OnQuit?.Invoke());
        return menu;
    }

    private void RequestTool(string id)
    {
        if (id == "_record" && Capture.RecordingForm.Current is { } recording)
        {
            recording.RequestStop();
            return;
        }
        if (OnToolRequested is { } requested)
        {
            requested(id);
            return;
        }
        switch (id)
        {
            case "rect": OnCapture?.Invoke(); break;
            case "ocr": OnOcr?.Invoke(); break;
            case "picker": OnColorPicker?.Invoke(); break;
            case "_fullscreen": OnFullScreenCapture?.Invoke(); break;
            case "_scrollCapture": OnScrollCapture?.Invoke(); break;
            case "_record": OnGifRecord?.Invoke(); break;
        }
    }

    private void HandleMouseClick(MouseButtons button)
    {
        if (button == MouseButtons.Left && Capture.RecordingForm.Current != null)
        {
            Capture.RecordingForm.Current.RequestStop();
            return;
        }

        switch (button)
        {
            case MouseButtons.Left:
                ExecuteLeftClickAction();
                break;
            case MouseButtons.Middle:
                OnHistory?.Invoke();
                break;
            case MouseButtons.Right:
                ShowMenu();
                break;
        }
    }

    private void ExecuteLeftClickAction()
    {
        switch (GetLeftClickAction(_settings))
        {
            case TrayIconAction.History:
                OnHistory?.Invoke();
                break;
            case TrayIconAction.FullScreenCapture:
                OnFullScreenCapture?.Invoke();
                break;
            case TrayIconAction.Record:
                OnGifRecord?.Invoke();
                break;
            case TrayIconAction.ScrollCapture:
                OnScrollCapture?.Invoke();
                break;
            case TrayIconAction.Settings:
                OnSettings?.Invoke();
                break;
            case TrayIconAction.Menu:
                ShowMenu();
                break;
            case TrayIconAction.None:
                break;
            default:
                OnCapture?.Invoke();
                break;
        }
    }

    internal static TrayIconAction GetLeftClickAction(AppSettings? settings) =>
        settings is not null && Enum.IsDefined(settings.TrayLeftClickAction)
            ? settings.TrayLeftClickAction
            : TrayIconAction.AreaCapture;

    private string GetIdleToolTip() => GetLeftClickAction(_settings) switch
    {
        TrayIconAction.History => T("OddSnap - Click for history, right-click for menu"),
        TrayIconAction.FullScreenCapture => T("OddSnap - Click for full screen capture, right-click for menu"),
        TrayIconAction.Record => T("OddSnap - Click to record, right-click for menu"),
        TrayIconAction.ScrollCapture => T("OddSnap - Click for scroll capture, right-click for menu"),
        TrayIconAction.Settings => T("OddSnap - Click for settings, right-click for menu"),
        TrayIconAction.Menu => T("OddSnap - Click for menu"),
        TrayIconAction.None => T("OddSnap - Right-click for menu"),
        _ => T("OddSnap - Click to capture, right-click for menu")
    };

    private string? HotkeyHint(string toolId)
    {
        if (_settings == null) return null;
        var (mod, key) = _settings.GetToolHotkey(toolId);
        if (key == 0) return null;
        var parts = new System.Text.StringBuilder();
        if ((mod & Native.User32.MOD_CONTROL) != 0) parts.Append("Ctrl+");
        if ((mod & Native.User32.MOD_ALT) != 0) parts.Append("Alt+");
        if ((mod & Native.User32.MOD_SHIFT) != 0) parts.Append("Shift+");
        if ((mod & Native.User32.MOD_WIN) != 0) parts.Append("Win+");
        var keyName = ((System.Windows.Forms.Keys)key).ToString();
        keyName = keyName switch
        {
            "Oemtilde" or "OemTilde" => "`",
            "OemMinus" => "-",
            "Oemplus" or "OemPlus" => "=",
            "Snapshot" => "PrtSc",
            "Pause" => "Pause",
            "Cancel" => "Break",
            _ => keyName.Replace("Oem", "")
        };
        parts.Append(keyName);
        return parts.ToString();
    }

    private void ShowMenu()
    {
        if (_disposed)
            return;
        BuildMenu().ShowAtCursor();
    }

    private static string T(string text) => LocalizationService.Translate(text);

    // ── Tray icon ────────────────────────────────────────────────

    private static Icon CreateDefaultIcon()
    {
        var tint = IsTrayBackgroundDark() ? Color.White : Color.Black;
        return CreateLogoIcon(tint, recording: false);
    }

    private static Icon CreateRecordingIcon()
    {
        var tint = IsTrayBackgroundDark() ? Color.White : Color.Black;
        return CreateLogoIcon(tint, recording: true);
    }

    private static bool IsTrayBackgroundDark()
    {
        Theme.Refresh();

        try
        {
            using var key = Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
            var value = key?.GetValue("SystemUsesLightTheme");
            if (value is int systemUsesLightTheme)
                return systemUsesLightTheme == 0;
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("tray.theme", "Failed to read the Windows system theme; using the OddSnap app theme.", ex);
        }

        return Theme.IsDark;
    }

    private static Icon CreateLogoIcon(Color tint, bool recording)
    {
        try
        {
            using var source = LoadLogoBitmap();
            using var mono = CreateTintedLogoBitmap(source, tint);
            var icon = CreateOwnedIcon(mono);
            return recording ? OverlayRecordingDot(icon) : icon;
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("tray.icon", "Failed to render the OddSnap tray icon; using the fallback icon.", ex);
            return CreateFallbackIcon(recording, tint);
        }
    }

    private static Bitmap LoadLogoBitmap()
    {
        var info = Application.GetResourceStream(new Uri("pack://application:,,,/Assets/oddsnap_square.png", UriKind.Absolute));
        if (info == null)
            throw new InvalidOperationException("OddSnap logo resource was not found.");

        using var stream = info.Stream;
        // Windows shows it at 16 to 48 pixels. An icon of the picture's full size takes long to make, and 4 MB.
        var frame = new BitmapImage();
        frame.BeginInit();
        frame.CacheOption = BitmapCacheOption.OnLoad;
        frame.DecodePixelWidth = 64;
        frame.StreamSource = stream;
        frame.EndInit();
        var stride = frame.PixelWidth * 4;
        var pixels = new byte[stride * frame.PixelHeight];
        var converted = new FormatConvertedBitmap(frame, System.Windows.Media.PixelFormats.Bgra32, null, 0);
        converted.CopyPixels(pixels, stride, 0);

        var bitmap = new Bitmap(frame.PixelWidth, frame.PixelHeight, System.Drawing.Imaging.PixelFormat.Format32bppArgb);
        try
        {
            var rect = new Rectangle(0, 0, bitmap.Width, bitmap.Height);
            var data = bitmap.LockBits(rect, ImageLockMode.WriteOnly, PixelFormat.Format32bppArgb);
            try
            {
                Marshal.Copy(pixels, 0, data.Scan0, pixels.Length);
            }
            finally
            {
                bitmap.UnlockBits(data);
            }

            return bitmap;
        }
        catch
        {
            bitmap.Dispose();
            throw;
        }
    }

    private static Bitmap CreateTintedLogoBitmap(Bitmap source, Color tint)
    {
        var tinted = new Bitmap(source.Width, source.Height, PixelFormat.Format32bppArgb);
        var rect = new Rectangle(0, 0, source.Width, source.Height);
        BitmapData? sourceData = null;
        BitmapData? tintedData = null;
        var row = new byte[source.Width * 4];

        try
        {
            sourceData = source.LockBits(rect, ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
            tintedData = tinted.LockBits(rect, ImageLockMode.WriteOnly, PixelFormat.Format32bppArgb);

            for (int y = 0; y < source.Height; y++)
            {
                Marshal.Copy(IntPtr.Add(sourceData.Scan0, y * sourceData.Stride), row, 0, row.Length);
                for (int x = 0; x < source.Width; x++)
                {
                    int i = x * 4;
                    row[i] = tint.B;
                    row[i + 1] = tint.G;
                    row[i + 2] = tint.R;
                }
                Marshal.Copy(row, 0, IntPtr.Add(tintedData.Scan0, y * tintedData.Stride), row.Length);
            }

            return tinted;
        }
        catch
        {
            tinted.Dispose();
            throw;
        }
        finally
        {
            if (sourceData is not null)
                source.UnlockBits(sourceData);
            if (tintedData is not null)
                tinted.UnlockBits(tintedData);
        }
    }

    private static Icon OverlayRecordingDot(Icon baseIcon)
    {
        using var baseBmp = baseIcon.ToBitmap();
        using var bmp = new Bitmap(baseBmp.Width, baseBmp.Height);
        using (var g = Graphics.FromImage(bmp))
        {
            g.DrawImage(baseBmp, 0, 0);
            g.SmoothingMode = SmoothingMode.AntiAlias;
            int d = Math.Max(8, bmp.Width / 3);
            int x = bmp.Width - d - 1, y = bmp.Height - d - 1;
            using var white = new SolidBrush(Color.White);
            g.FillEllipse(white, x - 1, y - 1, d + 2, d + 2);
            using var red = new SolidBrush(Color.FromArgb(239, 68, 68));
            g.FillEllipse(red, x, y, d, d);
        }
        var result = CreateOwnedIcon(bmp);
        baseIcon.Dispose();
        return result;
    }

    private static Icon CreateFallbackIcon(bool recording, Color strokeColor)
    {
        using var bmp = new Bitmap(32, 32);
        using (var g = Graphics.FromImage(bmp))
        {
            g.Clear(Color.FromArgb(0, 0, 0, 0));
            using var pen = new Pen(strokeColor, 3f);
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.DrawLine(pen, 6, 4, 16, 16);
            g.DrawLine(pen, 26, 4, 16, 16);
            g.DrawLine(pen, 16, 16, 16, 28);
            if (recording)
            {
                using var halo = new SolidBrush(strokeColor);
                g.FillEllipse(halo, 20, 21, 12, 12);
                using var red = new SolidBrush(Color.FromArgb(239, 68, 68));
                g.FillEllipse(red, 21, 22, 10, 10);
            }
        }
        return CreateOwnedIcon(bmp);
    }

    private void RefreshAppTheme()
    {
        Theme.OnSystemThemeChanged();
        RefreshTrayIconTheme();
    }

    private void RefreshTrayIconTheme()
    {
        if (_disposed)
            return;

        _defaultIcon?.Dispose();
        _recordingIcon?.Dispose();
        _defaultIcon = CreateDefaultIcon();
        _recordingIcon = null;
        _notifyIcon.Icon = _isShowingRecording ? (_recordingIcon = CreateRecordingIcon()) : _defaultIcon;
    }

    private void RefreshTrayIconThemeOnUiThread()
    {
        if (_disposed)
            return;

        var dispatcher = System.Windows.Application.Current?.Dispatcher;
        if (dispatcher is not null && (dispatcher.HasShutdownStarted || dispatcher.HasShutdownFinished))
            return;

        if (dispatcher is not null && !dispatcher.CheckAccess())
        {
            try
            {
                _ = dispatcher.BeginInvoke(
                    new Action(RefreshAppTheme),
                    System.Windows.Threading.DispatcherPriority.Background);
            }
            catch (InvalidOperationException ex)
            {
                AppDiagnostics.LogWarning("tray.theme-refresh-post", ex.Message, ex);
            }
            return;
        }

        RefreshAppTheme();
    }

    private static Icon CreateOwnedIcon(Bitmap bitmap)
    {
        var handle = bitmap.GetHicon();
        try
        {
            return (Icon)Icon.FromHandle(handle).Clone();
        }
        finally
        {
            Native.User32.DestroyIcon(handle);
        }
    }

    public void Dispose()
    {
        if (_disposed)
            return;

        _disposed = true;
        SystemEvents.UserPreferenceChanged -= _themePreferenceHandler;
        _notifyIcon.Visible = false;
        _notifyIcon.Dispose();
        _defaultIcon?.Dispose();
        _recordingIcon?.Dispose();
    }
}
