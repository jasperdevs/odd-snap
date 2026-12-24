using System.Windows.Media;
using Color = System.Windows.Media.Color;

namespace OddSnap.Presentation;

/// <summary>
/// The colors of the Windows contrast theme in use (Settings, Accessibility, Contrast themes).
/// People can edit these themes, so every color has to come from Windows.
/// </summary>
internal sealed partial record ContrastPalette(
    Color Window, Color WindowText, Color Highlight, Color HighlightText,
    Color Link, Color DisabledText, Color Button, Color ButtonText)
{
    /// <summary>The current contrast theme, or null when none is on.</summary>
    public static ContrastPalette? ReadFromWindows()
    {
        if (!System.Windows.Forms.SystemInformation.HighContrast)
            return null;

        static Color From(System.Drawing.Color color) => Color.FromRgb(color.R, color.G, color.B);
        return new ContrastPalette(
            From(System.Drawing.SystemColors.Window),
            From(System.Drawing.SystemColors.WindowText),
            From(System.Drawing.SystemColors.Highlight),
            From(System.Drawing.SystemColors.HighlightText),
            From(System.Drawing.SystemColors.HotTrack),
            From(System.Drawing.SystemColors.GrayText),
            From(System.Drawing.SystemColors.ButtonFace),
            From(System.Drawing.SystemColors.ControlText));
    }

    public bool IsDark => Theme.ContrastRatio(Window, Colors.White) > Theme.ContrastRatio(Window, Colors.Black);
}
