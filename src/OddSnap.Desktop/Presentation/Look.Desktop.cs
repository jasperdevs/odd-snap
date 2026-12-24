using System.Windows;
using OddSnap.Toolkit;
using Color = System.Windows.Media.Color;

namespace OddSnap.Presentation;

/// <summary>Corners and shades of what OddSnap draws by itself, as the panels and menus of macOS and GNOME have them.</summary>
public static partial class Look
{
    public static int SurfaceRadius => !SystemLook.IsMac ? 12 : Desktop.Current.Glass == GlassKind.Liquid ? 16 : 10;
    public static int ControlRadius => SystemLook.IsMac && Desktop.Current.Glass == GlassKind.Liquid ? 10 : 6;

    /// <summary>The background of what opens above everything, like previews. On a Mac that is glass.</summary>
    public const string PanelBrush = "PanelBackgroundBrush";
    public static bool ConfirmsLast => true;

    /// <summary>The same as other windows, which the title bar goes with.</summary>
    public static Color Page(bool dark) => SystemLook.IsMac
        ? dark ? Color.FromRgb(38, 38, 38) : Color.FromRgb(245, 245, 245)
        : dark ? Color.FromRgb(34, 34, 38) : Color.FromRgb(250, 250, 251);

    public static Color Surface(bool dark) => SystemLook.IsMac
        ? dark ? Color.FromRgb(42, 42, 44) : Color.FromRgb(246, 246, 246)
        : dark ? Color.FromRgb(48, 48, 52) : Color.FromRgb(250, 250, 251);

    public static Color Popup(bool dark) => SystemLook.IsMac
        ? dark ? Color.FromRgb(50, 50, 52) : Color.FromRgb(246, 246, 246)
        : dark ? Color.FromRgb(54, 54, 58) : Color.FromRgb(255, 255, 255);
}
