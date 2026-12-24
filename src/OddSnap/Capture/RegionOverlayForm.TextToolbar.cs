using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Text;
using OddSnap.Helpers;
using OddSnap.Models;
using OddSnap.Services;

namespace OddSnap.Capture;

/// <summary>
/// Floating text formatting bar shown while editing text:
/// [B][I] | [Outline][Shadow][Background][▾ style] | [color] | [− size +] | [Font ▾]
/// The ▾ opens a style popup with the outline thickness and background style.
/// </summary>
public sealed partial class RegionOverlayForm
{
    // Hover indices for the text toolbar.
    private const int TextBtnBold = 0, TextBtnItalic = 1, TextBtnStroke = 2, TextBtnShadow = 3, TextBtnBackground = 4,
        TextBtnFont = 5, TextBtnColor = 6, TextBtnStyle = 7, TextBtnSizeDown = 8, TextBtnSizeUp = 9, TextToolbarButtonCount = 10;

    private static float TextBarButton => UiChrome.ScaleFloat(32f);
    private static float TextBarGap => UiChrome.ScaleFloat(4f);
    private static float TextBarEdge => UiChrome.ScaleFloat(8f);
    private static float TextBarSeparator => UiChrome.ScaleFloat(12f);
    private static float TextBarStyleWidth => UiChrome.ScaleFloat(20f);
    private static float TextBarSizeButton => UiChrome.ScaleFloat(32f);
    private static float TextBarSizeLabel => UiChrome.ScaleFloat(36f);

    private static readonly float[] TextSizeSteps = { 10, 12, 14, 16, 18, 20, 24, 28, 32, 36, 40, 48, 56, 64, 72, 80, 96, 120 };

    private RectangleF _textStyleBtnRect;
    private RectangleF _textSizeDownBtnRect;
    private RectangleF _textSizeUpBtnRect;

    private static (Font label, Font glyph, Font letter, Font chevron) GetTextToolbarFonts()
    {
        // Segoe Fluent glyphs, like the Windows formatting toolbars.
        return (UiChrome.SharedFont(UiChrome.BodyText), UiChrome.SharedFont(UiChrome.IconText, icons: true), UiChrome.SharedFont(UiChrome.BodyText, FontStyle.Bold), UiChrome.SharedFont(UiChrome.SmallIconText, icons: true));
    }

    private string GetTextToolbarFontLabel()
        => _textFontFamily.Length > 14 ? _textFontFamily[..13] + "\u2026" : _textFontFamily;

    private static float MeasureTextToolbarWidth(float fontWidth)
        => TextBarEdge * 2
           + (TextBarButton * 2 + TextBarGap) + TextBarSeparator
           + (TextBarButton * 3 + TextBarGap * 2 + TextBarStyleWidth) + TextBarSeparator
           + TextBarButton + TextBarSeparator
           + (TextBarSizeButton * 2 + TextBarSizeLabel) + TextBarSeparator
           + fontWidth;

    private float MeasureTextToolbarFontWidth(Graphics g)
        => g.MeasureString(GetTextToolbarFontLabel(), GetTextToolbarFonts().label).Width + UiChrome.ScaleFloat(40f);

    private void PaintTextToolbar(Graphics g, RectangleF textRect)
    {
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.PixelOffsetMode = PixelOffsetMode.HighQuality;
        g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;
        EnsurePickerChrome();

        var (labelFont, glyphFont, letterFont, chevronFont) = GetTextToolbarFonts();
        float fontW = MeasureTextToolbarFontWidth(g);
        float totalH = TextBarButton + TextBarEdge * 2;
        _textToolbarRect = GetTextToolbarBounds(textRect, MeasureTextToolbarWidth(fontW), totalH);
        WindowsDockRenderer.PaintSurface(g, _textToolbarRect);

        float cx = _textToolbarRect.X + TextBarEdge;
        float cy = _textToolbarRect.Y + TextBarEdge;
        var textColor = UiChrome.SurfaceTextPrimary;
        var textBrush = SketchRenderer.GetToolColorBrush(textColor);

        RectangleF Button(float width, int hoverIndex, bool active)
        {
            var rect = new RectangleF(cx, cy, width, TextBarButton);
            WindowsDockRenderer.PaintButton(g, rect, active, _hoveredTextBtn == hoverIndex);
            cx += width;
            return rect;
        }

        void Space()
        {
            cx += TextBarSeparator;
        }

        void Glyph(RectangleF r, string glyph, Font font, Brush? brush = null)
            => g.DrawString(glyph, font, brush ?? textBrush, r, _iconFmt);

        // Office-style "A" glyph variants for outline, shadow and background.
        void LetterA(RectangleF r, bool outline, bool shadow, bool highlight)
        {
            using var path = new GraphicsPath();
            path.AddString("A", letterFont.FontFamily, (int)FontStyle.Bold, 17f, PointF.Empty, StringFormat.GenericTypographic);
            var b = path.GetBounds();
            using var m = new Matrix();
            m.Translate(r.X + (r.Width - b.Width) / 2f - b.X, r.Y + (r.Height - b.Height) / 2f - b.Y);
            path.Transform(m);
            if (highlight)
            {
                using var boxPath = RRect(RectangleF.Inflate(path.GetBounds(), 3f, 2f), 2f);
                g.FillPath(textBrush, boxPath);
                g.FillPath(SketchRenderer.GetToolColorBrush(UiChrome.SurfaceBackground), path);
                return;
            }
            if (shadow)
            {
                using var shadowPath = (GraphicsPath)path.Clone();
                using var offset = new Matrix();
                offset.Translate(1.5f, 1.5f);
                shadowPath.Transform(offset);
                g.FillPath(SketchRenderer.GetToolColorBrush(Color.FromArgb(110, textColor)), shadowPath);
            }
            if (outline)
            {
                using var pen = new Pen(textColor, 1.5f) { LineJoin = LineJoin.Round };
                g.DrawPath(pen, path);
            }
            else
            {
                g.FillPath(textBrush, path);
            }
        }

        // Bold / italic
        _textBoldBtnRect = Button(TextBarButton, TextBtnBold, _textBold);
        Glyph(_textBoldBtnRect, "", glyphFont);
        cx += TextBarGap;
        _textItalicBtnRect = Button(TextBarButton, TextBtnItalic, _textItalic);
        Glyph(_textItalicBtnRect, "", glyphFont);
        Space();

        // Outline / shadow / background, plus the style dropdown
        _textStrokeBtnRect = Button(TextBarButton, TextBtnStroke, _textStroke);
        LetterA(_textStrokeBtnRect, outline: true, shadow: false, highlight: false);
        cx += TextBarGap;
        _textShadowBtnRect = Button(TextBarButton, TextBtnShadow, _textShadow);
        LetterA(_textShadowBtnRect, outline: false, shadow: true, highlight: false);
        cx += TextBarGap;
        _textBackgroundBtnRect = Button(TextBarButton, TextBtnBackground, _textBackground);
        LetterA(_textBackgroundBtnRect, outline: false, shadow: false, highlight: true);
        _textStyleBtnRect = Button(TextBarStyleWidth, TextBtnStyle, _textStylePopupOpen);
        Glyph(_textStyleBtnRect, "", chevronFont, SketchRenderer.GetToolColorBrush(UiChrome.SurfaceTextSecondary));
        Space();

        // Text color: opens the same color picker as the main toolbar
        _textColorBtnRect = Button(TextBarButton, TextBtnColor, _colorPickerOpen && _colorPickerForText);
        PaintColorDot(g, _textColorBtnRect, _textColor);
        Space();

        // Font size stepper
        _textSizeDownBtnRect = Button(TextBarSizeButton, TextBtnSizeDown, false);
        Glyph(_textSizeDownBtnRect, "", chevronFont);
        var sizeRect = new RectangleF(cx, cy, TextBarSizeLabel, TextBarButton);
        g.DrawString(((int)Math.Round(_textFontSize)).ToString(), labelFont, textBrush, sizeRect, _iconFmt);
        cx += TextBarSizeLabel;
        _textSizeUpBtnRect = Button(TextBarSizeButton, TextBtnSizeUp, false);
        Glyph(_textSizeUpBtnRect, "", chevronFont);
        Space();

        // Font dropdown: name on the left, chevron on the right, like a Windows combo box
        _textFontBtnRect = Button(fontW, TextBtnFont, _fontPickerOpen);
        var nameRect = new RectangleF(_textFontBtnRect.X + UiChrome.ScaleFloat(8f), _textFontBtnRect.Y, _textFontBtnRect.Width - UiChrome.ScaleFloat(28f), _textFontBtnRect.Height);
        using (var leftFmt = new StringFormat(_iconFmt) { Alignment = StringAlignment.Near })
            g.DrawString(GetTextToolbarFontLabel(), labelFont, textBrush, nameRect, leftFmt);
        Glyph(new RectangleF(_textFontBtnRect.Right - UiChrome.ScaleFloat(24f), _textFontBtnRect.Y, UiChrome.ScaleFloat(16f), _textFontBtnRect.Height), "", chevronFont,
            SketchRenderer.GetToolColorBrush(UiChrome.SurfaceTextSecondary));

        g.TextRenderingHint = TextRenderingHint.SystemDefault;
        g.SmoothingMode = SmoothingMode.Default;
        g.PixelOffsetMode = PixelOffsetMode.None;
    }

    private int GetTextToolbarButtonAt(Point p)
    {
        if (_textBoldBtnRect.Contains(p)) return TextBtnBold;
        if (_textItalicBtnRect.Contains(p)) return TextBtnItalic;
        if (_textStrokeBtnRect.Contains(p)) return TextBtnStroke;
        if (_textShadowBtnRect.Contains(p)) return TextBtnShadow;
        if (_textBackgroundBtnRect.Contains(p)) return TextBtnBackground;
        if (_textStyleBtnRect.Contains(p)) return TextBtnStyle;
        if (_textColorBtnRect.Contains(p)) return TextBtnColor;
        if (_textSizeDownBtnRect.Contains(p)) return TextBtnSizeDown;
        if (_textSizeUpBtnRect.Contains(p)) return TextBtnSizeUp;
        if (_textFontBtnRect.Contains(p)) return TextBtnFont;
        return -1;
    }

    private RectangleF GetTextToolbarButtonRect(int index) => index switch
    {
        TextBtnBold => _textBoldBtnRect,
        TextBtnItalic => _textItalicBtnRect,
        TextBtnStroke => _textStrokeBtnRect,
        TextBtnShadow => _textShadowBtnRect,
        TextBtnBackground => _textBackgroundBtnRect,
        TextBtnStyle => _textStyleBtnRect,
        TextBtnColor => _textColorBtnRect,
        TextBtnSizeDown => _textSizeDownBtnRect,
        TextBtnSizeUp => _textSizeUpBtnRect,
        TextBtnFont => _textFontBtnRect,
        _ => RectangleF.Empty
    };

    private bool IsTextToolbarButtonOn(int index) => index switch
    {
        TextBtnBold => _textBold,
        TextBtnItalic => _textItalic,
        TextBtnStroke => _textStroke,
        TextBtnShadow => _textShadow,
        TextBtnBackground => _textBackground,
        _ => false
    };

    private static string GetTextToolbarTooltip(int index) => LocalizationService.Translate(index switch
    {
        TextBtnBold => "Bold",
        TextBtnItalic => "Italic",
        TextBtnStroke => "Outline",
        TextBtnShadow => "Shadow",
        TextBtnBackground => "Background",
        TextBtnStyle => "Outline and background options",
        TextBtnColor => "Text color",
        TextBtnSizeDown => "Decrease font size",
        TextBtnSizeUp => "Increase font size",
        TextBtnFont => "Font",
        _ => ""
    });

    /// <summary>Runs a text toolbar button. Returns false when the index is not a button.</summary>
    private bool InvokeTextToolbarButton(int index)
    {
        if (index < 0)
            return false;

        HideToolbarTooltip();
        switch (index)
        {
            case TextBtnBold:
                ApplyTextStyleChange(() => _textBold = !_textBold, relayout: true);
                break;
            case TextBtnItalic:
                ApplyTextStyleChange(() => _textItalic = !_textItalic, relayout: true);
                break;
            case TextBtnStroke:
                ApplyTextStyleChange(() => _textStroke = !_textStroke, relayout: false);
                break;
            case TextBtnShadow:
                ApplyTextStyleChange(() => _textShadow = !_textShadow, relayout: false);
                break;
            case TextBtnBackground:
                ApplyTextStyleChange(() => _textBackground = !_textBackground, relayout: true);
                break;
            case TextBtnStyle:
                ToggleTextStylePopup();
                break;
            case TextBtnSizeDown:
                StepTextSize(-1);
                break;
            case TextBtnSizeUp:
                StepTextSize(1);
                break;
            case TextBtnColor:
                _fontPickerOpen = false;
                HideFontSearchBox();
                _textStylePopupOpen = false;
                _colorPickerForText = true;
                _colorPickerOpen = !_colorPickerOpen;
                if (_colorPickerOpen)
                    SyncColorPickerFromToolColor();
                Invalidate();
                RefreshToolbar();
                break;
            case TextBtnFont:
                _colorPickerOpen = false;
                _textStylePopupOpen = false;
                _fontPickerOpen = !_fontPickerOpen;
                _fontPickerScroll = 0;
                _fontSearch = "";
                _filteredFonts = null;
                if (_fontPickerOpen)
                    ShowFontSearchBox();
                else
                    HideFontSearchBox();
                Invalidate();
                RefreshToolbar();
                break;
        }

        return true;
    }
    private void StepTextSize(int direction)
    {
        float next = direction > 0
            ? TextSizeSteps.FirstOrDefault(s => s > _textFontSize + 0.5f, TextSizeSteps[^1])
            : TextSizeSteps.LastOrDefault(s => s < _textFontSize - 0.5f, TextSizeSteps[0]);
        ApplyTextStyleChange(() => _textFontSize = next, relayout: true);
    }

    /// <summary>Applies a change to the text being edited and repaints it and the toolbar.</summary>
    private void ApplyTextStyleChange(Action change, bool relayout)
    {
        var oldRect = Rectangle.Round(GetActiveTextRect());
        var oldToolbar = Rectangle.Round(GetTextToolbarBounds());
        change();
        if (relayout)
        {
            InvalidateActiveTextLayout();
            UpdateTextBoxStyle();
            SyncTextBoxSize();
        }
        var newRect = Rectangle.Round(GetActiveTextRect());
        var newToolbar = Rectangle.Round(GetTextToolbarBounds());
        Invalidate(Rectangle.Union(
            Rectangle.Union(InflateForRepaint(oldRect, 24), InflateForRepaint(newRect, 24)),
            Rectangle.Union(InflateForRepaint(oldToolbar, 16), InflateForRepaint(newToolbar, 16))));
        RefreshOverlayUiChrome();
        _textBox?.Focus();
    }

    private RectangleF GetTextToolbarBounds()
        => GetTextToolbarBounds(GetActiveTextRect());

    private RectangleF GetTextToolbarBounds(RectangleF textRect)
    {
        if (textRect.IsEmpty)
            return RectangleF.Empty;

        using var tmpBmp = new Bitmap(1, 1);
        using var tmpG = Graphics.FromImage(tmpBmp);
        float fontW = MeasureTextToolbarFontWidth(tmpG);
        return GetTextToolbarBounds(textRect, MeasureTextToolbarWidth(fontW), TextBarButton + TextBarEdge * 2);
    }

    private RectangleF GetTextToolbarBounds(RectangleF textRect, float totalW, float totalH)
    {
        float tx = textRect.X;
        float ty = textRect.Y - totalH - UiChrome.ScaleFloat(8f);
        if (ty < 4) ty = textRect.Bottom + UiChrome.ScaleFloat(8f);
        tx = Math.Clamp(tx, 4f, Math.Max(4f, ClientSize.Width - totalW - 4f));
        ty = Math.Clamp(ty, 4f, Math.Max(4f, ClientSize.Height - totalH - 4f));
        return new RectangleF(tx, ty, totalW, totalH);
    }
}
