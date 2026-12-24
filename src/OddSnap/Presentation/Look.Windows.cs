using System.Windows;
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

    /// <summary>A button with only an icon is square.</summary>
    public const double IconButtonWidth = Sizes.ControlHeight;

    /// <summary>Microsoft's icons have a margin of their own, so there is less in front of one than after the text.</summary>
    public static Thickness IconAndTextPadding { get; } = new(10, 0, 12, 0);

    /// <summary>Down to the middle of the capital letters, and as close to them as in Microsoft's own buttons.</summary>
    public static Thickness IconBesideText { get; } = new(0, 2, -2, 0);

    /// <summary>How wide the menu of Settings is where the system shows it, and 0 where we draw it.</summary>
    public const double SystemMenuWidth = 0;

    /// <summary>How far the line between two rows stays away from the sides of their box.</summary>
    public const double LineInset = 0;

    /// <summary>What Settings is on.</summary>
    public static Color Page(bool dark) => dark ? Color.FromRgb(31, 31, 31) : Color.FromRgb(243, 243, 243);

    public static Color Surface(bool dark) => dark ? Color.FromRgb(44, 44, 44) : Color.FromRgb(243, 243, 243);

    /// <summary>Tooltips, menus and lists that open over a window.</summary>
    public static Color Popup(bool dark) => dark ? Color.FromRgb(56, 56, 56) : Color.FromRgb(228, 228, 228);
}
