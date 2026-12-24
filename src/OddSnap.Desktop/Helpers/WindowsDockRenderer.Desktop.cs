using OddSnap.Toolkit;

namespace OddSnap.Helpers;

public static partial class WindowsDockRenderer
{
    static partial void LeaveToGlass(Graphics g, RectangleF rect, float radius, ref bool isGlass) =>
        isGlass = Desktop.Current.Glass != GlassKind.None && g.AddGlass(rect, radius);
}
