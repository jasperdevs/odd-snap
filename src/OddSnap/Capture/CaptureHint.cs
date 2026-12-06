using System.Drawing.Text;
using System.Windows.Forms;
using OddSnap.Helpers;
using OddSnap.Services;

namespace OddSnap.Capture;

/// <summary>
/// The "what to do now" prompt shown before a region is selected. Drawn on the same surface as the
/// capture toolbar so it stays readable over any screen content, at the top of the active monitor.
/// </summary>
internal static class CaptureHint
{
    private static readonly StringFormat TextFormat = new()
    {
        Alignment = StringAlignment.Center,
        LineAlignment = StringAlignment.Center,
        FormatFlags = StringFormatFlags.NoWrap
    };

    public static Font CreateFont() => UiChrome.ChromeFont(10.5f);

    /// <param name="virtualBounds">Screen area covered by the overlay; the result is relative to it.</param>
    public static Rectangle GetBounds(string hint, Font font, Rectangle virtualBounds)
    {
        var text = TextRenderer.MeasureText(LocalizationService.Translate(hint), font, Size.Empty,
            TextFormatFlags.NoPadding | TextFormatFlags.SingleLine);
        var monitor = Rectangle.Intersect(Screen.FromPoint(Cursor.Position).Bounds, virtualBounds);
        if (monitor.IsEmpty)
            monitor = virtualBounds;

        int width = text.Width + UiChrome.ScaleInt(36);
        int height = UiChrome.ScaleInt(40);
        return new Rectangle(
            monitor.X - virtualBounds.X + (monitor.Width - width) / 2,
            monitor.Y - virtualBounds.Y + UiChrome.ScaledToolbarTopMargin + WindowsDockRenderer.ShadowExtent,
            width,
            height);
    }

    public static void Draw(Graphics g, string hint, Font font, Rectangle bounds)
    {
        g.SmoothingMode = System.Drawing.Drawing2D.SmoothingMode.AntiAlias;
        g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;
        WindowsDockRenderer.PaintSurface(g, bounds);
        g.DrawString(LocalizationService.Translate(hint), font,
            SketchRenderer.GetToolColorBrush(UiChrome.SurfaceTextPrimary), bounds, TextFormat);
    }
}
