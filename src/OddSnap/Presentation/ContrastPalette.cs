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
    public bool IsDark => Theme.ContrastRatio(Window, Colors.White) > Theme.ContrastRatio(Window, Colors.Black);
}
