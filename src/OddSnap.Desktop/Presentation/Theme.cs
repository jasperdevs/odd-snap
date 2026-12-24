using OddSnap.Toolkit;
using Color = System.Windows.Media.Color;

namespace OddSnap.Presentation;

public static partial class Theme
{
    internal static Func<ContrastPalette?> ReadContrast { get; set; } = () => null;

    private static bool DetectDarkMode() => Desktop.Current.IsDark;

    /// <summary>Reads the look of the system again, and tells everyone when it changed.</summary>
    public static void OnSystemThemeChanged()
    {
        bool wasDark = IsDark;
        var accent = AccentFill;
        Refresh();
        ReadAccent();
        if (wasDark != IsDark || accent != AccentFill)
            Changed?.Invoke();
    }

    /// <summary>The accent exactly as the system has it, or the blue that both systems start with.</summary>
    public static void ReadAccent()
    {
        AccentFill = Desktop.Current.Accent is { } accent ? C(accent.R, accent.G, accent.B) : System.Windows.SystemLook.IsMac ? C(0, 122, 255) : C(0x35, 0x84, 0xE4);
        TextOnAccent = System.Windows.SystemLook.On(AccentFill);
    }
}
