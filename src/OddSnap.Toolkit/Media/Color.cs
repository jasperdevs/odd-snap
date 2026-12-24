namespace System.Windows.Media;

/// <summary>The colors of the theme are shared with the Windows app, which has them as WPF colors.</summary>
public readonly record struct Color(byte A, byte R, byte G, byte B)
{
    public static Color FromRgb(byte r, byte g, byte b) => new(255, r, g, b);
    public static Color FromArgb(byte a, byte r, byte g, byte b) => new(a, r, g, b);
    public override string ToString() => $"#{A:X2}{R:X2}{G:X2}{B:X2}";

    public static implicit operator Avalonia.Media.Color(Color color) => new(color.A, color.R, color.G, color.B);
}

public static class Colors
{
    public static Color White => Color.FromRgb(255, 255, 255);
    public static Color Black => Color.FromRgb(0, 0, 0);
    public static Color Transparent => Color.FromArgb(0, 255, 255, 255);
}
