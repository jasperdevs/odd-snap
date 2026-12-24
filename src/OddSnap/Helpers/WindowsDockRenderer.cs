using System.Drawing;
using System.Drawing.Drawing2D;

namespace OddSnap.Helpers;

public static partial class WindowsDockRenderer
{
    public static int SurfaceHeight => UiChrome.ScaledToolbarHeight;
    public static int IconButtonSize => UiChrome.ScaledToolbarButtonSize;
    public static int ButtonSpacing => UiChrome.ScaledToolbarButtonSpacing;
    public static int SurfacePadding => UiChrome.ScaledToolbarInnerPadding;
    public static int SurfaceRadius => UiChrome.ScaledSurfaceRadius;

    public static GraphicsPath RoundedRect(RectangleF rect, float radius)
    {
        var path = new GraphicsPath();
        float d = radius * 2f;
        path.AddArc(rect.X, rect.Y, d, d, 180, 90);
        path.AddArc(rect.Right - d, rect.Y, d, d, 270, 90);
        path.AddArc(rect.Right - d, rect.Bottom - d, d, d, 0, 90);
        path.AddArc(rect.X, rect.Bottom - d, d, d, 90, 90);
        path.CloseFigure();
        return path;
    }

    /// <summary>What every bar, picker and label stands on: one flat fill.</summary>
    public static void PaintSurface(Graphics g, RectangleF rect, float radius = -1f)
    {
        radius = radius < 0 ? SurfaceRadius : radius;
        bool isGlass = false;
        LeaveToGlass(g, rect, radius, ref isGlass);
        if (isGlass)
            return;
        using var path = RoundedRect(rect, radius);
        FillSharp(g, UiChrome.SurfacePill, path);
        if (Theme.Contrast is null)
            return;

        // Contrast themes tell surfaces apart by their outline.
        using var outline = new Pen(UiChrome.SurfaceStroke, 1f);
        g.DrawPath(outline, path);
    }

    /// <summary>On a Mac the system puts its own glass there.</summary>
    static partial void LeaveToGlass(Graphics g, RectangleF rect, float radius, ref bool isGlass);

    /// <summary>With its edges between the pixels, not on them, where they would be blurred. Whatever the caller had set.</summary>
    public static void FillSharp(Graphics g, Color color, GraphicsPath path)
    {
        var (smoothing, offset) = (g.SmoothingMode, g.PixelOffsetMode);
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.PixelOffsetMode = PixelOffsetMode.Half;
        g.FillPath(Capture.SketchRenderer.GetToolColorBrush(color), path);
        g.SmoothingMode = smoothing;
        g.PixelOffsetMode = offset;
    }

    /// <summary>Subtle button background for the rest, hover, pressed and selected states.</summary>
    public static void PaintButton(Graphics g, RectangleF rect, bool active, bool hovered, bool pressed = false)
    {
        if (!active && !hovered && !pressed)
            return;

        var color = active ? UiChrome.SurfaceSelected : pressed ? UiChrome.SurfacePressed : UiChrome.SurfaceHover;
        using var path = RoundedRect(rect, UiChrome.ScaledControlRadius);
        if (Theme.Contrast is not null)
        {
            // Contrast themes have no subtle fills, so outline the button instead.
            using var outline = new Pen(active ? UiChrome.SurfaceTextPrimary : UiChrome.SystemAccent, hovered || pressed ? 2f : 1f);
            g.DrawPath(outline, path);
            return;
        }

        FillSharp(g, color, path);
        if (active && hovered)
            FillSharp(g, UiChrome.SurfaceHover, path);
    }

    /// <summary>One of several choices, such as a tool. Returns the color for what goes on it.</summary>
    public static Color PaintChoice(Graphics g, RectangleF rect, bool selected, bool hovered)
    {
        if (!selected)
        {
            PaintButton(g, rect, active: false, hovered);
            return UiChrome.SurfaceTextPrimary;
        }

        PaintAccentButton(g, rect, hovered, pressed: false);
        return UiChrome.TextOnAccent;
    }

    /// <summary>Accent button, for the one primary action on a surface.</summary>
    public static void PaintAccentButton(Graphics g, RectangleF rect, bool hovered, bool pressed)
    {
        // Same opacity steps as AccentFillColorSecondary / Tertiary.
        int alpha = pressed ? 204 : hovered ? 230 : 255;
        using var path = RoundedRect(rect, UiChrome.ScaledControlRadius);
        FillSharp(g, Color.FromArgb(alpha, UiChrome.SystemAccent), path);
    }

    /// <summary>Keyboard focus rectangle: a contrasting outer ring and a thin inner ring.</summary>
    public static void PaintFocusRing(Graphics g, RectangleF rect)
    {
        using var outer = new Pen(UiChrome.SurfaceTextPrimary, 2f);
        using var inner = new Pen(UiChrome.SurfacePill, 1f);
        using var outerPath = RoundedRect(RectangleF.Inflate(rect, 1f, 1f), UiChrome.ScaledControlRadius + 1f);
        using var innerPath = RoundedRect(RectangleF.Inflate(rect, -0.5f, -0.5f), UiChrome.ScaledControlRadius - 0.5f);
        g.DrawPath(outer, outerPath);
        g.DrawPath(inner, innerPath);
    }

    public static void PaintIcon(Graphics g, string iconId, Rectangle bounds, Color color, bool active = false)
    {
        FluentIcons.DrawIcon(g, iconId, bounds, color, UiChrome.ScaleFloat(active ? 5.5f : 6.5f), active);
    }
}
