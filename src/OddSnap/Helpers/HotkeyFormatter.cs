namespace OddSnap.Helpers;

public static partial class HotkeyFormatter
{
    public static string Format(uint mod, uint key)
    {
        if (key == 0) return Services.LocalizationService.Translate("Not set");
        var parts = new List<string>();
        if ((mod & Native.User32.MOD_WIN) != 0) parts.Add(WindowsKeyName);
        if ((mod & Native.User32.MOD_CONTROL) != 0) parts.Add(ControlKeyName);
        if ((mod & Native.User32.MOD_ALT) != 0) parts.Add(AltKeyName);
        if ((mod & Native.User32.MOD_SHIFT) != 0) parts.Add("Shift");
        parts.Add(KeyName(key));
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
}
