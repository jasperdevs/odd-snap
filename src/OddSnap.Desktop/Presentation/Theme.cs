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

    /// <summary>The accent of the system in the shade that Windows would give it, or its default one.</summary>
    public static void ReadAccent()
    {
        AccentFill = Desktop.Current.Accent is { } accent
            ? EnsureReadableAccent(Shade(C(accent.R, accent.G, accent.B)), IsDark)
            : IsDark ? C(76, 194, 255) : C(0, 95, 184);
        TextOnAccent = IsDark ? C(0, 0, 0) : C(255, 255, 255);
    }

    private static Color Shade(Color color)
    {
        double amount = IsDark ? 0.4 : 0.1;
        byte target = IsDark ? (byte)255 : (byte)0;
        byte Mix(byte from) => (byte)Math.Round(from + (target - from) * amount);
        return C(Mix(color.R), Mix(color.G), Mix(color.B));
    }
}
