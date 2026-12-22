using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Text;
using OddSnap.Helpers;

namespace OddSnap.Capture;

/// <summary>
/// Color popup laid out like the Windows 11 (WinUI) ColorPicker: a saturation/brightness
/// spectrum, a hue slider, the hex value, and the user's saved colors with a "+" to save more.
/// </summary>
public sealed partial class RegionOverlayForm
{
    private static int ColorPopupPadding => UiChrome.ScaleInt(12);
    private static int ColorSpectrumWidth => UiChrome.ScaleInt(232);
    private static int ColorSpectrumHeight => UiChrome.ScaleInt(150);
    private static int ColorHueHeight => UiChrome.ScaleInt(12);
    private static int ColorPopupGap => UiChrome.ScaleInt(12);
    private static int ColorRowHeight => UiChrome.ScaleInt(24);
    private static int ColorSwatchGap => UiChrome.ScaleInt(8);

    private float _pickerHue;
    private float _pickerSat = 1f;
    private float _pickerVal = 1f;
    private bool _colorDragSpectrum;
    private bool _colorDragHue;

    private Size ColorPopupSize => new(
        ColorSpectrumWidth + ColorPopupPadding * 2,
        ColorPopupPadding * 2 + ColorSpectrumHeight + ColorPopupGap + ColorHueHeight +
        ColorPopupGap + ColorRowHeight + ColorPopupGap + ColorRowHeight + (ShowsLineRow ? ColorPopupGap + LineRowHeight : 0));

    private Rectangle ColorSpectrumRect => new(
        _colorPickerRect.X + ColorPopupPadding, _colorPickerRect.Y + ColorPopupPadding,
        ColorSpectrumWidth, ColorSpectrumHeight);

    private Rectangle ColorHueRect
    {
        get
        {
            var spectrum = ColorSpectrumRect;
            return new Rectangle(spectrum.X, spectrum.Bottom + ColorPopupGap, ColorSpectrumWidth, ColorHueHeight);
        }
    }

    private Rectangle ColorValueRowRect
    {
        get
        {
            var hue = ColorHueRect;
            return new Rectangle(hue.X, hue.Bottom + ColorPopupGap, ColorSpectrumWidth, ColorRowHeight);
        }
    }

    private void SyncColorPickerFromToolColor()
    {
        RgbToHsv(ChosenColor, out _pickerHue, out _pickerSat, out _pickerVal);
    }

    private void PaintColorPicker(Graphics g)
    {
        _colorPickerRect = GetColorPickerBounds();
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.PixelOffsetMode = PixelOffsetMode.HighQuality;
        WindowsDockRenderer.PaintSurface(g, _colorPickerRect);

        // Spectrum: hue at full strength, white to the left, black toward the bottom.
        var spectrum = ColorSpectrumRect;
        using (var clip = RRect(spectrum, UiChrome.ScaledControlRadius))
        {
            g.FillPath(SketchRenderer.GetToolColorBrush(HsvToColor(_pickerHue, 1f, 1f)), clip);
            // A gradient starts over at its last pixel, which would leave a line along the edge.
            using (var white = new LinearGradientBrush(spectrum, Color.White, Color.FromArgb(0, Color.White), LinearGradientMode.Horizontal) { WrapMode = WrapMode.TileFlipXY })
                g.FillPath(white, clip);
            using (var black = new LinearGradientBrush(spectrum, Color.FromArgb(0, Color.Black), Color.Black, LinearGradientMode.Vertical) { WrapMode = WrapMode.TileFlipXY })
                g.FillPath(black, clip);
        }

        float sx = spectrum.X + _pickerSat * spectrum.Width;
        float sy = spectrum.Y + (1f - _pickerVal) * spectrum.Height;
        DrawColorHandle(g, sx, sy, HsvToColor(_pickerHue, _pickerSat, _pickerVal));

        // Hue slider.
        var hue = ColorHueRect;
        using (var path = RRect(hue, ColorHueHeight / 2f))
        using (var hueBrush = new LinearGradientBrush(hue, Color.Red, Color.Red, LinearGradientMode.Horizontal))
        {
            hueBrush.InterpolationColors = new ColorBlend
            {
                Colors = new[]
                {
                    Color.FromArgb(255, 0, 0), Color.FromArgb(255, 255, 0), Color.FromArgb(0, 255, 0),
                    Color.FromArgb(0, 255, 255), Color.FromArgb(0, 0, 255), Color.FromArgb(255, 0, 255),
                    Color.FromArgb(255, 0, 0)
                },
                Positions = new[] { 0f, 1f / 6f, 2f / 6f, 3f / 6f, 4f / 6f, 5f / 6f, 1f }
            };
            g.FillPath(hueBrush, path);
        }
        DrawColorHandle(g, hue.X + _pickerHue / 360f * hue.Width, hue.Y + hue.Height / 2f, HsvToColor(_pickerHue, 1f, 1f));

        // Current color and its hex value.
        var chosen = ChosenColor;
        var row = ColorValueRowRect;
        var preview = new Rectangle(row.X, row.Y, ColorRowHeight, ColorRowHeight);
        using (var previewPath = RRect(preview, UiChrome.ScaledControlRadius))
        {
            g.FillPath(SketchRenderer.GetToolColorBrush(chosen), previewPath);
        }
        g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;
        string hex = $"#{chosen.R:X2}{chosen.G:X2}{chosen.B:X2}";
        var hexFont = GetPickerSearchFont();
        var hexSize = g.MeasureString(hex, hexFont);
        g.DrawString(hex, hexFont, SketchRenderer.GetToolColorBrush(UiChrome.SurfaceTextPrimary),
            preview.Right + UiChrome.ScaleInt(8), row.Y + (row.Height - hexSize.Height) / 2f);
        g.TextRenderingHint = TextRenderingHint.SystemDefault;

        // Saved colors, then the "+" button that saves the current color.
        for (int i = 0; i < _savedColors.Count; i++)
        {
            var swatchRect = GetColorPickerSwatchRect(i);
            using var swatchPath = RRect(swatchRect, UiChrome.ScaledControlRadius);
            g.FillPath(SketchRenderer.GetToolColorBrush(_savedColors[i]), swatchPath);
            if (_savedColors[i].ToArgb() == chosen.ToArgb())
            {
                float reach = UiChrome.ScaleFloat(2.5f);
                var ring = RectangleF.Inflate(swatchRect, reach, reach);
                using var ringPath = RRect(ring, UiChrome.ScaledControlRadius + reach);
                using var accent = new Pen(UiChrome.SystemAccent, UiChrome.ScaleFloat(2f));
                g.DrawPath(accent, ringPath);
            }
        }

        var saveRect = GetSaveColorButtonRect();
        using (var savePath = RRect(saveRect, UiChrome.ScaledControlRadius))
        {
            g.FillPath(SketchRenderer.GetToolColorBrush(UiChrome.SurfaceHover), savePath);
        }
        using (var glyphFont = UiChrome.IconFont(UiChrome.IconText))
            g.DrawString("", glyphFont, SketchRenderer.GetToolColorBrush(UiChrome.SurfaceTextPrimary), saveRect, _iconFmt);

        if (ShowsLineRow)
            PaintLineRow(g);
        g.SmoothingMode = SmoothingMode.Default;
    }

    /// <summary>A dot of the color it points at, with a white rim to show on every color.</summary>
    private static void DrawColorHandle(Graphics g, float cx, float cy, Color color)
    {
        void Fill(Color fill, float radius) =>
            g.FillEllipse(SketchRenderer.GetToolColorBrush(fill), cx - radius, cy - radius, radius * 2, radius * 2);
        Fill(Color.FromArgb(110, 0, 0, 0), UiChrome.ScaleFloat(9f));
        Fill(Color.White, UiChrome.ScaleFloat(8f));
        Fill(color, UiChrome.ScaleFloat(6f));
    }

    private Rectangle GetColorPickerBounds()
    {
        var size = ColorPopupSize;
        if (_colorPickerForText && _isTyping && _textColorBtnRect.Width > 0)
        {
            return PositionPopupFromTextToolbar(_textColorBtnRect, size);
        }

        return PositionPopupFromAnchor(GetToolbarPopupAnchor(ColorButtonIndex), size.Width, size.Height);
    }

    private Rectangle GetSaveColorButtonRect() => GetColorSlotRect(_savedColors.Count);

    private Rectangle GetColorPickerSwatchRect(int index)
        => index < 0 || index >= _savedColors.Count ? Rectangle.Empty : GetColorSlotRect(index);

    private Rectangle GetColorSlotRect(int index)
    {
        if (_colorPickerRect.IsEmpty)
            return Rectangle.Empty;

        var row = ColorValueRowRect;
        int x = row.X + index * (ColorRowHeight + ColorSwatchGap);
        return new Rectangle(x, row.Bottom + ColorPopupGap, ColorRowHeight, ColorRowHeight);
    }

    private bool HandleColorPickerClick(Point p)
    {
        if (!_colorPickerRect.Contains(p)) return false;

        var spectrum = ColorSpectrumRect;
        spectrum.Inflate(4, 4);
        if (spectrum.Contains(p))
        {
            _colorDragSpectrum = true;
            UpdateColorFromPointer(p);
            return true;
        }

        var hue = ColorHueRect;
        hue.Inflate(4, 6);
        if (hue.Contains(p))
        {
            _colorDragHue = true;
            UpdateColorFromPointer(p);
            return true;
        }

        if (ShowsLineRow && HandleLineRowClick(p))
            return true;

        if (GetSaveColorButtonRect().Contains(p))
        {
            SaveCurrentColor();
            Invalidate(InflateForRepaint(GetColorPickerBounds(), 12));
            RefreshToolbar();
            return true;
        }

        for (int i = 0; i < _savedColors.Count; i++)
        {
            if (!GetColorPickerSwatchRect(i).Contains(p))
                continue;

            SetChosenColor(_savedColors[i]);
            SyncColorPickerFromToolColor();
            if (!_isTyping)
                _activeToolId = _visibleTools.FirstOrDefault(t => t.Mode == _mode)?.Id ?? _activeToolId;
            OnPickerColorChanged();
            return true;
        }

        return true; // absorb clicks inside the popup
    }

    /// <summary>Right-click on a saved color removes it.</summary>
    private bool HandleColorPickerRightClick(Point p)
    {
        if (!_colorPickerOpen || !_colorPickerRect.Contains(p))
            return false;

        for (int i = 0; i < _savedColors.Count; i++)
        {
            if (!GetColorPickerSwatchRect(i).Contains(p))
                continue;

            _savedColors.RemoveAt(i);
            Invalidate(InflateForRepaint(GetColorPickerBounds(), 12));
            RefreshToolbar();
            break;
        }

        return true;
    }

    /// <summary>Handles spectrum/hue dragging. Returns true while a drag is in progress.</summary>
    private bool HandleColorPickerDrag(Point p)
    {
        if (!_colorDragSpectrum && !_colorDragHue)
            return false;

        UpdateColorFromPointer(p);
        return true;
    }

    private bool EndColorPickerDrag()
    {
        if (!_colorDragSpectrum && !_colorDragHue)
            return false;

        _colorDragSpectrum = false;
        _colorDragHue = false;
        return true;
    }

    private void UpdateColorFromPointer(Point p)
    {
        if (_colorDragSpectrum)
        {
            var spectrum = ColorSpectrumRect;
            _pickerSat = Math.Clamp((p.X - spectrum.X) / (float)spectrum.Width, 0f, 1f);
            _pickerVal = 1f - Math.Clamp((p.Y - spectrum.Y) / (float)spectrum.Height, 0f, 1f);
        }
        else if (_colorDragHue)
        {
            var hue = ColorHueRect;
            _pickerHue = Math.Clamp((p.X - hue.X) / (float)hue.Width, 0f, 1f) * 360f;
        }

        SetChosenColor(HsvToColor(_pickerHue, _pickerSat, _pickerVal));
        OnPickerColorChanged();
    }

    /// <summary>Repaints the picker and, while typing, recolors the text being edited.</summary>
    private void OnPickerColorChanged()
    {
        if (_isTyping)
        {
            UpdateTextBoxStyle();
            Invalidate(InflateForRepaint(Rectangle.Round(GetActiveTextRect()), 16));
        }
        else if (PickedDrawing is { } picked)
        {
            ReplaceSelectedDrawing(WithColor(picked, ChosenColor), "color");
        }

        Invalidate(InflateForRepaint(GetColorPickerBounds(), 12));
        RefreshToolbar();
    }

    private bool IsPointInColorPickerSwatch(Point p)
    {
        if (!_colorPickerRect.Contains(p)) return false;
        if (ColorSpectrumRect.Contains(p) || ColorHueRect.Contains(p)) return true;
        if (GetSaveColorButtonRect().Contains(p)) return true;
        if (ShowsLineRow && GetLineRowButtonAt(p) >= 0) return true;
        for (int i = 0; i < _savedColors.Count; i++)
            if (GetColorPickerSwatchRect(i).Contains(p))
                return true;
        return false;
    }

    private static Color HsvToColor(float hue, float sat, float val)
    {
        hue = ((hue % 360f) + 360f) % 360f;
        float c = val * sat;
        float x = c * (1f - Math.Abs(hue / 60f % 2f - 1f));
        float m = val - c;
        (float r, float g, float b) = (int)(hue / 60f) switch
        {
            0 => (c, x, 0f),
            1 => (x, c, 0f),
            2 => (0f, c, x),
            3 => (0f, x, c),
            4 => (x, 0f, c),
            _ => (c, 0f, x)
        };
        return Color.FromArgb(
            (int)Math.Round((r + m) * 255f),
            (int)Math.Round((g + m) * 255f),
            (int)Math.Round((b + m) * 255f));
    }

    private static void RgbToHsv(Color color, out float hue, out float sat, out float val)
    {
        float r = color.R / 255f, g = color.G / 255f, b = color.B / 255f;
        float max = Math.Max(r, Math.Max(g, b));
        float min = Math.Min(r, Math.Min(g, b));
        float delta = max - min;

        hue = 0f;
        if (delta > 0f)
        {
            if (max == r) hue = 60f * (((g - b) / delta) % 6f);
            else if (max == g) hue = 60f * (((b - r) / delta) + 2f);
            else hue = 60f * (((r - g) / delta) + 4f);
        }
        if (hue < 0f) hue += 360f;
        sat = max <= 0f ? 0f : delta / max;
        val = max;
    }
}
