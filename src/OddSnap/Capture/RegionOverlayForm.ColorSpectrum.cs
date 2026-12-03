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
    private const int ColorPopupPadding = 12;
    private const int ColorSpectrumWidth = 232;
    private const int ColorSpectrumHeight = 150;
    private const int ColorHueHeight = 12;
    private const int ColorPopupGap = 12;
    private const int ColorRowHeight = 24;
    private const int ColorSwatchGap = 8;

    private float _pickerHue;
    private float _pickerSat = 1f;
    private float _pickerVal = 1f;
    private bool _colorDragSpectrum;
    private bool _colorDragHue;

    private static Size ColorPopupSize => new(
        ColorSpectrumWidth + ColorPopupPadding * 2,
        ColorPopupPadding * 2 + ColorSpectrumHeight + ColorPopupGap + ColorHueHeight +
        ColorPopupGap + ColorRowHeight + ColorPopupGap + ColorRowHeight);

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
        RgbToHsv(_toolColor, out _pickerHue, out _pickerSat, out _pickerVal);
    }

    private void PaintColorPicker(Graphics g)
    {
        _colorPickerRect = GetColorPickerBounds();
        g.SmoothingMode = SmoothingMode.AntiAlias;
        WindowsDockRenderer.PaintSurface(g, _colorPickerRect);

        // Spectrum: hue at full strength, white to the left, black toward the bottom.
        var spectrum = ColorSpectrumRect;
        using (var clip = RRect(spectrum, 4))
        {
            var state = g.Save();
            g.SetClip(clip);
            using (var hueBrush = new SolidBrush(HsvToColor(_pickerHue, 1f, 1f)))
                g.FillRectangle(hueBrush, spectrum);
            using (var white = new LinearGradientBrush(spectrum, Color.White, Color.FromArgb(0, Color.White), LinearGradientMode.Horizontal))
                g.FillRectangle(white, spectrum);
            using (var black = new LinearGradientBrush(spectrum, Color.FromArgb(0, Color.Black), Color.Black, LinearGradientMode.Vertical))
                g.FillRectangle(black, spectrum);
            g.Restore(state);
        }

        float sx = spectrum.X + _pickerSat * spectrum.Width;
        float sy = spectrum.Y + (1f - _pickerVal) * spectrum.Height;
        DrawColorHandle(g, sx, sy, 7f);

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
        DrawColorHandle(g, hue.X + _pickerHue / 360f * hue.Width, hue.Y + hue.Height / 2f, 8f);

        // Current color and its hex value.
        var row = ColorValueRowRect;
        var preview = new Rectangle(row.X, row.Y, ColorRowHeight, ColorRowHeight);
        using (var previewPath = RRect(preview, 4))
        {
            g.FillPath(SketchRenderer.GetToolColorBrush(_toolColor), previewPath);
            using var outline = new Pen(UiChrome.SurfaceBorderStrong, 1f);
            g.DrawPath(outline, previewPath);
        }
        g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;
        string hex = $"#{_toolColor.R:X2}{_toolColor.G:X2}{_toolColor.B:X2}";
        var hexFont = GetPickerSearchFont();
        var hexSize = g.MeasureString(hex, hexFont);
        g.DrawString(hex, hexFont, SketchRenderer.GetToolColorBrush(UiChrome.SurfaceTextPrimary),
            preview.Right + 10, row.Y + (row.Height - hexSize.Height) / 2f);
        g.TextRenderingHint = TextRenderingHint.SystemDefault;

        // Saved colors, then the "+" button that saves the current color.
        for (int i = 0; i < _savedColors.Count; i++)
        {
            var swatchRect = GetColorPickerSwatchRect(i);
            using var swatchPath = RRect(swatchRect, 4);
            g.FillPath(SketchRenderer.GetToolColorBrush(_savedColors[i]), swatchPath);
            using var outline = new Pen(UiChrome.SurfaceBorderStrong, 1f);
            g.DrawPath(outline, swatchPath);
            if (_savedColors[i].ToArgb() == _toolColor.ToArgb())
            {
                var ring = RectangleF.Inflate(swatchRect, 2.5f, 2.5f);
                using var ringPath = RRect(ring, 6);
                using var accent = new Pen(UiChrome.SystemAccent, 2f);
                g.DrawPath(accent, ringPath);
            }
        }

        var saveRect = GetSaveColorButtonRect();
        using (var savePath = RRect(saveRect, 4))
        {
            g.FillPath(SketchRenderer.GetToolColorBrush(UiChrome.SurfaceHover), savePath);
            using var outline = new Pen(UiChrome.SurfaceBorderStrong, 1f);
            g.DrawPath(outline, savePath);
        }
        using (var glyphFont = new Font("Segoe Fluent Icons", 9f, GraphicsUnit.Point))
            g.DrawString("", glyphFont, SketchRenderer.GetToolColorBrush(UiChrome.SurfaceTextPrimary), saveRect, _iconFmt);

        g.SmoothingMode = SmoothingMode.Default;
    }

    private static void DrawColorHandle(Graphics g, float cx, float cy, float radius)
    {
        using var dark = new Pen(Color.FromArgb(140, 0, 0, 0), 1f);
        using var light = new Pen(Color.White, 2.5f);
        var outer = new RectangleF(cx - radius, cy - radius, radius * 2, radius * 2);
        g.DrawEllipse(light, outer);
        outer.Inflate(1.5f, 1.5f);
        g.DrawEllipse(dark, outer);
    }

    private Rectangle GetColorPickerBounds()
    {
        var size = ColorPopupSize;
        if (_colorPickerForText && _isTyping && _textColorBtnRect.Width > 0)
        {
            // Drop down from the text toolbar's color button.
            var anchor = Rectangle.Round(_textColorBtnRect);
            var client = new Rectangle(0, 0, ClientSize.Width, ClientSize.Height);
            int x = Math.Clamp(anchor.X, client.Left + 4, Math.Max(client.Left + 4, client.Right - size.Width - 4));
            int y = anchor.Bottom + 6;
            if (y + size.Height > client.Bottom - 4)
                y = Math.Max(client.Top + 4, anchor.Y - size.Height - 6);
            return new Rectangle(x, y, size.Width, size.Height);
        }

        var colorBtn = _toolbarButtons.Length > ColorButtonIndex ? _toolbarButtons[ColorButtonIndex] : Rectangle.Empty;
        return PositionPopupFromAnchor(colorBtn, size.Width, size.Height);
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

            SetToolColor(_savedColors[i]);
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

        SetToolColor(HsvToColor(_pickerHue, _pickerSat, _pickerVal));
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

        Invalidate(InflateForRepaint(GetColorPickerBounds(), 12));
        RefreshToolbar();
    }

    private bool IsPointInColorPickerSwatch(Point p)
    {
        if (!_colorPickerRect.Contains(p)) return false;
        if (ColorSpectrumRect.Contains(p) || ColorHueRect.Contains(p)) return true;
        if (GetSaveColorButtonRect().Contains(p)) return true;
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
