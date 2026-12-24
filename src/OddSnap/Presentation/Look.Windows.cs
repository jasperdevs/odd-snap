using Color = System.Windows.Media.Color;

namespace OddSnap.Presentation;

public static partial class Look
{
    /// <summary>Corners of what floats or is a window of its own, as in Windows.</summary>
    public const int SurfaceRadius = 8;

    /// <summary>The background of what opens above everything, like previews.</summary>
    public const string PanelBrush = "SolidBackgroundFillColorQuarternaryBrush";

    /// <summary>Corners of what is on it: buttons, boxes, list items, pictures and small labels.</summary>
    public const int ControlRadius = 4;

    /// <summary>Whether the button that does it is the last one of a question. In Windows it is the first.</summary>
    public const bool ConfirmsLast = false;

    /// <summary>What Settings is on.</summary>
    public static Color Page(bool dark) => dark ? Color.FromRgb(31, 31, 31) : Color.FromRgb(243, 243, 243);

    public static Color Surface(bool dark) => dark ? Color.FromRgb(44, 44, 44) : Color.FromRgb(243, 243, 243);

    /// <summary>Tooltips, menus and lists that open over a window.</summary>
    public static Color Popup(bool dark) => dark ? Color.FromRgb(56, 56, 56) : Color.FromRgb(228, 228, 228);
}
