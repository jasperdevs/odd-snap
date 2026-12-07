using System.Drawing;
using System.Drawing.Drawing2D;
using System.Windows;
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
                RefreshThemeOnUiThread();
        };
        SystemEvents.UserPreferenceChanged += _themePreferenceHandler;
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
        System.Windows.Media.Imaging.BitmapSource? Icon(string id) => FluentIcons.RenderWpf(id, iconColor, 32);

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

    /// <summary>In its own colors with the tile around it, which stands out on dark and light taskbars alike.</summary>
    private static Icon CreateDefaultIcon()
    {
        using var stream = Application.GetResourceStream(new Uri("pack://application:,,,/Assets/oddsnap.ico", UriKind.Absolute)).Stream;
        return new Icon(stream, SystemInformation.SmallIconSize);
    }

    private static Icon CreateRecordingIcon()
    {
        using var icon = CreateDefaultIcon();
        using var bmp = icon.ToBitmap();
        using (var g = Graphics.FromImage(bmp))
        {
            g.SmoothingMode = SmoothingMode.AntiAlias;
            int d = Math.Max(8, bmp.Width / 3);
            int x = bmp.Width - d - 1, y = bmp.Height - d - 1;
            using var white = new SolidBrush(Color.White);
            g.FillEllipse(white, x - 1, y - 1, d + 2, d + 2);
            using var red = new SolidBrush(Color.FromArgb(239, 68, 68));
            g.FillEllipse(red, x, y, d, d);
        }
        return CreateOwnedIcon(bmp);
    }

    private void RefreshThemeOnUiThread()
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
                    new Action(Theme.OnSystemThemeChanged),
                    System.Windows.Threading.DispatcherPriority.Background);
            }
            catch (InvalidOperationException ex)
            {
                AppDiagnostics.LogWarning("tray.theme-refresh-post", ex.Message, ex);
            }
            return;
        }

        Theme.OnSystemThemeChanged();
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
