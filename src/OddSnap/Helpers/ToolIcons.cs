using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Text;
using System.Windows.Media.Imaging;

namespace OddSnap.Helpers;

/// <summary>
/// Shared rendering helpers for semantic tool icons.
/// Renders semantic tool icons through the shared Fluent icon facade.
/// </summary>
public static partial class ToolIcons
{
    /// <summary>Map from tool IDs to shared icon IDs where they differ.</summary>
    private static readonly Dictionary<string, string> ToolToStreamlineId = new()
    {
        ["_fullscreen"] = "fullscreen",
        ["_activeWindow"] = "activeWindow",
        ["_scrollCapture"] = "scrollCapture",
        ["_record"] = "record",
        ["_copyOnly"] = "copy",
        ["_recordGif"] = "record",
        ["_lastRegion"] = "lastRegion",
        ["_pinLast"] = "pin",
        ["_recent"] = "recent",
        ["_toolbar"] = "more",
    };

    /// <summary>The icon that the system has for this itself, if it has one.</summary>
    static partial void FindInSystem(string id, double size, ref System.Windows.FrameworkElement? element);

    /// <summary>
    /// Vector tool icon that follows the theme text brush: same family, ink size and color as
    /// the Segoe Fluent glyphs used on the other settings rows.
    /// </summary>
    public static System.Windows.FrameworkElement CreateToolIconElement(string toolId, double size)
    {
        var iconId = ToolToStreamlineId.TryGetValue(toolId, out var mapped) ? mapped : toolId;
        System.Windows.FrameworkElement? own = null;
        FindInSystem(iconId, size, ref own);
        if (own is not null)
            return own;

        var geometry = StreamlineIcons.GetGeometry(iconId) ?? StreamlineIcons.GetGeometry("warning");
        var path = new System.Windows.Shapes.Path { Data = geometry };
        path.SetResourceReference(System.Windows.Shapes.Shape.FillProperty, "ThemeTextPrimaryBrush");
        var canvas = new System.Windows.Controls.Canvas { Width = 20, Height = 20 };
        canvas.Children.Add(path);
        return new System.Windows.Controls.Viewbox { Width = size, Height = size, Child = canvas };
    }
}
