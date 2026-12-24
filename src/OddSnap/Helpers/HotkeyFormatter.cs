using System.Windows.Input;

namespace OddSnap.Helpers;

public static partial class HotkeyFormatter
{
    public static string Format(uint mod, uint key)
    {
        if (key == 0) return Services.LocalizationService.Translate("Not set");
        var parts = new List<string>();
        if ((mod & Native.User32.MOD_WIN) != 0) parts.Add("Win");
        if ((mod & Native.User32.MOD_CONTROL) != 0) parts.Add("Ctrl");
        if ((mod & Native.User32.MOD_ALT) != 0) parts.Add("Alt");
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
}
