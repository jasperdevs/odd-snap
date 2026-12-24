using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Text;
using System.Windows.Media.Imaging;

namespace OddSnap.Helpers;

public static partial class ToolIcons
{
    /// <summary>
    /// Vector tool icon that follows the theme text brush: same family, ink size and color as
    /// the Segoe Fluent glyphs used on the other settings rows.
    /// </summary>
    public static System.Windows.FrameworkElement CreateToolIconElement(string toolId, double size)
    {
        var iconId = ToolToStreamlineId.TryGetValue(toolId, out var mapped) ? mapped : toolId;
        var geometry = StreamlineIcons.GetGeometry(iconId) ?? StreamlineIcons.GetGeometry("warning");
        var path = new System.Windows.Shapes.Path { Data = geometry };
        path.SetResourceReference(System.Windows.Shapes.Shape.FillProperty, "ThemeTextPrimaryBrush");
        var canvas = new System.Windows.Controls.Canvas { Width = 20, Height = 20 };
        canvas.Children.Add(path);
        return new System.Windows.Controls.Viewbox { Width = size, Height = size, Child = canvas };
    }

    public static BitmapSource RenderToolIconWpf(string toolId, char glyph, Color color, int size, bool active = false)
    {
        var iconId = ToolToStreamlineId.TryGetValue(toolId, out var mapped) ? mapped : toolId;

        return StreamlineIcons.RenderWpf(iconId, color, size, active)
               ?? StreamlineIcons.RenderWpf("warning", color, size)!;
    }

    public static BitmapSource RenderStickerWpf(Color color, int size)
    {
        var src = StreamlineIcons.RenderWpf("sticker", color, size);
        if (src != null) return src;
        return RenderShapeWpf(size, g => DrawSticker(g, size, color));
    }

    public static BitmapSource RenderRecordWpf(Color color, int size)
    {
        var src = StreamlineIcons.RenderWpf("record", color, size);
        if (src != null) return src;
        return RenderShapeWpf(size, g => DrawRecord(g, size, color));
    }

    public static BitmapSource RenderFolderWpf(Color color, int size)
    {
        var src = StreamlineIcons.RenderWpf("folder", color, size);
        if (src != null) return src;
        return RenderShapeWpf(size, g => DrawFolder(g, size, color));
    }

    public static BitmapSource RenderAiRedirectWpf(Color color, int size, bool active = false)
    {
        var src = StreamlineIcons.RenderWpf("ai_redirect", color, size, active);
        if (src != null) return src;

        return RenderShapeWpf(size, g =>
        {
            if (active)
                DrawAiRedirectSolid(g, size, color);
            else
                DrawAiRedirect(g, size, color);
        });
    }

    public static BitmapSource RenderGoogleLensWpf(Color color, int size, bool active = false)
    {
        return RenderShapeWpf(size, g => DrawGoogleLens(g, size, color, active));
    }

    private static BitmapSource RenderShapeWpf(int size, Action<Graphics> draw)
    {
        using var bmp = new Bitmap(size, size);
        using (var g = Graphics.FromImage(bmp))
        {
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;
            g.Clear(Color.Transparent);
            draw(g);
        }
        return BitmapPerf.ToBitmapSource(bmp);
    }
}
