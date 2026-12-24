using OddSnap.Toolkit;

namespace OddSnap.Helpers;

public static partial class WindowsDockRenderer
{
    static partial void LeaveToGlass(Graphics g, RectangleF rect, float radius, ref bool isGlass)
    {
        isGlass = Desktop.Current.Glass != GlassKind.None && g.AddGlass(rect, radius);
        if (!isGlass || Desktop.Current.Glass != GlassKind.Liquid)
            return;
        // For the text, as on the glass of windows.
        using var path = RoundedRect(RectangleF.Inflate(rect, -1, -1), Math.Max(1, radius - 1));
        FillSharp(g, Color.FromArgb(135, UiChrome.SurfacePill), path);
    }
}
