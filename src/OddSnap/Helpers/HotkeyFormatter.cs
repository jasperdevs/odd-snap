using System.Windows.Input;

namespace OddSnap.Helpers;

public static class HotkeyFormatter
{
    private static readonly string WindowsKeyName = OperatingSystem.IsLinux() ? "Super" : "Win";

    // What Ctrl does on Windows, Cmd does on a Mac, and the Ctrl of a Mac takes the place of the Windows key.
    private const string MacModifiers = "\u2303\u2325\u21E7\u2318";

    /// <summary>Shortcuts as in the menus of a Mac: signs in their usual order, with nothing between them.</summary>
    internal static bool IsMacStyle { get; set; } = OperatingSystem.IsMacOS();

    /// <summary>The names of the keys that are held, in front of the one that is pressed.</summary>
    public static string Combine(uint mod, string key, bool windowsKeyFirst = true)
    {
        bool windows = (mod & Native.User32.MOD_WIN) != 0, control = (mod & Native.User32.MOD_CONTROL) != 0,
            alt = (mod & Native.User32.MOD_ALT) != 0, shift = (mod & Native.User32.MOD_SHIFT) != 0;
        if (IsMacStyle)
            return string.Concat(new[] { windows, alt, shift, control }.Select((held, i) => held ? MacModifiers[i].ToString() : "")) + key;

        var parts = new List<string>();
        if (windows && windowsKeyFirst) parts.Add(WindowsKeyName);
        if (control) parts.Add("Ctrl");
        if (alt) parts.Add("Alt");
        if (shift) parts.Add("Shift");
        if (windows && !windowsKeyFirst) parts.Add(WindowsKeyName);
        parts.Add(key);
        return string.Join("+", parts);
    }

    /// <summary>A shortcut that is written in the code as it is on Windows, as this system writes it.</summary>
    public static string Shown(string shortcut)
    {
        if (OperatingSystem.IsWindows() && !IsMacStyle)
            return shortcut;
        if (shortcut == "Ctrl+Y")
            shortcut = "Ctrl+Shift+Z"; // redo has another key on macOS and Linux
        if (!IsMacStyle)
            return shortcut;
        var keys = shortcut.EndsWith("++", StringComparison.Ordinal) ? [.. shortcut[..^2].Split('+'), "+"] : shortcut.Split('+');
        uint held = (keys.Contains("Ctrl") ? Native.User32.MOD_CONTROL : 0) | (keys.Contains("Alt") ? Native.User32.MOD_ALT : 0) | (keys.Contains("Shift") ? Native.User32.MOD_SHIFT : 0);
        return Combine(held, keys[^1] switch { "Up" => "\u2191", "Down" => "\u2193", var key => key });
    }

    /// <summary>The single keys of a shortcut that <see cref="Combine"/> put together.</summary>
    public static string[] Split(string shortcut)
    {
        if (IsMacStyle)
        {
            int held = shortcut.TakeWhile(MacModifiers.Contains).Count();
            return [.. shortcut[..held].Select(sign => sign.ToString()), .. held < shortcut.Length ? new[] { shortcut[held..] } : []];
        }

        // "+" separates keys, except when it is the key itself ("Ctrl++").
        return shortcut.EndsWith("++", StringComparison.Ordinal)
            ? [.. shortcut[..^2].Split('+'), "+"]
            : shortcut.Split('+', StringSplitOptions.RemoveEmptyEntries);
    }

    public static string Format(uint mod, uint key)
    {
        if (key == 0) return Services.LocalizationService.Translate("Not set");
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
        return Combine(mod, keyStr);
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
