using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Text;
using System.Drawing.Imaging;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Windows.Forms;
using System.Linq;
using System.Globalization;
using OddSnap.Helpers;
using OddSnap.Models;

namespace OddSnap.Capture;

public sealed partial class RegionOverlayForm
{
    private void PaintToolbar(Graphics g)
    {
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.PixelOffsetMode = PixelOffsetMode.HighQuality;
        var r = new Rectangle(_toolbarRect.X, _toolbarRect.Y,
            _toolbarRect.Width, _toolbarRect.Height);

        WindowsDockRenderer.PaintSurface(g, r);

        // Check if active mode is a flyout tool (to highlight the "more" button)
        bool flyoutToolActive = _flyoutTools.Any(t => string.Equals(t.Id, _activeToolId, StringComparison.OrdinalIgnoreCase));

        for (int i = 0; i < BtnCount; i++)
        {
            var btn = _toolbarButtons[i];
            bool isColor = _toolbarIcons[i] == "color";
            bool isOpen = (isColor && _colorPickerOpen && !_colorPickerForText) || (i == _moreButtonIndex && _flyoutOpen);
            bool isCurrentTool = i == _moreButtonIndex
                ? flyoutToolActive
                : _toolbarModes[i] is not null && string.Equals(_toolbarToolIds[i], _activeToolId, StringComparison.OrdinalIgnoreCase);

            var ink = UiChrome.SurfaceTextPrimary;
            if (isCurrentTool)
                ink = WindowsDockRenderer.PaintChoice(g, btn, selected: true, _hoveredButton == i);
            else
                WindowsDockRenderer.PaintButton(g, btn, isOpen, _hoveredButton == i);
            if (isColor)
                PaintColorDot(g, btn, ChosenColor);
            else
                DrawIcon(g, _toolbarIcons[i], btn, ink, isCurrentTool);
        }

        g.SmoothingMode = SmoothingMode.Default;
        g.PixelOffsetMode = PixelOffsetMode.Default;
    }

    /// <summary>
    /// Called by the separate ToolbarForm to paint toolbar, tooltips, and popups.
    /// Graphics is already translated so overlay coordinates map correctly.
    /// </summary>
    public void PaintToolbarTo(Graphics g)
    {
        ApplyUiGraphics(g);
        g.PixelOffsetMode = PixelOffsetMode.HighQuality;
        var state = g.Save();
        PaintToolbar(g);
        if (_colorPickerOpen) PaintColorPicker(g);
        if (_emojiPickerOpen) PaintEmojiPicker(g);
        if (_fontPickerOpen) PaintFontPicker(g);
        if (_textStylePopupOpen) PaintTextStylePopup(g);
        g.Restore(state);
    }

    private static readonly StringFormat _iconFmt = new(StringFormat.GenericTypographic)
    {
        Alignment = StringAlignment.Center,
        LineAlignment = StringAlignment.Center,
        FormatFlags = StringFormatFlags.NoClip
    };

    /// <summary>The current color. Only one that is nearly the same as the toolbar gets a ring, or it would not be there.</summary>
    private static void PaintColorDot(Graphics g, RectangleF button, Color color)
    {
        float size = UiChrome.ScaleFloat(16f);
        var dot = new RectangleF(button.X + (button.Width - size) / 2f, button.Y + (button.Height - size) / 2f, size, size);
        g.FillEllipse(SketchRenderer.GetToolColorBrush(color), dot);
        var surface = UiChrome.SurfacePill;
        if (Math.Abs(color.R - surface.R) + Math.Abs(color.G - surface.G) + Math.Abs(color.B - surface.B) > 90)
            return;
        using var ring = new Pen(UiChrome.SurfaceTextMuted, 1f);
        g.DrawEllipse(ring, dot);
    }

    private static void DrawIcon(Graphics g, string icon, Rectangle b, Color c, bool active = false)
    {
        if (FluentIcons.HasIcon(icon))
            FluentIcons.DrawIcon(g, icon, b, c, UiChrome.ScaleFloat(8f), active);
    }

}
