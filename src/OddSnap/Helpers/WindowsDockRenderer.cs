using System.Drawing;
using System.Drawing.Drawing2D;

namespace OddSnap.Helpers;

public static class WindowsDockRenderer
{
    public static int SurfaceHeight => UiChrome.ScaledToolbarHeight;
    public static int IconButtonSize => UiChrome.ScaledToolbarButtonSize;
    public static int ButtonSpacing => UiChrome.ScaledToolbarButtonSpacing;
    public static int SurfacePadding => UiChrome.ScaledToolbarInnerPadding;
    public static int SurfaceRadius => UiChrome.ScaledSurfaceRadius;

    /// <summary>Room a window needs around a surface so its shadow is not cut off.</summary>
    public const int ShadowExtent = 10;
    private const int ShadowLayers = 8;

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

    /// <summary>Windows 11 flyout surface: soft shadow, solid fill and a hairline stroke.</summary>
    public static void PaintSurface(Graphics g, RectangleF rect, float radius = -1f)
    {
        if (radius < 0)
            radius = SurfaceRadius;
        PaintShadow(g, rect, radius);

        using (var path = RoundedRect(rect, radius))
            g.FillPath(Capture.SketchRenderer.GetToolColorBrush(UiChrome.SurfacePill), path);

        using var strokePath = RoundedRect(RectangleF.Inflate(rect, -0.5f, -0.5f), Math.Max(1f, radius - 0.5f));
        using var stroke = new Pen(UiChrome.SurfaceStroke, 1f);
        g.DrawPath(stroke, strokePath);
    }

    /// <summary>Stacked translucent outlines that fade outward, so the edge looks blurred instead of banded.</summary>
    public static void PaintShadow(Graphics g, RectangleF rect, float radius)
    {
        using var brush = new SolidBrush(Color.FromArgb(UiChrome.IsDark ? 9 : 5, 0, 0, 0));
        for (int spread = ShadowLayers; spread >= 1; spread--)
        {
            var layer = RectangleF.Inflate(rect, spread, spread);
            layer.Offset(0, 2f);
            using var path = RoundedRect(layer, radius + spread);
            g.FillPath(brush, path);
        }
    }

    /// <summary>Subtle button background for the rest, hover, pressed and selected states.</summary>
    /// <param name="radius">Of the corners, or the usual one.</param>
    public static void PaintButton(Graphics g, RectangleF rect, bool active, bool hovered, bool pressed = false, float? radius = null)
    {
        if (!active && !hovered && !pressed)
            return;

        var color = active ? UiChrome.SurfaceSelected : pressed ? UiChrome.SurfacePressed : UiChrome.SurfaceHover;
        using var path = RoundedRect(rect, radius ?? UiChrome.ScaleFloat(4f));
        if (Theme.Contrast is not null)
        {
            // Contrast themes have no subtle fills, so outline the button instead.
            using var outline = new Pen(active ? UiChrome.SurfaceTextPrimary : UiChrome.SystemAccent, hovered || pressed ? 2f : 1f);
            g.DrawPath(outline, path);
            return;
        }

        using var brush = new SolidBrush(color);
        g.FillPath(brush, path);
        if (active && hovered)
        {
            brush.Color = UiChrome.SurfaceHover;
            g.FillPath(brush, path);
        }
    }

    /// <summary>The accent pill Windows draws under the selected item of a toolbar or selector.</summary>
    public static void PaintSelectionIndicator(Graphics g, RectangleF rect)
    {
        float width = UiChrome.ScaleFloat(16f), height = UiChrome.ScaleFloat(3f);
        using var pill = RoundedRect(new RectangleF(rect.X + (rect.Width - width) / 2f, rect.Bottom - height, width, height), height / 2f);
        using var accent = new SolidBrush(UiChrome.SystemAccent);
        g.FillPath(accent, pill);
    }

    /// <summary>Accent button, for the one primary action on a surface.</summary>
    public static void PaintAccentButton(Graphics g, RectangleF rect, bool hovered, bool pressed, float? radius = null)
    {
        // Same opacity steps as AccentFillColorSecondary / Tertiary.
        int alpha = pressed ? 204 : hovered ? 230 : 255;
        using var path = RoundedRect(rect, radius ?? UiChrome.ScaleFloat(4f));
        using var brush = new SolidBrush(Color.FromArgb(alpha, UiChrome.SystemAccent));
        g.FillPath(brush, path);
    }

    /// <summary>Keyboard focus rectangle: a contrasting outer ring and a thin inner ring.</summary>
    public static void PaintFocusRing(Graphics g, RectangleF rect, float? radius = null)
    {
        using var outer = new Pen(UiChrome.SurfaceTextPrimary, 2f);
        using var inner = new Pen(UiChrome.SurfacePill, 1f);
        using var outerPath = RoundedRect(RectangleF.Inflate(rect, 1f, 1f), radius + 1f ?? UiChrome.ScaleFloat(5f));
        using var innerPath = RoundedRect(RectangleF.Inflate(rect, -0.5f, -0.5f), radius - 0.5f ?? UiChrome.ScaleFloat(4f));
        g.DrawPath(outer, outerPath);
        g.DrawPath(inner, innerPath);
    }

    public static void PaintDivider(Graphics g, Point a, Point b)
    {
        using var pen = new Pen(UiChrome.SurfaceBorderSubtle, Math.Max(1f, UiChrome.ScaleFloat(1f)));
        g.DrawLine(pen, a, b);
    }

    public static void PaintIcon(Graphics g, string iconId, Rectangle bounds, Color color, bool active = false)
    {
        FluentIcons.DrawIcon(g, iconId, bounds, color, UiChrome.ScaleFloat(active ? 5.5f : 6.5f), active);
    }
}
