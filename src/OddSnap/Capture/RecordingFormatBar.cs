using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Text;
using System.Windows.Forms;
using OddSnap.Helpers;
using OddSnap.Models;
using OddSnap.Services;

namespace OddSnap.Capture;

/// <summary>What to do, and a button for every format, at the top of the screen while choosing the area.</summary>
internal sealed class RecordingFormatBar
{
    internal static readonly (RecordingFormat Format, string Label)[] Formats =
        [(RecordingFormat.GIF, "GIF"), (RecordingFormat.MP4, "MP4"), (RecordingFormat.WebM, "WebM"), (RecordingFormat.MKV, "MKV")];

    private static readonly StringFormat Centered = new()
    {
        Alignment = StringAlignment.Center,
        LineAlignment = StringAlignment.Center,
        FormatFlags = StringFormatFlags.NoWrap
    };

    private readonly string _hint;
    private readonly Font _font;
    private readonly Rectangle _hintBounds;
    private readonly Rectangle[] _buttons = new Rectangle[Formats.Length];

    /// <param name="virtualBounds">Screen area covered by the overlay; everything here is relative to it.</param>
    public RecordingFormatBar(string hint, Font font, Rectangle virtualBounds)
    {
        _hint = LocalizationService.Translate(hint);
        _font = font;
        int padding = UiChrome.ScaleInt(6), gap = UiChrome.ScaleInt(2), height = UiChrome.ScaleInt(32);
        int hintWidth = Measure(_hint) + UiChrome.ScaleInt(28);
        var widths = Formats.Select(format => Measure(format.Label) + UiChrome.ScaleInt(24)).ToArray();

        var monitor = Rectangle.Intersect(Screen.FromPoint(Cursor.Position).Bounds, virtualBounds);
        if (monitor.IsEmpty)
            monitor = virtualBounds;
        int width = padding * 2 + hintWidth + widths.Sum() + gap * (widths.Length - 1);
        Bounds = new Rectangle(
            monitor.X - virtualBounds.X + (monitor.Width - width) / 2,
            monitor.Y - virtualBounds.Y + UiChrome.ScaledToolbarTopMargin + WindowsDockRenderer.ShadowExtent,
            width,
            height + padding * 2);

        _hintBounds = new Rectangle(Bounds.X + padding, Bounds.Y, hintWidth, Bounds.Height);
        int x = _hintBounds.Right;
        for (int i = 0; i < widths.Length; i++)
        {
            _buttons[i] = new Rectangle(x, Bounds.Y + padding, widths[i], height);
            x += widths[i] + gap;
        }
    }

    public Rectangle Bounds { get; }

    public RecordingFormat? Hovered { get; set; }

    public RecordingFormat? FormatAt(Point point)
    {
        int index = Array.FindIndex(_buttons, button => button.Contains(point));
        return index < 0 ? null : Formats[index].Format;
    }

    public void Paint(Graphics g, RecordingFormat selected)
    {
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;
        WindowsDockRenderer.PaintSurface(g, Bounds);
        var text = SketchRenderer.GetToolColorBrush(UiChrome.SurfaceTextPrimary);
        g.DrawString(_hint, _font, text, _hintBounds, Centered);
        for (int i = 0; i < _buttons.Length; i++)
        {
            bool active = Formats[i].Format == selected;
            WindowsDockRenderer.PaintButton(g, _buttons[i], active, Hovered == Formats[i].Format);
            if (active)
                WindowsDockRenderer.PaintSelectionIndicator(g, _buttons[i]);
            g.DrawString(Formats[i].Label, _font, text, _buttons[i], Centered);
        }
    }

    private int Measure(string text)
        => TextRenderer.MeasureText(text, _font, Size.Empty, TextFormatFlags.NoPadding | TextFormatFlags.SingleLine).Width;
}
