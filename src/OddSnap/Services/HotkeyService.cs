using System.Windows.Interop;
using OddSnap.Helpers;
using OddSnap.Native;

namespace OddSnap.Services;

public sealed class HotkeyService : IDisposable
{
    private const int HOTKEY_CAPTURE = 9001;
    private const int HOTKEY_OCR = 9002;
    private const int HOTKEY_PICKER = 9003;
    private const int HOTKEY_SCAN = 9004;
    private const int HOTKEY_RULER = 9005;
    private const int HOTKEY_STICKER = 9006;
    private const int HOTKEY_GIF = 9008;
    private const int HOTKEY_FULLSCREEN = 9009;
    private const int HOTKEY_ACTIVE_WINDOW = 9010;
    private const int HOTKEY_SCROLL_CAPTURE = 9011;
    private const int HOTKEY_AI_REDIRECT = 9012;
    private const int HOTKEY_CENTER = 9013;
    private const int HOTKEY_LAST_REGION = 9014;
    private const int HOTKEY_PIN_LAST = 9017;
    private const int HOTKEY_TOOLBAR = 9015;
    private const int HOTKEY_RECORD_GIF = 9016;
    private const int HOTKEY_COPY_ONLY = 9018;
    private const int HOTKEY_RECENT = 9019;
    private const int HOTKEY_FREEFORM = 9020;
    private bool _captureRegistered;
    private bool _ocrRegistered;
    private bool _pickerRegistered;
    private bool _scanRegistered;
    private bool _rulerRegistered;
    private bool _stickerRegistered;
    private bool _gifRegistered;
    private bool _fullscreenRegistered;
    private bool _activeWindowRegistered;
    private bool _scrollCaptureRegistered;
    private bool _aiRedirectRegistered;
    private bool _centerRegistered;
    private bool _freeformRegistered;
    private bool _lastRegionRegistered;
    private bool _pinLastRegistered;
    private bool _recentRegistered;
    private bool _recordGifRegistered;
    private bool _toolbarRegistered;
    private bool _copyOnlyRegistered;
    private bool _registered;

    // Keys that no keyboard has. One stands in for each shortcut that Windows or another app holds.
    private static readonly uint[] StandInKeys = [0x97, 0x98, 0x99, 0x9A, 0x9B, 0x9C, 0x9D, 0x9E, 0x9F];
    private readonly HashSet<(uint Modifiers, uint Key)> _own = [];
    private readonly System.Collections.Concurrent.ConcurrentDictionary<(uint Modifiers, uint Key), uint> _standIns = new();
    private WindowsShortcutHook? _windowsShortcuts;

    public event Action? HotkeyPressed;
    public event Action? OcrHotkeyPressed;
    public event Action? PickerHotkeyPressed;
    public event Action? ScanHotkeyPressed;
    public event Action? RulerHotkeyPressed;
    public event Action? StickerHotkeyPressed;
    public event Action? GifHotkeyPressed;
    public event Action? FullscreenHotkeyPressed;
    public event Action? ActiveWindowHotkeyPressed;
    public event Action? ScrollCaptureHotkeyPressed;
    public event Action? AiRedirectHotkeyPressed;
    public event Action? CenterHotkeyPressed;
    public event Action? FreeformHotkeyPressed;
    public event Action? LastRegionHotkeyPressed;
    public event Action? PinLastHotkeyPressed;
    public event Action? RecentHotkeyPressed;
    public event Action? RecordGifHotkeyPressed;
    public event Action? ToolbarHotkeyPressed;
    public event Action? CopyOnlyHotkeyPressed;

    private void EnsureMessageHook()
    {
        if (_registered)
            return;

        ComponentDispatcher.ThreadPreprocessMessage += OnMsg;
        _registered = true;
    }

    private bool RegisterHotkey(ref bool registeredFlag, int id, uint modifiers, uint key)
    {
        EnsureMessageHook();

        if (registeredFlag)
        {
            User32.UnregisterHotKey(IntPtr.Zero, id);
            registeredFlag = false;
        }

        if (key == 0 || HotkeyFormatter.IsUnsafeModifierlessGlobalHotkey(modifiers, key))
            return true;

        registeredFlag = User32.RegisterHotKey(
            IntPtr.Zero, id, modifiers | User32.MOD_NOREPEAT, key);
        if (!registeredFlag && (modifiers & User32.MOD_WIN) != 0 && !_own.Contains((modifiers, key)))
            registeredFlag = TakeFromWindows(id, modifiers, key);
        if (registeredFlag)
            _own.Add((modifiers, key));
        return registeredFlag;
    }

    /// <summary>
    /// Windows holds many shortcuts with the Windows key itself, such as Win+Shift+S. A key hook exchanges the
    /// key for one that is free and registered here, so the rest works as for every other shortcut: the
    /// capture may come to the front, and letting go of the Windows key does not open Start.
    /// </summary>
    private bool TakeFromWindows(int id, uint modifiers, uint key)
    {
        _windowsShortcuts ??= WindowsShortcutHook.Install((pressedModifiers, pressedKey) =>
        {
            if (!_standIns.TryGetValue((pressedModifiers, pressedKey), out uint standIn))
                return false;

            User32.PressKey(standIn);
            return true;
        });
        if (_windowsShortcuts is null)
            return false;

        foreach (uint standIn in StandInKeys)
        {
            if (!User32.RegisterHotKey(IntPtr.Zero, id, modifiers | User32.MOD_NOREPEAT, standIn))
                continue;

            _standIns[(modifiers, key)] = standIn;
            return true;
        }

        return false;
    }

    /// <summary>Force-unregister all hotkey IDs to clear any stale registrations from previous instances.</summary>
    public void UnregisterAll()
    {
        User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_CAPTURE);
        User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_OCR);
        User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_PICKER);
        User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_SCAN);
        User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_RULER);
        User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_STICKER);
        User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_GIF);
        User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_FULLSCREEN);
        User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_ACTIVE_WINDOW);
        User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_SCROLL_CAPTURE);
        User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_AI_REDIRECT);
        User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_CENTER);
        User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_FREEFORM);
        User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_LAST_REGION);
        User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_PIN_LAST);
        User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_RECENT);
        _captureRegistered = false;
        _ocrRegistered = false;
        _pickerRegistered = false;
        _scanRegistered = false;
        _rulerRegistered = false;
        _stickerRegistered = false;
        _gifRegistered = false;
        _fullscreenRegistered = false;
        _activeWindowRegistered = false;
        _scrollCaptureRegistered = false;
        _aiRedirectRegistered = false;
        _centerRegistered = false;
        _freeformRegistered = false;
        _lastRegionRegistered = false;
        _pinLastRegistered = false;
        _recentRegistered = false;
        User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_TOOLBAR);
        _toolbarRegistered = false;
        User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_RECORD_GIF);
        _recordGifRegistered = false;
        User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_COPY_ONLY);
        _copyOnlyRegistered = false;
    }

    public bool Register(uint modifiers, uint key)
    {
        return RegisterHotkey(ref _captureRegistered, HOTKEY_CAPTURE, modifiers, key);
    }

    public bool RegisterOcr(uint modifiers, uint key)
    {
        return RegisterHotkey(ref _ocrRegistered, HOTKEY_OCR, modifiers, key);
    }

    public bool RegisterPicker(uint modifiers, uint key)
    {
        return RegisterHotkey(ref _pickerRegistered, HOTKEY_PICKER, modifiers, key);
    }

    public bool RegisterScan(uint modifiers, uint key)
    {
        return RegisterHotkey(ref _scanRegistered, HOTKEY_SCAN, modifiers, key);
    }

    public bool RegisterRuler(uint modifiers, uint key)
    {
        return RegisterHotkey(ref _rulerRegistered, HOTKEY_RULER, modifiers, key);
    }

    public bool RegisterSticker(uint modifiers, uint key)
    {
        return RegisterHotkey(ref _stickerRegistered, HOTKEY_STICKER, modifiers, key);
    }

    public bool RegisterGif(uint modifiers, uint key)
    {
        return RegisterHotkey(ref _gifRegistered, HOTKEY_GIF, modifiers, key);
    }

    public bool RegisterFullscreen(uint modifiers, uint key)
    {
        return RegisterHotkey(ref _fullscreenRegistered, HOTKEY_FULLSCREEN, modifiers, key);
    }

    public bool RegisterActiveWindow(uint modifiers, uint key)
    {
        return RegisterHotkey(ref _activeWindowRegistered, HOTKEY_ACTIVE_WINDOW, modifiers, key);
    }

    public bool RegisterScrollCapture(uint modifiers, uint key)
    {
        return RegisterHotkey(ref _scrollCaptureRegistered, HOTKEY_SCROLL_CAPTURE, modifiers, key);
    }

    public bool RegisterAiRedirect(uint modifiers, uint key)
    {
        return RegisterHotkey(ref _aiRedirectRegistered, HOTKEY_AI_REDIRECT, modifiers, key);
    }

    public bool RegisterCenter(uint modifiers, uint key)
    {
        return RegisterHotkey(ref _centerRegistered, HOTKEY_CENTER, modifiers, key);
    }

    public bool RegisterFreeform(uint modifiers, uint key)
        => RegisterHotkey(ref _freeformRegistered, HOTKEY_FREEFORM, modifiers, key);

    public bool RegisterRecordGif(uint modifiers, uint key)
        => RegisterHotkey(ref _recordGifRegistered, HOTKEY_RECORD_GIF, modifiers, key);

    public bool RegisterLastRegion(uint modifiers, uint key)
    {
        return RegisterHotkey(ref _lastRegionRegistered, HOTKEY_LAST_REGION, modifiers, key);
    }

    public bool RegisterPinLast(uint modifiers, uint key)
        => RegisterHotkey(ref _pinLastRegistered, HOTKEY_PIN_LAST, modifiers, key);

    public bool RegisterRecent(uint modifiers, uint key)
        => RegisterHotkey(ref _recentRegistered, HOTKEY_RECENT, modifiers, key);

    public bool RegisterToolbar(uint modifiers, uint key)
        => RegisterHotkey(ref _toolbarRegistered, HOTKEY_TOOLBAR, modifiers, key);

    public bool RegisterCopyOnly(uint modifiers, uint key)
        => RegisterHotkey(ref _copyOnlyRegistered, HOTKEY_COPY_ONLY, modifiers, key);

    public void Unregister()
    {
        _windowsShortcuts?.Dispose();
        _windowsShortcuts = null;
        _standIns.Clear();
        _own.Clear();
        if (_captureRegistered) { User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_CAPTURE); _captureRegistered = false; }
        if (_ocrRegistered) { User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_OCR); _ocrRegistered = false; }
        if (_pickerRegistered) { User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_PICKER); _pickerRegistered = false; }
        if (_scanRegistered) { User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_SCAN); _scanRegistered = false; }
        if (_rulerRegistered) { User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_RULER); _rulerRegistered = false; }
        if (_stickerRegistered) { User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_STICKER); _stickerRegistered = false; }
        if (_gifRegistered) { User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_GIF); _gifRegistered = false; }
        if (_fullscreenRegistered) { User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_FULLSCREEN); _fullscreenRegistered = false; }
        if (_activeWindowRegistered) { User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_ACTIVE_WINDOW); _activeWindowRegistered = false; }
        if (_scrollCaptureRegistered) { User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_SCROLL_CAPTURE); _scrollCaptureRegistered = false; }
        if (_aiRedirectRegistered) { User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_AI_REDIRECT); _aiRedirectRegistered = false; }
        if (_centerRegistered) { User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_CENTER); _centerRegistered = false; }
        if (_freeformRegistered) { User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_FREEFORM); _freeformRegistered = false; }
        if (_lastRegionRegistered) { User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_LAST_REGION); _lastRegionRegistered = false; }
        if (_pinLastRegistered) { User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_PIN_LAST); _pinLastRegistered = false; }
        if (_recentRegistered) { User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_RECENT); _recentRegistered = false; }
        if (_toolbarRegistered) { User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_TOOLBAR); _toolbarRegistered = false; }
        if (_recordGifRegistered) { User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_RECORD_GIF); _recordGifRegistered = false; }
        if (_copyOnlyRegistered) { User32.UnregisterHotKey(IntPtr.Zero, HOTKEY_COPY_ONLY); _copyOnlyRegistered = false; }
        if (_registered)
        {
            ComponentDispatcher.ThreadPreprocessMessage -= OnMsg;
            _registered = false;
        }
    }

    private void OnMsg(ref MSG msg, ref bool handled)
    {
        if (msg.message != User32.WM_HOTKEY) return;
        int id = (int)msg.wParam;
        if (id == HOTKEY_CAPTURE) { InvokeHandlersSafely(HotkeyPressed, "hotkey.capture"); handled = true; }
        else if (id == HOTKEY_OCR) { InvokeHandlersSafely(OcrHotkeyPressed, "hotkey.ocr"); handled = true; }
        else if (id == HOTKEY_PICKER) { InvokeHandlersSafely(PickerHotkeyPressed, "hotkey.picker"); handled = true; }
        else if (id == HOTKEY_SCAN) { InvokeHandlersSafely(ScanHotkeyPressed, "hotkey.scan"); handled = true; }
        else if (id == HOTKEY_RULER) { InvokeHandlersSafely(RulerHotkeyPressed, "hotkey.ruler"); handled = true; }
        else if (id == HOTKEY_STICKER) { InvokeHandlersSafely(StickerHotkeyPressed, "hotkey.sticker"); handled = true; }
        else if (id == HOTKEY_GIF) { InvokeHandlersSafely(GifHotkeyPressed, "hotkey.gif"); handled = true; }
        else if (id == HOTKEY_FULLSCREEN) { InvokeHandlersSafely(FullscreenHotkeyPressed, "hotkey.fullscreen"); handled = true; }
        else if (id == HOTKEY_ACTIVE_WINDOW) { InvokeHandlersSafely(ActiveWindowHotkeyPressed, "hotkey.active-window"); handled = true; }
        else if (id == HOTKEY_SCROLL_CAPTURE) { InvokeHandlersSafely(ScrollCaptureHotkeyPressed, "hotkey.scroll-capture"); handled = true; }
        else if (id == HOTKEY_AI_REDIRECT) { InvokeHandlersSafely(AiRedirectHotkeyPressed, "hotkey.ai-redirect"); handled = true; }
        else if (id == HOTKEY_CENTER) { InvokeHandlersSafely(CenterHotkeyPressed, "hotkey.center"); handled = true; }
        else if (id == HOTKEY_FREEFORM) { InvokeHandlersSafely(FreeformHotkeyPressed, "hotkey.freeform"); handled = true; }
        else if (id == HOTKEY_LAST_REGION) { InvokeHandlersSafely(LastRegionHotkeyPressed, "hotkey.last-region"); handled = true; }
        else if (id == HOTKEY_PIN_LAST) { InvokeHandlersSafely(PinLastHotkeyPressed, "hotkey.pin-last"); handled = true; }
        else if (id == HOTKEY_RECENT) { InvokeHandlersSafely(RecentHotkeyPressed, "hotkey.recent"); handled = true; }
        else if (id == HOTKEY_TOOLBAR) { InvokeHandlersSafely(ToolbarHotkeyPressed, "hotkey.toolbar"); handled = true; }
        else if (id == HOTKEY_RECORD_GIF) { InvokeHandlersSafely(RecordGifHotkeyPressed, "hotkey.record-gif"); handled = true; }
        else if (id == HOTKEY_COPY_ONLY) { InvokeHandlersSafely(CopyOnlyHotkeyPressed, "hotkey.copy-only"); handled = true; }
    }

    private static void InvokeHandlersSafely(Action? handlers, string context)
    {
        if (handlers is null)
            return;

        foreach (Action handler in handlers.GetInvocationList())
        {
            try
            {
                handler();
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogError(context, ex);
            }
        }
    }

    public void Dispose() => Unregister();
}
