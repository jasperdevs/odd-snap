using System.Drawing;
using OddSnap.Helpers;
using OddSnap.Models;
using OddSnap.Services;

namespace OddSnap.UI;

/// <summary>The icon next to the clock: what it does. How it gets there is up to the system.</summary>
public sealed partial class TrayIcon : IDisposable
{
    private AppSettings? _settings;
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

    public void UpdateSettings(AppSettings? settings)
    {
        if (_disposed)
            return;

        _settings = settings;
        RefreshLocalization();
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

    private static string T(string text) => LocalizationService.Translate(text);
}
