using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Text;
using System.Drawing.Imaging;
using System.Windows.Forms;
using OddSnap.Helpers;
using OddSnap.Models;

namespace OddSnap.Capture;

public sealed partial class RegionOverlayForm
{
    // Theme-keyed picker chrome cache. Picker repaints on hover/scroll, so per-paint
    // brush/pen allocations are observable. Rebuild only when the theme changes.
    private static SolidBrush? _pickerSearchBg, _pickerSearchHintBrush;
    private static SolidBrush? _pickerScrollTrackBrush, _pickerScrollThumbBrush;
    private static SolidBrush? _emojiPlaceholderBrush;
    private static Pen? _pickerFocusBorder, _pickerActiveBorder, _pickerCursorPen;
    private static Pen? _pickerSeparatorPen, _emojiPlaceholderPen;
    private static Font? _pickerSearchFont, _pickerSearchHintFont;
    private static int _pickerChromeKey;

    private static void EnsurePickerChrome()
    {
        int key = HashCode.Combine(
            UiChrome.SurfaceHover.ToArgb(),
            UiChrome.SurfaceTextPrimary.ToArgb(),
            UiChrome.SurfaceTextMuted.ToArgb(),
            UiChrome.SurfaceBorderStrong.ToArgb(),
            UiChrome.SurfaceBorderSubtle.ToArgb());
        if (_pickerSearchBg != null && _pickerChromeKey == key) return;

        _pickerSearchBg?.Dispose(); _pickerSearchHintBrush?.Dispose();
        _pickerScrollTrackBrush?.Dispose(); _pickerScrollThumbBrush?.Dispose();
        _emojiPlaceholderBrush?.Dispose();
        _pickerFocusBorder?.Dispose(); _pickerActiveBorder?.Dispose();
        _pickerCursorPen?.Dispose(); _pickerSeparatorPen?.Dispose();
        _emojiPlaceholderPen?.Dispose();

        var t = UiChrome.SurfaceTextPrimary;
        _pickerSearchBg = new SolidBrush(UiChrome.SurfaceHover);
        _pickerSearchHintBrush = new SolidBrush(UiChrome.SurfaceTextMuted);
        _pickerScrollTrackBrush = new SolidBrush(Color.FromArgb(12, t.R, t.G, t.B));
        _pickerScrollThumbBrush = new SolidBrush(Color.FromArgb(80, t.R, t.G, t.B));
        _emojiPlaceholderBrush = new SolidBrush(Color.FromArgb(18, t.R, t.G, t.B));
        _pickerFocusBorder = new Pen(UiChrome.SurfaceBorderStrong, 1f);
        _pickerActiveBorder = new Pen(UiChrome.SurfaceBorderSubtle, 1f);
        _pickerCursorPen = new Pen(t, 1.2f);
        _pickerSeparatorPen = new Pen(UiChrome.SurfaceBorderSubtle, 1f);
        _emojiPlaceholderPen = new Pen(Color.FromArgb(55, t.R, t.G, t.B), 1f);
        _pickerChromeKey = key;
    }

    /// <summary>Windows 11 text box: control fill, subtle stroke, accent underline while focused.</summary>
    private static void PaintPickerSearchBox(Graphics g, Rectangle rect)
    {
        using (var path = RRect(rect, 4))
        {
            g.FillPath(_pickerSearchBg!, path);
            g.DrawPath(_pickerActiveBorder!, path);
        }
        using var accent = new SolidBrush(UiChrome.SystemAccent);
        g.FillRectangle(accent, rect.X + 1, rect.Bottom - 2, rect.Width - 2, 2);
    }

    private static Font GetPickerSearchFont() => _pickerSearchFont ??= UiChrome.ChromeFont(10.5f);
    private static Font GetPickerSearchHintFont() => _pickerSearchHintFont ??= UiChrome.ChromeFont(8f);

    private static void DisposePickerChromeResources()
    {
        _pickerSearchBg?.Dispose();
        _pickerSearchHintBrush?.Dispose();
        _pickerScrollTrackBrush?.Dispose();
        _pickerScrollThumbBrush?.Dispose();
        _emojiPlaceholderBrush?.Dispose();
        _pickerFocusBorder?.Dispose();
        _pickerActiveBorder?.Dispose();
        _pickerCursorPen?.Dispose();
        _pickerSeparatorPen?.Dispose();
        _emojiPlaceholderPen?.Dispose();
        _pickerSearchFont?.Dispose();
        _pickerSearchHintFont?.Dispose();

        _pickerSearchBg = null;
        _pickerSearchHintBrush = null;
        _pickerScrollTrackBrush = null;
        _pickerScrollThumbBrush = null;
        _emojiPlaceholderBrush = null;
        _pickerFocusBorder = null;
        _pickerActiveBorder = null;
        _pickerCursorPen = null;
        _pickerSeparatorPen = null;
        _emojiPlaceholderPen = null;
        _pickerSearchFont = null;
        _pickerSearchHintFont = null;
        _pickerChromeKey = 0;
    }

    private void PaintEmojiPicker(Graphics g)
    {
        // Filter emojis by search
        var filtered = GetFilteredEmojiPalette();

        int cols = EmojiPickerColumns, emojiSize = EmojiPickerIconSize, pad = EmojiPickerPadding;
        int visibleRows = EmojiPickerVisibleRows;
        int totalRows = (filtered.Length + cols - 1) / cols;
        int gridH = visibleRows * (emojiSize + pad);
        int searchBarH = EmojiPickerSearchBarHeight;
        int pw = cols * (emojiSize + pad) + pad;
        int ph = searchBarH + pad + gridH + pad;

        _emojiPickerRect = PositionPopupFromAnchor(_toolbarRect, pw, ph);
        int px = _emojiPickerRect.X;
        int py = _emojiPickerRect.Y;

        g.SmoothingMode = SmoothingMode.AntiAlias;
        WindowsDockRenderer.PaintSurface(g, _emojiPickerRect);
        EnsurePickerChrome();

        // Search bar
        var searchRect = new Rectangle(px + pad, py + pad, pw - pad * 2, searchBarH);
        PaintPickerSearchBox(g, searchRect);
        g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;
        var searchFont = GetPickerSearchFont();
        string searchDisplay = _emojiSearch.Length > 0 ? _emojiSearch : "Search emoji...";
        var searchBrush = SketchRenderer.GetToolColorBrush(_emojiSearch.Length > 0
            ? UiChrome.SurfaceTextPrimary
            : UiChrome.SurfaceTextMuted);
        g.DrawString(searchDisplay, searchFont, searchBrush, searchRect.X + 10, searchRect.Y + 7);
        // Text cursor
        {
            float cursorX = _emojiSearch.Length > 0
                ? searchRect.X + 10 + g.MeasureString(_emojiSearch, searchFont).Width - 2
                : searchRect.X + 10;
            g.DrawLine(_pickerCursorPen!, cursorX, searchRect.Y + 8, cursorX, searchRect.Bottom - 8);
        }

        g.TextRenderingHint = TextRenderingHint.SystemDefault;

        // Emoji grid
        int gridY = py + pad + searchBarH + pad;
        int scrollRow = _emojiScrollOffset;
        int startIdx = scrollRow * cols;

        for (int i = 0; i < visibleRows * cols && (startIdx + i) < filtered.Length; i++)
        {
            int idx = startIdx + i;
            int col = i % cols, row = i / cols;
            int ex = px + pad + col * (emojiSize + pad);
            int ey = gridY + row * (emojiSize + pad);

            bool hovered = _emojiHovered == idx;
            if (hovered)
            {
                using var hoverPath = RRect(new RectangleF(ex - 3, ey - 3, emojiSize + 6, emojiSize + 6), 6);
                g.FillPath(_pickerSearchBg!, hoverPath);
            }

            if (_emojiRenderer.TryGetCachedEmoji(filtered[idx].emoji, EmojiPickerRenderSize, out var emojiBmp))
            {
                g.DrawImage(emojiBmp, ex + 2, ey + 2);
            }
            else
            {
                DrawEmojiPlaceholder(g, ex, ey, emojiSize);
            }
        }

        // Scroll indicator (rounded track + thumb)
        if (totalRows > visibleRows)
        {
            int trackH = gridH - 8;
            int trackX = px + pw - pad - 4;
            int trackY = gridY + 4;
            using var trackPath = RRect(new RectangleF(trackX, trackY, 4, trackH), 2);
            g.FillPath(_pickerScrollTrackBrush!, trackPath);
            int thumbH = Math.Max(12, trackH * visibleRows / totalRows);
            int thumbY = trackY + (int)((float)scrollRow / (totalRows - visibleRows) * (trackH - thumbH));
            using var thumbPath = RRect(new RectangleF(trackX, thumbY, 4, thumbH), 2);
            g.FillPath(_pickerScrollThumbBrush!, thumbPath);
        }

        g.SmoothingMode = SmoothingMode.Default;
    }

    private static void DrawEmojiPlaceholder(Graphics g, int x, int y, int size)
    {
        EnsurePickerChrome();
        var rect = new RectangleF(x + 5, y + 5, size - 10, size - 10);
        g.FillEllipse(_emojiPlaceholderBrush!, rect);
        g.DrawEllipse(_emojiPlaceholderPen!, rect);
    }

    private void PaintFontPicker(Graphics g)
    {
        var fonts = GetFilteredFonts();
        int itemH = FontPickerItemHeight, pad = FontPickerPad, visibleCount = FontPickerVisibleCount;
        int searchBarH = FontPickerSearchHeight;
        _fontPickerRect = GetFontPickerBounds();
        int px = _fontPickerRect.X, py = _fontPickerRect.Y, pw = _fontPickerRect.Width;

        g.SmoothingMode = SmoothingMode.AntiAlias;
        WindowsDockRenderer.PaintSurface(g, _fontPickerRect);
        EnsurePickerChrome();

        // Search bar
        var searchRect = new Rectangle(px + pad, py + pad, pw - pad * 2, searchBarH);
        PaintPickerSearchBox(g, searchRect);
        g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;
        string searchDisplay = _fontSearch.Length > 0 ? _fontSearch : "Search fonts...";
        var searchBrush = SketchRenderer.GetToolColorBrush(_fontSearch.Length > 0
            ? UiChrome.SurfaceTextPrimary : UiChrome.SurfaceTextMuted);
        var searchFont = GetPickerSearchFont();
        g.DrawString(searchDisplay, searchFont, searchBrush, searchRect.X + 10, searchRect.Y + 7);
        if (_fontSearch.Length > 0)
        {
            float cursorX = searchRect.X + 10 + g.MeasureString(_fontSearch, searchFont).Width - 2;
            g.DrawLine(_pickerCursorPen!, cursorX, searchRect.Y + 8, cursorX, searchRect.Bottom - 8);
        }
        g.TextRenderingHint = TextRenderingHint.SystemDefault;

        // Font list — clip to popup bounds so items don't bleed outside rounded corners
        int listY = py + pad + searchBarH + pad;
        int maxScroll = Math.Max(0, fonts.Length - visibleCount);
        var listClipRect = new Rectangle(px, listY, pw, _fontPickerRect.Bottom - listY);
        var clipState = g.Save();
        using (var clipPath = RRect(_fontPickerRect, UiChrome.ScaledPopupRadius))
        {
            g.SetClip(clipPath);
        }
        for (int i = 0; i < visibleCount && (_fontPickerScroll + i) < fonts.Length; i++)
        {
            int idx = _fontPickerScroll + i;
            string name = fonts[idx];
            int iy = listY + i * itemH;
            bool active = name == _textFontFamily;
            bool hovered = idx == _fontPickerHovered;

            // Windows 11 list item: subtle fill on hover/selection, accent pill on the selection.
            if (active || hovered)
            {
                var itemRect = new Rectangle(px + pad, iy + 1, pw - pad * 2, itemH - 2);
                using var itemPath = RRect(itemRect, 4);
                g.FillPath(_pickerSearchBg!, itemPath);
                if (active)
                {
                    using var pill = RRect(new RectangleF(itemRect.X, iy + (itemH - 16) / 2f, 3, 16), 1.5f);
                    using var accent = new SolidBrush(UiChrome.SystemAccent);
                    g.FillPath(accent, pill);
                }
            }

            // Cache font objects for perf
            if (!_fontCache.TryGetValue(name, out var font))
            {
                try { font = new Font(name, 10.5f); }
                catch { font = UiChrome.ChromeFont(10.5f); }
                _fontCache[name] = font;
            }
            var brush = SketchRenderer.GetToolColorBrush(UiChrome.SurfaceTextPrimary);
            g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;
            var nameSize = g.MeasureString(name, font);
            var nameRect = new RectangleF(px + pad + 12, iy + (itemH - nameSize.Height) / 2f, pw - pad * 2 - 12 - FontStarWidth, nameSize.Height);
            using (var nameFmt = new StringFormat { Trimming = StringTrimming.EllipsisCharacter, FormatFlags = StringFormatFlags.NoWrap })
                g.DrawString(name, font, brush, nameRect, nameFmt);

            // Star: filled for favorites, outline on hover so the list stays calm.
            bool favorite = IsFavoriteFont(name);
            if (favorite || hovered)
            {
                using var starFont = new Font("Segoe Fluent Icons", 9f, GraphicsUnit.Point);
                var starRect = GetFontStarRect(iy, itemH);
                var starBrush = SketchRenderer.GetToolColorBrush(favorite ? UiChrome.SurfaceTextPrimary : UiChrome.SurfaceTextSecondary);
                g.DrawString(favorite ? "" : "", starFont, starBrush, starRect, _iconFmt);
            }
            g.TextRenderingHint = TextRenderingHint.SystemDefault;
        }

        // Scroll indicator (rounded)
        if (fonts.Length > visibleCount)
        {
            int trackH = visibleCount * itemH - 8;
            int trackX = px + pw - pad - 4;
            int trackY = listY + 4;
            using var trackPath = RRect(new RectangleF(trackX, trackY, 4, trackH), 2);
            g.FillPath(_pickerScrollTrackBrush!, trackPath);
            int thumbH = Math.Max(12, trackH * visibleCount / fonts.Length);
            int thumbY = maxScroll > 0 ? trackY + (int)((float)_fontPickerScroll / maxScroll * (trackH - thumbH)) : trackY;
            using var thumbPath = RRect(new RectangleF(trackX, thumbY, 4, thumbH), 2);
            g.FillPath(_pickerScrollThumbBrush!, thumbPath);
        }
        g.Restore(clipState);

        g.SmoothingMode = SmoothingMode.Default;
    }

    private const int FontStarWidth = 32;

    // Star button at the right of a font row, left of the scrollbar.
    private RectangleF GetFontStarRect(int rowY, int itemH)
        => new(_fontPickerRect.Right - 8 - 8 - FontStarWidth + 4, rowY, FontStarWidth - 8, itemH);

    private static Font? _textToolbarFont, _textToolbarFontBold, _textToolbarFontItalic, _textToolbarFontSmall;

    private static (Font font, Font bold, Font italic, Font small) GetTextToolbarFonts()
    {
        _textToolbarFont ??= UiChrome.ChromeFont(10.5f);
        // Segoe Fluent glyphs for Bold/Italic, like the Windows formatting toolbars.
        _textToolbarFontBold ??= new Font("Segoe Fluent Icons", 12f, GraphicsUnit.Point);
        _textToolbarFontItalic ??= _textToolbarFontBold;
        _textToolbarFontSmall ??= UiChrome.ChromeFont(10.5f, FontStyle.Bold);
        return (_textToolbarFont, _textToolbarFontBold, _textToolbarFontItalic, _textToolbarFontSmall);
    }

    private void PaintTextToolbar(Graphics g, RectangleF textRect)
    {
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;
        EnsurePickerChrome();

        float btnH = 32, btnPad = 4, pad = 6, sepW = 12;

        var (uiFont, uiFontBold, uiFontItalic, uiFontSmall) = GetTextToolbarFonts();

        string fontLabel = _textFontFamily.Length > 14 ? _textFontFamily[..13] + ".." : _textFontFamily;
        var fontLabelSize = g.MeasureString(fontLabel, uiFont);

        float btnW = 32;
        float fontW = fontLabelSize.Width + 40;
        float totalW = btnW * 6 + btnPad * 5 + sepW + fontW + pad * 2;
        float totalH = btnH + pad * 2;
        _textToolbarRect = GetTextToolbarBounds(textRect, totalW, totalH);
        float tx = _textToolbarRect.X;
        float ty = _textToolbarRect.Y;

        WindowsDockRenderer.PaintSurface(g, _textToolbarRect);

        float cx = tx + pad;
        float cy = ty + pad;

        int btnIdx = 0;
        var textColor = UiChrome.SurfaceTextPrimary;
        void DrawToggleBtn(ref RectangleF rect, float x, bool active, Action<RectangleF> drawGlyph)
        {
            rect = new RectangleF(x, cy, btnW, btnH);
            bool hovered = _hoveredTextBtn == btnIdx;
            WindowsDockRenderer.PaintButton(g, rect, active, hovered);
            drawGlyph(rect);
            btnIdx++;
        }

        // Office-style "A" glyph variants for outline, shadow and highlight.
        void DrawLetterA(RectangleF r, bool outline, bool shadow, bool highlight)
        {
            using var path = new GraphicsPath();
            float em = 17f;
            path.AddString("A", uiFontSmall.FontFamily, (int)FontStyle.Bold, em, PointF.Empty, StringFormat.GenericTypographic);
            var b = path.GetBounds();
            using var m = new Matrix();
            m.Translate(r.X + (r.Width - b.Width) / 2f - b.X, r.Y + (r.Height - b.Height) / 2f - b.Y);
            path.Transform(m);
            if (highlight)
            {
                var box = RectangleF.Inflate(path.GetBounds(), 3f, 2f);
                using var boxPath = RRect(box, 2f);
                g.FillPath(SketchRenderer.GetToolColorBrush(textColor), boxPath);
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
                g.FillPath(SketchRenderer.GetToolColorBrush(textColor), path);
            }
        }

        void DrawGlyph(RectangleF r, string glyph)
            => g.DrawString(glyph, uiFontBold, SketchRenderer.GetToolColorBrush(textColor), r, _iconFmt);

        DrawToggleBtn(ref _textBoldBtnRect, cx, _textBold, r => DrawGlyph(r, "\uE8DD"));
        cx += btnW + btnPad;
        DrawToggleBtn(ref _textItalicBtnRect, cx, _textItalic, r => DrawGlyph(r, "\uE8DB"));
        cx += btnW + btnPad;
        DrawToggleBtn(ref _textStrokeBtnRect, cx, _textStroke, r => DrawLetterA(r, outline: true, shadow: false, highlight: false));
        cx += btnW + btnPad;
        DrawToggleBtn(ref _textShadowBtnRect, cx, _textShadow, r => DrawLetterA(r, outline: false, shadow: true, highlight: false));
        cx += btnW + btnPad;
        DrawToggleBtn(ref _textBackgroundBtnRect, cx, _textBackground, r => DrawLetterA(r, outline: false, shadow: false, highlight: true));
        cx += btnW + btnPad;
        // Text color: swatch of the current color; opens the same color picker as the main toolbar.
        btnIdx = 6; // hover index 5 belongs to the font button
        DrawToggleBtn(ref _textColorBtnRect, cx, _colorPickerOpen && _colorPickerForText, r =>
        {
            var swatch = new RectangleF(r.X + (r.Width - 16) / 2f, r.Y + (r.Height - 16) / 2f, 16, 16);
            g.FillEllipse(SketchRenderer.GetToolColorBrush(_toolColor), swatch);
            using var ring = new Pen(UiChrome.SurfaceBorderStrong, 1f);
            g.DrawEllipse(ring, swatch);
        });
        cx += btnW;

        // Separator between toggle buttons and font selector
        {
            float sepX = cx + sepW / 2f;
            g.DrawLine(_pickerSeparatorPen!, sepX, cy + 5, sepX, cy + btnH - 5);
        }
        cx += sepW;

        // Font selector
        _textFontBtnRect = new RectangleF(cx, cy, fontW, btnH);
        {
            bool fontHovered = _hoveredTextBtn == 5;
            WindowsDockRenderer.PaintButton(g, _textFontBtnRect, _fontPickerOpen, fontHovered);
        }
        // Font dropdown: name on the left, chevron on the right, like a Windows combo box.
        var fontBrush = SketchRenderer.GetToolColorBrush(UiChrome.SurfaceTextPrimary);
        var labelRect = new RectangleF(_textFontBtnRect.X + 8, _textFontBtnRect.Y, _textFontBtnRect.Width - 28, _textFontBtnRect.Height);
        using (var leftFmt = new StringFormat(_iconFmt) { Alignment = StringAlignment.Near })
            g.DrawString(fontLabel, uiFont, fontBrush, labelRect, leftFmt);
        using (var chevronFont = new Font("Segoe Fluent Icons", 7.5f, GraphicsUnit.Point))
        {
            var chevronRect = new RectangleF(_textFontBtnRect.Right - 22, _textFontBtnRect.Y, 16, _textFontBtnRect.Height);
            g.DrawString("\uE70D", chevronFont, SketchRenderer.GetToolColorBrush(UiChrome.SurfaceTextSecondary), chevronRect, _iconFmt);
        }

        g.TextRenderingHint = TextRenderingHint.SystemDefault;
        g.SmoothingMode = SmoothingMode.Default;
    }

    private RectangleF GetTextToolbarBounds()
        => GetTextToolbarBounds(GetActiveTextRect());

    private RectangleF GetTextToolbarBounds(RectangleF textRect)
    {
        if (textRect.IsEmpty)
            return RectangleF.Empty;

        float btnH = 32, btnPad = 4, pad = 6, sepW = 12;
        var (uiFont, _, _, _) = GetTextToolbarFonts();
        string fontLabel = _textFontFamily.Length > 14 ? _textFontFamily[..13] + ".." : _textFontFamily;
        using var tmpBmp = new Bitmap(1, 1);
        using var tmpG = Graphics.FromImage(tmpBmp);
        var fontLabelSize = tmpG.MeasureString(fontLabel, uiFont);

        float btnW = 32;
        float fontW = fontLabelSize.Width + 40;
        float totalW = btnW * 6 + btnPad * 5 + sepW + fontW + pad * 2;
        float totalH = btnH + pad * 2;
        return GetTextToolbarBounds(textRect, totalW, totalH);
    }

    private RectangleF GetTextToolbarBounds(RectangleF textRect, float totalW, float totalH)
    {
        float tx = textRect.X;
        float ty = textRect.Y - totalH - 8;
        if (ty < 4) ty = textRect.Bottom + 8;
        tx = Math.Clamp(tx, 4f, Math.Max(4f, ClientSize.Width - totalW - 4f));
        ty = Math.Clamp(ty, 4f, Math.Max(4f, ClientSize.Height - totalH - 4f));
        return new RectangleF(tx, ty, totalW, totalH);
    }
}
