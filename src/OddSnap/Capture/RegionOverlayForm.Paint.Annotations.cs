using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Text;
using System.Drawing.Imaging;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Windows.Forms;
using System.Linq;
using OddSnap.Helpers;
using OddSnap.Models;

namespace OddSnap.Capture;

public sealed partial class RegionOverlayForm
{
    // This method only renders live previews for the in-progress tool state.
    private void PaintAnnotations(Graphics g)
    {
        var cursorPoint = GetLiveAnnotationCursorPoint();

        // Active tool previews
        if (_mode == CaptureMode.Eraser && _isEraserDragging)
        {
            var pr = NormRect(_eraserStart, cursorPoint);
            if (pr.Width > 0 && pr.Height > 0)
            {
                g.FillRectangle(SketchRenderer.GetToolColorBrush(Color.FromArgb(180, _eraserColor)), pr);
                g.DrawRectangle(GetThemeDashPen(), pr);
            }
        }
        if (_mode == CaptureMode.Blur && _isBlurring)
        {
            var pr = NormRect(_blurStart, cursorPoint);
            if (pr.Width > 2 && pr.Height > 2)
                PaintBlurRect(g, pr);
        }
        if (_mode == CaptureMode.Blackout && _isBlurring)
            PaintBlackout(g, NormRect(_blurStart, cursorPoint));
        if (_mode == CaptureMode.Spotlight && _isBlurring)
            PaintSpotlightPreview(g, NormRect(_blurStart, cursorPoint));
        if (_mode == CaptureMode.CutOut)
            PaintCutOutPreview(g, cursorPoint);
        if (_mode == CaptureMode.Highlight && _isHighlighting)
        {
            var pr = NormRect(_highlightStart, cursorPoint);
            if (pr.Width > 1 && pr.Height > 1)
                SketchRenderer.DrawHighlightRect(g, pr, DefaultHighlightColor);
        }
        if (_mode == CaptureMode.Ruler && _isRulerDragging)
            PaintRuler(g, _rulerStart, GetRulerEnd(cursorPoint));
        if (GetDrawingInProgress(cursorPoint) is { } drawing)
            RenderAnnotationTo(g, drawing);

        // Active text input (TextBox is off-screen for input, we paint visually here)
        if (_isTyping)
        {
            var fontStyle = FontStyle.Regular;
            if (_textBold) fontStyle |= FontStyle.Bold;
            if (_textItalic) fontStyle |= FontStyle.Italic;
            var font = GetAnnotationFont(_textFontFamily, _textFontSize, fontStyle);
            string display = _textBuffer.Length > 0 ? _textBuffer : "Type here...";
            var textSize = g.MeasureString(display, font);
            int selectionStart = _textBox?.SelectionStart ?? 0;
            int selectionLength = _textBox?.SelectionLength ?? 0;

            // Dashed selection border — use cached rect so handles match hit areas
            var textRect = GetActiveTextRect();
            g.DrawRectangle(GetThemeDashPen(), textRect.X, textRect.Y, textRect.Width, textRect.Height);

            foreach (var h in _activeTextHandleCache)
                WindowsHandleRenderer.Paint(g, h);

            if (_textBuffer.Length > 0 && selectionLength > 0)
            {
                float selX = _textPos.X + MeasureTextPrefixWidth(_textBuffer, selectionStart, font);
                float selW = Math.Max(2f, MeasureTextPrefixWidth(_textBuffer, selectionStart + selectionLength, font) - MeasureTextPrefixWidth(_textBuffer, selectionStart, font));
                var selRect = new RectangleF(selX - 1, textRect.Y + 3, selW + 2, Math.Max(16f, textRect.Height - 6));
                g.FillRectangle(GetTextSelectionBrush(), selRect);
            }

            // Render text with stroke/shadow
            if (_textBuffer.Length > 0)
            {
                PaintExcalidrawText(g, _textPos, _textBuffer, _textFontSize, _textColor,
                    _textBold, _textItalic, _textStroke, _textShadow, _textBackground, _textFontFamily,
                    _textStrokeWidth, _textBackgroundStyle);
            }
            else
            {
                if (_textBackground)
                {
                    var bgRect = GetActiveTextRect();
                    using var bgPath = SketchRenderer.RoundedRect(bgRect, 8f);
                    g.FillPath(SketchRenderer.GetToolColorBrush(_textColor), bgPath);
                    g.DrawPath(TextBackgroundStrokePen, bgPath);
                }
                g.DrawString(display, font, GetPlaceholderBrush(), _textPos.X, _textPos.Y);
            }

            // Blinking caret: draw a standard I-beam inside the text frame, not inside glyph strokes.
            if (selectionLength == 0)
            {
                float cursorX;
                int caretIndex = _textBox?.SelectionStart ?? _textBuffer.Length;
                if (_textBuffer.Length > 0)
                {
                    cursorX = _textPos.X + MeasureTextPrefixWidth(_textBuffer, caretIndex, font) - 1;
                }
                else
                {
                    cursorX = _textPos.X;
                }

                float blinkAlpha = (float)(Math.Sin(Environment.TickCount64 / 400.0 * Math.PI) * 0.5 + 0.5);
                int alpha = (int)(blinkAlpha * 220);
                var caretColor = Color.FromArgb(alpha, UiChrome.SurfaceTextPrimary.R, UiChrome.SurfaceTextPrimary.G, UiChrome.SurfaceTextPrimary.B);
                float caretTop = textRect.Y + 3;
                float caretBottom = textRect.Bottom - 3;
                _caretPen.Color = caretColor;
                g.DrawLine(_caretPen, cursorX, caretTop, cursorX, caretBottom);
            }

            // Inline text formatting toolbar above text
            PaintTextToolbar(g, textRect);
        }

        // Emoji placing preview (follow cursor)
        if (_mode == CaptureMode.Emoji && _isPlacingEmoji && _selectedEmoji != null)
        {
            PaintEmojiAnnotation(g, new Point(cursorPoint.X - (int)(_emojiPlaceSize / 2), cursorPoint.Y - (int)(_emojiPlaceSize / 2)),
                _selectedEmoji, _emojiPlaceSize, 0.6f);
        }

        // Magnifier preview: one glass follows the pointer until the click puts it down.
        if (ShouldPreviewMagnifier(cursorPoint))
            PaintMagnifierAt(g, CreateMagnifier(cursorPoint));

        PaintGlobalSnapGuides(g);

        if (_selectPreviewAnnotation is not null)
            RenderAnnotationTo(g, _selectPreviewAnnotation);

        // Color/emoji/font picker popups are painted on the separate ToolbarForm

        // Snapshot the bounds we just (potentially) drew onto so the next
        // InvalidateLivePreview can guarantee those pixels get cleared.
        _lastLivePreviewPaintExtent = ComputeCurrentLivePreviewExtent();
    }

    /// <summary>Conservative bounding rect for the ruler's live paint (line + ticks + floating distance label).
    /// Uses fixed worst-case label dimensions so the next-frame invalidate always covers the previous label position.</summary>
    internal static Rectangle GetRulerPaintBounds(Point from, Point to)
    {
        int minX = Math.Min(from.X, to.X);
        int minY = Math.Min(from.Y, to.Y);
        int maxX = Math.Max(from.X, to.X);
        int maxY = Math.Max(from.Y, to.Y);

        // The line, its marks and ends, and some room
        int around = UiChrome.ScaleInt(16);
        var lineRect = Rectangle.FromLTRB(minX - around, minY - around, maxX + around, maxY + around);

        // The label is beside the middle, on either side when the screen ends there. Worst-case label is ~280×40.
        var everywhere = new RectangleF(-1e6f, -1e6f, 2e6f, 2e6f);
        var label = new SizeF(UiChrome.ScaleFloat(300f), UiChrome.ScaleFloat(48f));
        var labelRect = Rectangle.Ceiling(RectangleF.Union(
            CursorLabelPlacement.PlaceBesideLine(from, to, label, everywhere),
            CursorLabelPlacement.PlaceBesideLine(to, from, label, everywhere)));

        return Rectangle.Union(lineRect, labelRect);
    }

    /// <summary>Returns conservative bounds for whatever live preview is currently being painted.
    /// Used as a smear-prevention fallback so the next invalidate always clears the previous paint.</summary>
    private Rectangle ComputeCurrentLivePreviewExtent()
    {
        var cursorPoint = GetLiveAnnotationCursorPoint();
        Rectangle r = Rectangle.Empty;

        static Rectangle U(Rectangle a, Rectangle b)
        {
            if (b.Width <= 0 || b.Height <= 0) return a;
            if (a.Width <= 0 || a.Height <= 0) return b;
            return Rectangle.Union(a, b);
        }

        if (_mode == CaptureMode.Eraser && _isEraserDragging)
            r = U(r, NormRect(_eraserStart, cursorPoint));
        if (_mode is CaptureMode.Blur or CaptureMode.Blackout or CaptureMode.Spotlight && _isBlurring)
            r = U(r, NormRect(_blurStart, cursorPoint));
        if (_mode == CaptureMode.Highlight && _isHighlighting)
            r = U(r, NormRect(_highlightStart, cursorPoint));
        if (_mode == CaptureMode.CutOut && _isCuttingOut)
            r = U(r, GetCutOutPreviewExtent(cursorPoint));
        r = U(r, GetDrawingInProgressExtent(cursorPoint));
        if (_mode == CaptureMode.Ruler && _isRulerDragging)
            r = U(r, GetRulerPaintBounds(_rulerStart, GetRulerEnd(cursorPoint)));
        if (_mode == CaptureMode.Emoji && _isPlacingEmoji)
            r = U(r, GetEmojiPreviewRect(cursorPoint));
        if (ShouldPreviewMagnifier(cursorPoint))
            r = U(r, GetMagnifierPreviewRect(cursorPoint));
        if (_isTyping)
            r = U(r, InflateForRepaint(Rectangle.Round(GetActiveTextRect()), 16));
        if (_selectPreviewAnnotation is not null)
            r = U(r, Rectangle.Inflate(GetAnnotationBounds(_selectPreviewAnnotation), TurnHandleReach + 12, TurnHandleReach + 12));

        return r.Width > 0 && r.Height > 0 ? InflateForRepaint(r, 8) : Rectangle.Empty;
    }

    private Point GetLiveAnnotationCursorPoint()
        => _lastCursorPos != Point.Empty
            ? _lastCursorPos
            : ToCanvas(PointToClient(System.Windows.Forms.Cursor.Position));

    private static readonly Pen SnapGuideShadowPen = new(Color.FromArgb(28, 0, 0, 0), 3f);
    private static readonly Pen TextBackgroundStrokePen = new(Color.FromArgb(60, 0, 0, 0), 1f);
    private static Pen? _snapGuideDashPen;
    private static Pen? _themeDashPen;
    private static SolidBrush? _textSelectionBrush;
    private static SolidBrush? _placeholderBrush;
    private static int _themeChromeKey;

    private static int GetThemeChromeKey()
        => HashCode.Combine(UiChrome.SurfaceTextPrimary.ToArgb(), UiChrome.SurfaceTextMuted.ToArgb());

    private static void EnsureThemeChrome()
    {
        int key = GetThemeChromeKey();
        if (_snapGuideDashPen != null && _themeChromeKey == key) return;

        _snapGuideDashPen?.Dispose();
        _themeDashPen?.Dispose();
        _textSelectionBrush?.Dispose();
        _placeholderBrush?.Dispose();

        var c = UiChrome.SurfaceTextPrimary;
        _snapGuideDashPen = new Pen(Color.FromArgb(150, c.R, c.G, c.B), 1f)
        {
            DashStyle = DashStyle.Dash,
            DashPattern = new[] { 6f, 4f }
        };
        _themeDashPen = new Pen(c, 1f) { DashStyle = DashStyle.Dash };
        _textSelectionBrush = new SolidBrush(Color.FromArgb(90, c.R, c.G, c.B));
        _placeholderBrush = new SolidBrush(UiChrome.SurfaceTextMuted);
        _themeChromeKey = key;
    }

    private static Pen GetSnapGuideDashPen()
    {
        EnsureThemeChrome();
        return _snapGuideDashPen!;
    }

    private static Pen GetThemeDashPen()
    {
        EnsureThemeChrome();
        return _themeDashPen!;
    }

    private static SolidBrush GetTextSelectionBrush()
    {
        EnsureThemeChrome();
        return _textSelectionBrush!;
    }

    private static SolidBrush GetPlaceholderBrush()
    {
        EnsureThemeChrome();
        return _placeholderBrush!;
    }

    private void PaintGlobalSnapGuides(Graphics g)
    {
        if (!_snapGuideXVisible && !_snapGuideYVisible)
            return;

        g.SmoothingMode = SmoothingMode.None;
        int centerX = ClientSize.Width / 2;
        int centerY = ClientSize.Height / 2;
        var shadowPen = SnapGuideShadowPen;
        var guidePen = GetSnapGuideDashPen();

        if (_snapGuideXVisible)
        {
            g.DrawLine(shadowPen, centerX + 1, 0, centerX + 1, ClientSize.Height);
            g.DrawLine(guidePen, centerX, 0, centerX, ClientSize.Height);
        }

        if (_snapGuideYVisible)
        {
            g.DrawLine(shadowPen, 0, centerY + 1, ClientSize.Width, centerY + 1);
            g.DrawLine(guidePen, 0, centerY, ClientSize.Width, centerY);
        }

        g.SmoothingMode = SmoothingMode.AntiAlias;
    }

    /// <summary>Text annotation: uses DrawString for correct kerning. Shadow and stroke via offset draws.</summary>
    private static void PaintExcalidrawText(Graphics g, Point pos, string text, float fontSize, Color color,
        bool bold = true, bool italic = false, bool stroke = true, bool shadow = true, bool background = false, string fontFamily = UiChrome.DefaultFontFamily,
        float strokeWidth = TextStyleDefaults.StrokeWidth, TextBackgroundStyle backgroundStyle = TextBackgroundStyle.Fill)
    {
        g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;

        var style = FontStyle.Regular;
        if (bold) style |= FontStyle.Bold;
        if (italic) style |= FontStyle.Italic;
        var font = GetAnnotationFont(fontFamily, fontSize, style);
        {
            if (background)
            {
                var bgRect = MeasureTextRect(pos, text, fontSize, fontFamily, bold, italic, background: true);
                using var bgPath = SketchRenderer.RoundedRect(bgRect, 8f);
                if (shadow)
                {
                    using var shadowPath = SketchRenderer.RoundedRect(new RectangleF(bgRect.X + 2, bgRect.Y + 2, bgRect.Width, bgRect.Height), 8f);
                    g.FillPath(TextBackgroundShadowBrush, shadowPath);
                }
                var boxColor = backgroundStyle switch
                {
                    TextBackgroundStyle.Dark => Color.FromArgb(200, 20, 20, 20),
                    TextBackgroundStyle.Light => Color.FromArgb(235, 255, 255, 255),
                    _ => color
                };
                g.FillPath(SketchRenderer.GetToolColorBrush(boxColor), bgPath);
                if (backgroundStyle == TextBackgroundStyle.Fill)
                {
                    if (stroke)
                        g.DrawPath(TextBackgroundStrokeThickPen, bgPath);
                    color = Color.White;
                }
                // A box already separates the text from the screenshot; skip the outline.
                stroke = false;
            }

            // Shadow: draw text offset in dark color at multiple offsets for soft effect
            if (shadow)
            {
                g.DrawString(text, font, TextShadowBrush1, pos.X + 2, pos.Y + 2);
                g.DrawString(text, font, TextShadowBrush2, pos.X + 3, pos.Y + 3);
            }

            // Outline: the text drawn in a contrasting color at offsets around a circle of the
            // chosen thickness (plus an inner ring so thick outlines stay solid).
            if (stroke)
            {
                float width = Math.Clamp(strokeWidth, TextStyleDefaults.MinStrokeWidth, TextStyleDefaults.MaxStrokeWidth);
                int luma = (color.R * 299 + color.G * 587 + color.B * 114) / 1000;
                var outline = SketchRenderer.GetToolColorBrush(luma < 70 ? Color.FromArgb(235, 255, 255, 255) : Color.FromArgb(220, 0, 0, 0));
                int steps = width <= 1.5f ? 8 : 16;
                for (float radius = width; radius > 0.5f; radius -= 1.5f)
                {
                    for (int i = 0; i < steps; i++)
                    {
                        double angle = i * Math.PI * 2 / steps;
                        g.DrawString(text, font, outline, pos.X + (float)(Math.Cos(angle) * radius), pos.Y + (float)(Math.Sin(angle) * radius));
                    }
                }
            }

            // Main text
            g.DrawString(text, font, SketchRenderer.GetToolColorBrush(color), pos.X, pos.Y);
        }

        g.TextRenderingHint = TextRenderingHint.SystemDefault;
    }

    private static readonly SolidBrush StepNumberShadowBrush = new(Color.FromArgb(50, 0, 0, 0));
    private static readonly Pen StepNumberInnerEdgePen = new(Color.FromArgb(40, 255, 255, 255), 1f);
    private static readonly SolidBrush StepNumberDarkText = new(Color.FromArgb(20, 20, 20));
    private static readonly SolidBrush StepNumberLightText = new(Color.FromArgb(255, 255, 255));

    private const float StepFontSize = 11f;

    private static float StepScale(StepNumberAnnotation step) => step.Scale * (step.Weight < 1f ? 0.75f : step.Weight > 1f ? 1.6f : 1f);

    private static SizeF MeasureStepNumber(StepNumberAnnotation step)
    {
        float scale = StepScale(step);
        SizeF text;
        lock (TextMeasureGraphics)
            text = TextMeasureGraphics.MeasureString(step.Number.ToString(), GetStepFont(scale));
        // At least round.
        float height = text.Height + 8f * scale;
        return new SizeF(Math.Max(text.Width + 16f * scale, height), height);
    }

    private static Font GetStepFont(float scale)
    {
        var key = ("step number", (float)(StepFontSize * scale * UiChrome.UiScale), FontStyle.Bold);
        if (!_annotationFontCache.TryGetValue(key, out var font))
            _annotationFontCache[key] = font = UiChrome.PointFont(StepFontSize * scale, FontStyle.Bold);
        return font;
    }

    private static void PaintStepNumber(Graphics g, StepNumberAnnotation step)
    {
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;

        float scale = StepScale(step);
        var font = GetStepFont(scale);
        string text = step.Number.ToString();
        var size = MeasureStepNumber(step);
        var textSize = g.MeasureString(text, font);
        var rect = new RectangleF(step.Pos.X - size.Width / 2f, step.Pos.Y - size.Height / 2f, size.Width, size.Height);

        using var shadowPath = SketchRenderer.RoundedRect(new RectangleF(rect.X + scale, rect.Y + 2 * scale, rect.Width, rect.Height), rect.Height / 2f);
        g.FillPath(StepNumberShadowBrush, shadowPath);
        using var badge = SketchRenderer.RoundedRect(rect, rect.Height / 2f);
        g.FillPath(SketchRenderer.GetToolColorBrush(step.Color), badge);
        g.DrawPath(StepNumberInnerEdgePen, badge);

        int luma = (step.Color.R * 299 + step.Color.G * 587 + step.Color.B * 114) / 1000;
        g.DrawString(text, font, luma > 140 ? StepNumberDarkText : StepNumberLightText, rect.X + (rect.Width - textSize.Width) / 2f, rect.Y + (rect.Height - textSize.Height) / 2f);

        g.TextRenderingHint = TextRenderingHint.SystemDefault;
        g.SmoothingMode = SmoothingMode.Default;
    }

    private static int GlassSize(Rectangle source, float scale) => (int)Math.Round(source.Width * MagnifierZoom * scale);

    private static Rectangle GetMagnifierGlass(MagnifierAnnotation magnifier) =>
        new(magnifier.Pos, new Size(GlassSize(magnifier.SrcRect, magnifier.Scale), GlassSize(magnifier.SrcRect, magnifier.Scale)));

    private bool ShouldPreviewMagnifier(Point cursor) =>
        _mode == CaptureMode.Magnifier
        && !_isTyping
        && !_colorPickerOpen && !_emojiPickerOpen && !_fontPickerOpen && !_textStylePopupOpen
        && _selectPreviewAnnotation is null && !_isSelectDragging && !_isSelectResizing
        && IsMagnifierPointValid(cursor);

    private bool IsMagnifierPointValid(Point cursor) =>
        cursor != Point.Empty && cursor.X >= 0 && cursor.Y >= 0 && cursor.X < _bmpW && cursor.Y < _bmpH;

    private Rectangle GetMagnifierPreviewRect(Point cursor) =>
        ShouldPreviewMagnifier(cursor) ? GetMagnifierGlassRect(cursor) : Rectangle.Empty;

    /// <summary>The glass rect at a point, also while a picker suppresses the preview, so its last paint can still be cleared.</summary>
    private Rectangle GetMagnifierGlassRect(Point cursor) =>
        IsMagnifierPointValid(cursor) ? InflateForRepaint(GetMagnifierGlass(CreateMagnifier(cursor)), 6) : Rectangle.Empty;

    /// <summary>Puts the glass next to the spot it shows, on whichever side has room.</summary>
    private MagnifierAnnotation CreateMagnifier(Point at)
    {
        var source = GetMagnifierSource(at);
        int size = GlassSize(source, 1f), x = at.X + 20, y = at.Y + 20;
        return new MagnifierAnnotation(new Point(x + size + 6 > _bmpW ? at.X - 20 - size : x, y + size + 6 > _bmpH ? at.Y - 20 - size : y), source);
    }

    private const int MagnifierZoom = 3;

    private void PaintMagnifierAt(Graphics g, MagnifierAnnotation magnifier)
    {
        var srcRect = magnifier.SrcRect;
        var dstRect = GetMagnifierGlass(magnifier);
        var (px, py, dstSize) = (dstRect.X, dstRect.Y, dstRect.Width);
        float zoom = dstSize / (float)srcRect.Width;

        var state = g.Save();
        try
        {
            g.SmoothingMode = SmoothingMode.AntiAlias;
            using (var bgPath = new GraphicsPath())
            {
                bgPath.AddEllipse(new RectangleF(px - 2, py - 2, dstSize + 4, dstSize + 4));
                var bg = SketchRenderer.GetToolColorBrush(Color.FromArgb(200, UiChrome.SurfaceElevated.R, UiChrome.SurfaceElevated.G, UiChrome.SurfaceElevated.B));
                g.FillPath(bg, bgPath);
            }

            using var clipPath = new GraphicsPath();
            clipPath.AddEllipse(dstRect);
            g.SetClip(clipPath, CombineMode.Intersect);
            g.InterpolationMode = InterpolationMode.NearestNeighbor;
            g.PixelOffsetMode = System.Drawing.Drawing2D.PixelOffsetMode.Half;
            var visibleSource = Rectangle.Intersect(srcRect, new Rectangle(0, 0, _bmpW, _bmpH));
            if (visibleSource.Width > 0 && visibleSource.Height > 0)
            {
                var visibleDestination = new RectangleF(
                    px + (visibleSource.X - srcRect.X) * zoom,
                    py + (visibleSource.Y - srcRect.Y) * zoom,
                    visibleSource.Width * zoom, visibleSource.Height * zoom);
                g.DrawImage(GetSafeScreenshot(), visibleDestination, (RectangleF)visibleSource, GraphicsUnit.Pixel);
            }

            PickerMagnifierForm.DrawMagnifierCrosshair(g, px + dstSize / 2f, py + dstSize / 2f);
            g.Restore(state);
            state = g.Save();
            g.SmoothingMode = SmoothingMode.AntiAlias;
            var borderPen = SketchRenderer.GetRoundCapPen(Color.FromArgb(70, UiChrome.SurfaceBorderStrong.R, UiChrome.SurfaceBorderStrong.G, UiChrome.SurfaceBorderStrong.B), 1f);
            g.DrawPath(borderPen, clipPath);
        }
        finally
        {
            g.Restore(state);
        }
    }

    [ThreadStatic] private static System.Drawing.Imaging.ImageAttributes? _emojiOpacityAttr;
    [ThreadStatic] private static System.Drawing.Imaging.ColorMatrix? _emojiOpacityMatrix;

    private void PaintEmojiAnnotation(Graphics g, Point pos, string emoji, float size, float opacity = 1f)
    {
        var emojiBmp = _emojiRenderer.GetEmoji(emoji, size);

        if (opacity < 1f)
        {
            // Reuse a thread-static ImageAttributes + ColorMatrix to avoid 5 jagged-array allocs per frame.
            _emojiOpacityAttr ??= new System.Drawing.Imaging.ImageAttributes();
            _emojiOpacityMatrix ??= new System.Drawing.Imaging.ColorMatrix();
            _emojiOpacityMatrix.Matrix00 = 1f;
            _emojiOpacityMatrix.Matrix11 = 1f;
            _emojiOpacityMatrix.Matrix22 = 1f;
            _emojiOpacityMatrix.Matrix33 = opacity;
            _emojiOpacityMatrix.Matrix44 = 1f;
            _emojiOpacityAttr.SetColorMatrix(_emojiOpacityMatrix);
            g.DrawImage(emojiBmp, new Rectangle(pos.X, pos.Y, emojiBmp.Width, emojiBmp.Height),
                0, 0, emojiBmp.Width, emojiBmp.Height, GraphicsUnit.Pixel, _emojiOpacityAttr);
        }
        else
        {
            g.DrawImage(emojiBmp, pos.X, pos.Y);
        }
    }

    // Pre-cached annotation fonts (allocated once, reused every frame)
    private static readonly Dictionary<(string, float, FontStyle), Font> _annotationFontCache = new();
    private static Font GetAnnotationFont(string family, float size, FontStyle style)
    {
        var key = (family, size, style);
        if (_annotationFontCache.TryGetValue(key, out var cached))
            return cached;
        Font font;
        try { font = new Font(family, size, style); }
        catch { font = UiChrome.PointFont(size, style); }
        _annotationFontCache[key] = font;
        return font;
    }

    private static readonly SolidBrush TextShadowBrush1 = new(Color.FromArgb(50, 0, 0, 0));
    private static readonly SolidBrush TextShadowBrush2 = new(Color.FromArgb(25, 0, 0, 0));
    private static readonly SolidBrush TextBackgroundShadowBrush = new(Color.FromArgb(55, 0, 0, 0));
    private static readonly Pen TextBackgroundStrokeThickPen = new(Color.FromArgb(60, 0, 0, 0), 1.25f);
    private static readonly Pen _caretPen = new(Color.Black, 1.6f);
}
