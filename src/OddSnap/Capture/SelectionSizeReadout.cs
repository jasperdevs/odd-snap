using System.Drawing;
using System.Drawing.Text;
using System.Windows.Forms;
using OddSnap.Helpers;

namespace OddSnap.Capture;

internal static class SelectionSizeReadout
{
    private static int PadX => UiChrome.ScaleInt(8);
    private static int PadY => UiChrome.ScaleInt(4);
    private const int Gap = 3;

    /// <param name="onScreen">The selection as it is on the screen, when that is not its size in the picture. Empty keeps the label at the bottom right.</param>
    public static Rectangle GetBounds(Point cursor, Rectangle selection, Font font, Rectangle clientBounds, IReadOnlyList<string>? details = null, Rectangle? onScreen = null)
    {
        if (selection.Width <= 2 || selection.Height <= 2)
            return Rectangle.Empty;

        return CursorLabelPlacement.Place(cursor, onScreen ?? selection, Measure(BuildLines(selection, details), font), clientBounds, Gap);
    }

    public static void Draw(Graphics g, Point cursor, Rectangle selection, Font font, Rectangle clientBounds, IReadOnlyList<string>? details = null, Rectangle? onScreen = null)
    {
        if (selection.Width <= 2 || selection.Height <= 2)
            return;

        var oldTextHint = g.TextRenderingHint;
        var oldSmoothing = g.SmoothingMode;
        g.SmoothingMode = System.Drawing.Drawing2D.SmoothingMode.AntiAlias;
        g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;

        var lines = BuildLines(selection, details);
        var label = CursorLabelPlacement.Place(cursor, onScreen ?? selection, Measure(lines, font), clientBounds, Gap);
        WindowsDockRenderer.PaintSurface(g, label, UiChrome.ScaledControlRadius);

        int lineHeight = GetLineHeight(font);
        for (int i = 0; i < lines.Length; i++)
            g.DrawString(lines[i], font,
                SketchRenderer.GetToolColorBrush(i == 0 ? UiChrome.SurfaceTextPrimary : UiChrome.SurfaceTextSecondary),
                label.X + PadX, label.Y + PadY + lineHeight * i, StringFormat.GenericTypographic);

        g.TextRenderingHint = oldTextHint;
        g.SmoothingMode = oldSmoothing;
    }

    private static string[] BuildLines(Rectangle selection, IReadOnlyList<string>? details)
        => [$"{selection.Width} × {selection.Height}", .. details?.Where(detail => !string.IsNullOrWhiteSpace(detail)) ?? []];

    private static Size Measure(IReadOnlyList<string> lines, Font font)
    {
        int width = 1;
        foreach (var line in lines)
        {
            var size = TextRenderer.MeasureText(line, font, Size.Empty,
                TextFormatFlags.NoPadding | TextFormatFlags.SingleLine);
            width = Math.Max(width, size.Width);
        }

        return new Size(width + PadX * 2, GetLineHeight(font) * lines.Count + PadY * 2);
    }

    private static int GetLineHeight(Font font)
        => Math.Max(1, TextRenderer.MeasureText("0", font, Size.Empty,
            TextFormatFlags.NoPadding | TextFormatFlags.SingleLine).Height - 1);
}
