using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Text;
using OddSnap.Helpers;
using OddSnap.Models;

namespace OddSnap.Capture;

/// <summary>
/// Text style popup (opened from the ▾ in the text toolbar): outline thickness slider and
/// background style, drawn like Windows 11 slider and segmented controls.
/// </summary>
public sealed partial class RegionOverlayForm
{
    private const int StylePopupWidth = 248;
    private const int StylePopupPadding = 12;
    private const int StyleLabelHeight = 20;
    private const int StyleSliderHeight = 24;
    private const int StyleSegmentHeight = 32;

    private static readonly (TextBackgroundStyle Style, string Label)[] BackgroundStyleOptions =
    {
        (TextBackgroundStyle.Fill, "Color"),
        (TextBackgroundStyle.Dark, "Dark"),
        (TextBackgroundStyle.Light, "Light"),
    };

    private bool _textStylePopupOpen;
    private Rectangle _textStylePopupRect;
    private bool _textStyleSliderDrag;

    private static int StylePopupHeight =>
        StylePopupPadding + StyleLabelHeight + StyleSliderHeight + 12 + StyleLabelHeight + 6 + StyleSegmentHeight + StylePopupPadding;

    private Rectangle GetTextStylePopupBounds()
    {
        if (!_textStylePopupOpen || _textStyleBtnRect.Width <= 0)
            return Rectangle.Empty;

        var anchor = Rectangle.Round(_textStyleBtnRect);
        var client = new Rectangle(0, 0, ClientSize.Width, ClientSize.Height);
        int x = Math.Clamp(anchor.X - 60, client.Left + 4, Math.Max(client.Left + 4, client.Right - StylePopupWidth - 4));
        int y = anchor.Bottom + 12;
        if (y + StylePopupHeight > client.Bottom - 4)
            y = Math.Max(client.Top + 4, anchor.Y - StylePopupHeight - 12);
        return new Rectangle(x, y, StylePopupWidth, StylePopupHeight);
    }

    private Rectangle StyleSliderRect => new(
        _textStylePopupRect.X + StylePopupPadding,
        _textStylePopupRect.Y + StylePopupPadding + StyleLabelHeight,
        _textStylePopupRect.Width - StylePopupPadding * 2,
        StyleSliderHeight);

    private Rectangle GetBackgroundSegmentRect(int index)
    {
        int top = StyleSliderRect.Bottom + 12 + StyleLabelHeight + 6;
        int width = (_textStylePopupRect.Width - StylePopupPadding * 2) / BackgroundStyleOptions.Length;
        return new Rectangle(_textStylePopupRect.X + StylePopupPadding + index * width, top, width, StyleSegmentHeight);
    }

    private void PaintTextStylePopup(Graphics g)
    {
        _textStylePopupRect = GetTextStylePopupBounds();
        if (_textStylePopupRect.IsEmpty)
            return;

        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;
        WindowsDockRenderer.PaintSurface(g, _textStylePopupRect);
        EnsurePickerChrome();

        var font = GetPickerSearchFont();
        var primary = SketchRenderer.GetToolColorBrush(UiChrome.SurfaceTextPrimary);
        var secondary = SketchRenderer.GetToolColorBrush(UiChrome.SurfaceTextSecondary);
        using var right = new StringFormat { Alignment = StringAlignment.Far };

        // Outline thickness
        var labelRow = new RectangleF(_textStylePopupRect.X + StylePopupPadding, _textStylePopupRect.Y + StylePopupPadding,
            _textStylePopupRect.Width - StylePopupPadding * 2, StyleLabelHeight);
        g.DrawString("Outline", font, primary, labelRow.Location);
        g.DrawString(_textStroke ? $"{_textStrokeWidth:0} px" : "Off", font, secondary, labelRow, right);

        var slider = StyleSliderRect;
        float t = (_textStrokeWidth - TextStyleDefaults.MinStrokeWidth) / (TextStyleDefaults.MaxStrokeWidth - TextStyleDefaults.MinStrokeWidth);
        float trackY = slider.Y + slider.Height / 2f;
        float thumbX = slider.X + 9 + t * (slider.Width - 18);
        var accent = UiChrome.SystemAccent;
        using (var rest = RRect(new RectangleF(slider.X + 9, trackY - 2, slider.Width - 18, 4), 2))
            g.FillPath(SketchRenderer.GetToolColorBrush(UiChrome.SurfaceBorderStrong), rest);
        using (var filled = RRect(new RectangleF(slider.X + 9, trackY - 2, Math.Max(4, thumbX - slider.X - 9), 4), 2))
            g.FillPath(SketchRenderer.GetToolColorBrush(_textStroke ? accent : UiChrome.SurfaceTextMuted), filled);
        // Windows 11 slider thumb: light ring with an accent center
        var thumb = new RectangleF(thumbX - 10, trackY - 10, 20, 20);
        g.FillEllipse(SketchRenderer.GetToolColorBrush(UiChrome.SurfaceElevated), thumb);
        using (var ring = new Pen(UiChrome.SurfaceBorderStrong, 1f))
            g.DrawEllipse(ring, thumb);
        g.FillEllipse(SketchRenderer.GetToolColorBrush(_textStroke ? accent : UiChrome.SurfaceTextMuted), RectangleF.Inflate(thumb, -5, -5));

        // Background style
        g.DrawString("Background", font, primary, slider.X, slider.Bottom + 12);
        for (int i = 0; i < BackgroundStyleOptions.Length; i++)
        {
            var seg = GetBackgroundSegmentRect(i);
            var inner = RectangleF.Inflate(seg, -2, 0);
            bool selected = _textBackgroundStyle == BackgroundStyleOptions[i].Style;
            WindowsDockRenderer.PaintButton(g, inner, selected, false);
            if (selected)
            {
                using var underline = RRect(new RectangleF(inner.X + inner.Width / 2f - 8, inner.Bottom - 3, 16, 3), 1.5f);
                g.FillPath(SketchRenderer.GetToolColorBrush(accent), underline);
            }
            g.DrawString(BackgroundStyleOptions[i].Label, font, primary, inner, _iconFmt);
        }

        g.TextRenderingHint = TextRenderingHint.SystemDefault;
        g.SmoothingMode = SmoothingMode.Default;
    }

    private void ToggleTextStylePopup()
    {
        _textStylePopupOpen = !_textStylePopupOpen;
        if (_textStylePopupOpen)
        {
            _colorPickerOpen = false;
            _fontPickerOpen = false;
            HideFontSearchBox();
        }
        Invalidate();
        RefreshToolbar();
    }

    private bool HandleTextStylePopupClick(Point p)
    {
        if (!_textStylePopupOpen || !_textStylePopupRect.Contains(p))
            return false;

        var slider = StyleSliderRect;
        slider.Inflate(0, 6);
        if (slider.Contains(p))
        {
            _textStyleSliderDrag = true;
            UpdateStrokeWidthFromPointer(p);
            return true;
        }

        for (int i = 0; i < BackgroundStyleOptions.Length; i++)
        {
            if (!GetBackgroundSegmentRect(i).Contains(p))
                continue;

            var style = BackgroundStyleOptions[i].Style;
            ApplyTextStyleChange(() =>
            {
                _textBackgroundStyle = style;
                _textBackground = true; // picking a background style turns the background on
            }, relayout: true);
            RefreshToolbar();
            return true;
        }

        return true; // absorb clicks inside the popup
    }

    private bool HandleTextStyleSliderDrag(Point p)
    {
        if (!_textStyleSliderDrag)
            return false;

        UpdateStrokeWidthFromPointer(p);
        return true;
    }

    private bool EndTextStyleSliderDrag()
    {
        if (!_textStyleSliderDrag)
            return false;

        _textStyleSliderDrag = false;
        return true;
    }

    private void UpdateStrokeWidthFromPointer(Point p)
    {
        var slider = StyleSliderRect;
        float t = Math.Clamp((p.X - slider.X - 9) / (float)Math.Max(1, slider.Width - 18), 0f, 1f);
        float width = (float)Math.Round(TextStyleDefaults.MinStrokeWidth + t * (TextStyleDefaults.MaxStrokeWidth - TextStyleDefaults.MinStrokeWidth));
        if (Math.Abs(width - _textStrokeWidth) < 0.01f && _textStroke)
            return;

        ApplyTextStyleChange(() =>
        {
            _textStrokeWidth = width;
            _textStroke = true; // moving the slider turns the outline on
        }, relayout: false);
        RefreshToolbar();
    }
}
