using Avalonia.Threading;
using OddSnap.Helpers;
using OddSnap.Toolkit;

namespace OddSnap.Services;

/// <summary>Shortcuts that work in every program.</summary>
public sealed class HotkeyService : IDisposable
{
    private readonly Dictionary<string, IDisposable> _registered = [];

    public event Action? HotkeyPressed, OcrHotkeyPressed, PickerHotkeyPressed, ScanHotkeyPressed, RulerHotkeyPressed, StickerHotkeyPressed, GifHotkeyPressed,
        FullscreenHotkeyPressed, ActiveWindowHotkeyPressed, ScrollCaptureHotkeyPressed, AiRedirectHotkeyPressed, CenterHotkeyPressed, FreeformHotkeyPressed, LastRegionHotkeyPressed,
        PinLastHotkeyPressed, RecentHotkeyPressed, RecordGifHotkeyPressed, ToolbarHotkeyPressed, CopyOnlyHotkeyPressed;

    private bool Register(string name, uint modifiers, uint key, Func<Action?> pressed)
    {
        if (_registered.Remove(name, out var old))
            old.Dispose();
        if (key == 0 || HotkeyFormatter.IsUnsafeModifierlessGlobalHotkey(modifiers, key))
            return true;
        var hotkey = Desktop.Current.RegisterHotkey(modifiers, key, () => Dispatcher.UIThread.Post(() =>
        {
            try
            {
                pressed()?.Invoke();
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogError("hotkey." + name, ex);
            }
        }), name);
        if (hotkey is null)
            return false;
        _registered[name] = hotkey;
        return true;
    }

    public bool Register(uint modifiers, uint key) => Register("capture", modifiers, key, () => HotkeyPressed);
    public bool RegisterOcr(uint modifiers, uint key) => Register("ocr", modifiers, key, () => OcrHotkeyPressed);
    public bool RegisterPicker(uint modifiers, uint key) => Register("picker", modifiers, key, () => PickerHotkeyPressed);
    public bool RegisterScan(uint modifiers, uint key) => Register("scan", modifiers, key, () => ScanHotkeyPressed);
    public bool RegisterRuler(uint modifiers, uint key) => Register("ruler", modifiers, key, () => RulerHotkeyPressed);
    public bool RegisterSticker(uint modifiers, uint key) => Register("sticker", modifiers, key, () => StickerHotkeyPressed);
    public bool RegisterGif(uint modifiers, uint key) => Register("gif", modifiers, key, () => GifHotkeyPressed);
    public bool RegisterFullscreen(uint modifiers, uint key) => Register("fullscreen", modifiers, key, () => FullscreenHotkeyPressed);
    public bool RegisterActiveWindow(uint modifiers, uint key) => Register("active-window", modifiers, key, () => ActiveWindowHotkeyPressed);
    public bool RegisterScrollCapture(uint modifiers, uint key) => Register("scroll-capture", modifiers, key, () => ScrollCaptureHotkeyPressed);
    public bool RegisterAiRedirect(uint modifiers, uint key) => Register("ai-redirect", modifiers, key, () => AiRedirectHotkeyPressed);
    public bool RegisterCenter(uint modifiers, uint key) => Register("center", modifiers, key, () => CenterHotkeyPressed);
    public bool RegisterFreeform(uint modifiers, uint key) => Register("freeform", modifiers, key, () => FreeformHotkeyPressed);
    public bool RegisterLastRegion(uint modifiers, uint key) => Register("last-region", modifiers, key, () => LastRegionHotkeyPressed);
    public bool RegisterPinLast(uint modifiers, uint key) => Register("pin-last", modifiers, key, () => PinLastHotkeyPressed);
    public bool RegisterRecent(uint modifiers, uint key) => Register("recent", modifiers, key, () => RecentHotkeyPressed);
    public bool RegisterRecordGif(uint modifiers, uint key) => Register("record-gif", modifiers, key, () => RecordGifHotkeyPressed);
    public bool RegisterToolbar(uint modifiers, uint key) => Register("toolbar", modifiers, key, () => ToolbarHotkeyPressed);
    public bool RegisterCopyOnly(uint modifiers, uint key) => Register("copy-only", modifiers, key, () => CopyOnlyHotkeyPressed);

    public void Unregister()
    {
        foreach (var hotkey in _registered.Values)
            hotkey.Dispose();
        _registered.Clear();
    }

    public void UnregisterAll() => Unregister();
    public void Dispose() => Unregister();
}
