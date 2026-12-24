using System.Windows.Media;
using Color = System.Windows.Media.Color;

namespace OddSnap.Presentation;

/// <summary>
/// The one look of every surface: flat fills, no outlines, and no shadows but the one Windows gives its windows. Capture bars, toasts, menus, windows and
/// dialogs all take it from here. Contrast themes keep their outlines, because there they are what shows the shape.
/// </summary>
public static partial class Look
{
    /// <summary>Corners of what floats or is a window of its own, as in Windows.</summary>
    public const int SurfaceRadius = 8;

    /// <summary>Corners of what is on it: buttons, boxes, list items, pictures and small labels.</summary>
    public const int ControlRadius = 4;

    public static Color Surface(bool dark) => dark ? Color.FromRgb(44, 44, 44) : Color.FromRgb(243, 243, 243);

    /// <summary>Tooltips, menus and lists that open over a window.</summary>
    public static Color Popup(bool dark) => dark ? Color.FromRgb(56, 56, 56) : Color.FromRgb(228, 228, 228);
}
