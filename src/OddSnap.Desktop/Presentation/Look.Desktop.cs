using System.Windows;
using OddSnap.Toolkit;
using Color = System.Windows.Media.Color;

namespace OddSnap.Presentation;

/// <summary>Corners and shades of what OddSnap draws by itself, as the panels and menus of macOS and GNOME have them.</summary>
public static partial class Look
{
    /// <summary>Simple Linux desktops can't show what is behind a window, so round corners would be black there.</summary>
    public static int SurfaceRadius => !Desktop.Current.BlendsWindows ? 0 : !SystemLook.IsMac ? 12 : Desktop.Current.Glass == GlassKind.Liquid ? 16 : 10;
    public static int ControlRadius => SystemLook.IsMac && Desktop.Current.Glass == GlassKind.Liquid ? 10 : 6;

    /// <summary>The background of what opens above everything, like previews. On a Mac that is glass.</summary>
    public const string PanelBrush = "PanelBackgroundBrush";
    public static bool ConfirmsLast => true;

    /// <summary>A button with only an icon is square on GNOME. Apple has the same space at the sides as around text.</summary>
    public static double IconButtonWidth => SystemLook.IsMac ? 40 : Sizes.ControlHeight;

    public static Thickness IconBesideText => default;

    /// <summary>How wide the menu of Settings is where the system shows it, and 0 where we draw it.</summary>
    public static double SystemMenuWidth => Toolkit.Desktop.Current.MenuWidth;

    public static double LineInset => SystemLook.LineInset;

    /// <summary>GNOME has less space around an icon and text than around text alone.</summary>
    public static Thickness IconAndTextPadding => SystemLook.IsMac ? new(10, 0, 12, 0) : new(8, 0, 12, 0);

    /// <summary>The same as other windows, which the title bar goes with.</summary>
    public static Color Page(bool dark) => SystemLook.IsMac
        ? Desktop.Current.Glass == GlassKind.Liquid ? dark ? Color.FromRgb(32, 32, 33) : Color.FromRgb(255, 255, 255) : dark ? Color.FromRgb(38, 38, 38) : Color.FromRgb(245, 245, 245)
        : dark ? Color.FromRgb(34, 34, 38) : Color.FromRgb(250, 250, 251);

    public static Color Surface(bool dark) => SystemLook.IsMac
        ? dark ? Color.FromRgb(42, 42, 44) : Color.FromRgb(246, 246, 246)
        : dark ? Color.FromRgb(48, 48, 52) : Color.FromRgb(250, 250, 251);

    public static Color Popup(bool dark) => SystemLook.IsMac
        ? dark ? Color.FromRgb(50, 50, 52) : Color.FromRgb(246, 246, 246)
        : dark ? Color.FromRgb(54, 54, 58) : Color.FromRgb(255, 255, 255);
}
