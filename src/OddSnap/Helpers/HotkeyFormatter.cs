using System.Windows.Input;

namespace OddSnap.Helpers;

public static class HotkeyFormatter
{
    // What Ctrl does on Windows, Cmd does on a Mac, and the Ctrl of a Mac takes the place of the Windows key.
    private static readonly string ControlKeyName = OperatingSystem.IsMacOS() ? "Cmd" : "Ctrl";
    private static readonly string AltKeyName = OperatingSystem.IsMacOS() ? "Option" : "Alt";
    private static readonly string WindowsKeyName = OperatingSystem.IsMacOS() ? "Ctrl" : OperatingSystem.IsLinux() ? "Super" : "Win";

    public static string Format(uint mod, uint key)
    {
        if (key == 0) return Services.LocalizationService.Translate("Not set");
        var parts = new List<string>();
        if ((mod & Native.User32.MOD_WIN) != 0) parts.Add(WindowsKeyName);
        if ((mod & Native.User32.MOD_CONTROL) != 0) parts.Add(ControlKeyName);
        if ((mod & Native.User32.MOD_ALT) != 0) parts.Add(AltKeyName);
        if ((mod & Native.User32.MOD_SHIFT) != 0) parts.Add("Shift");
        var k = KeyInterop.KeyFromVirtualKey((int)key);
        var keyStr = k switch
        {
            Key.D0 => "0",
            Key.D1 => "1",
            Key.D2 => "2",
            Key.D3 => "3",
            Key.D4 => "4",
            Key.D5 => "5",
            Key.D6 => "6",
            Key.D7 => "7",
            Key.D8 => "8",
            Key.D9 => "9",
            Key.OemMinus => "-",
            Key.OemPlus => "=",
            Key.Oem3 => "`",
            Key.OemOpenBrackets => "[",
            Key.OemCloseBrackets => "]",
            Key.OemPeriod => ".",
            Key.OemComma => ",",
            Key.OemPipe => "\\",
            Key.OemSemicolon => ";",
            Key.OemQuotes => "'",
            Key.OemQuestion => "/",
            Key.Return => "Enter",
            Key.Back => "Backspace",
            Key.Escape => "Esc",
            Key.Prior => "Page Up",
            Key.Next => "Page Down",
            Key.Scroll => "Scroll Lock",
            _ when key == Native.User32.VK_SNAPSHOT => "PrintScreen",
            _ => k.ToString(),
        };
        parts.Add(keyStr);
        return string.Join("+", parts);
    }

    public static (uint mod, uint key) Parse(System.Windows.Input.KeyEventArgs e)
    {
        uint mod = GetActiveModifiers();

        var k = NormalizeKey(e);
        // Skip modifier-only keys
        if (k is Key.LeftCtrl or Key.RightCtrl or Key.LeftAlt or Key.RightAlt
            or Key.LeftShift or Key.RightShift or Key.LWin or Key.RWin)
            return (0, 0);

        uint vk = (uint)KeyInterop.VirtualKeyFromKey(k);
        return (mod, vk);
    }

    public static Key NormalizeKey(System.Windows.Input.KeyEventArgs e)
    {
        var key = e.Key == Key.System ? e.SystemKey : e.Key;
        if (key == Key.ImeProcessed)
            key = e.ImeProcessedKey;
        if (key == Key.DeadCharProcessed)
            key = e.DeadCharProcessedKey;
        return key;
    }

    public static uint GetActiveModifiers() => GetActiveModifiers(Keyboard.Modifiers);

    public static bool IsModifierlessFunctionKey(uint modifiers, uint key) =>
        modifiers == 0 && key is >= 0x70 and <= 0x87; // F1-F24

    public static bool IsUnsafeModifierlessGlobalHotkey(uint modifiers, uint key) =>
        IsTab(modifiers, key) ||
        (key != 0 && modifiers == 0 &&
        key is not (Native.User32.VK_SNAPSHOT or Native.User32.VK_SCROLL or Native.User32.VK_PAUSE) &&
        !IsModifierlessFunctionKey(modifiers, key));

    /// <summary>Tab and Shift+Tab move between controls, in shortcut boxes too.</summary>
    public static bool IsTab(uint modifiers, uint key) =>
        key == 0x09 && modifiers is (0 or Native.User32.MOD_SHIFT);

    public static bool IsTab(System.Windows.Input.KeyEventArgs e) =>
        NormalizeKey(e) == Key.Tab && IsTab(GetActiveModifiers(), 0x09);

    public static uint GetActiveModifiers(ModifierKeys modifiers, Func<int, short>? getKeyState = null)
    {
        getKeyState ??= Native.User32.GetKeyState;

        uint mod = 0;
        if (HasModifier(modifiers, ModifierKeys.Control, getKeyState, Native.User32.VK_CONTROL))
            mod |= Native.User32.MOD_CONTROL;
        if (HasModifier(modifiers, ModifierKeys.Alt, getKeyState, Native.User32.VK_MENU))
            mod |= Native.User32.MOD_ALT;
        if (HasModifier(modifiers, ModifierKeys.Shift, getKeyState, Native.User32.VK_SHIFT))
            mod |= Native.User32.MOD_SHIFT;
        if (HasModifier(modifiers, ModifierKeys.Windows, getKeyState, Native.User32.VK_LWIN, Native.User32.VK_RWIN))
            mod |= Native.User32.MOD_WIN;

        return mod;
    }

    private static bool HasModifier(ModifierKeys modifiers, ModifierKeys flag, Func<int, short> getKeyState, params int[] virtualKeys)
    {
        if (modifiers.HasFlag(flag))
            return true;

        foreach (var virtualKey in virtualKeys)
        {
            if (IsPressed(getKeyState(virtualKey)))
                return true;
        }

        return false;
    }

    private static bool IsPressed(short state) => (state & 0x8000) != 0;
}
