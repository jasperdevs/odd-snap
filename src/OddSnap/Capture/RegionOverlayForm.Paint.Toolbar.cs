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

        float cr = UiChrome.ScaledToolbarCornerRadius;

        WindowsDockRenderer.PaintSurface(g, r, cr);

        // Separator lines at group boundaries
        foreach (int idx in _sepAfter)
        {
            if (idx < 0 || idx >= _toolbarButtons.Length - 1) continue;
            if (IsVerticalDock)
            {
                int sy = _toolbarButtons[idx].Bottom + (UiChrome.ScaledToolbarButtonSpacing + GroupGap) / 2;
                var inset = UiChrome.ScaleInt(10);
                WindowsDockRenderer.PaintDivider(g, new Point(r.X + inset, sy), new Point(r.Right - inset, sy));
            }
            else
            {
                int sx = _toolbarButtons[idx].Right + (UiChrome.ScaledToolbarButtonSpacing + GroupGap) / 2;
                var inset = UiChrome.ScaleInt(12);
                WindowsDockRenderer.PaintDivider(g, new Point(sx, r.Y + inset), new Point(sx, r.Bottom - inset));
            }
        }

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

            WindowsDockRenderer.PaintButton(g, btn, isCurrentTool || isOpen, _hoveredButton == i);
            if (isColor)
                PaintColorDot(g, btn, ChosenColor);
            else
                DrawIcon(g, _toolbarIcons[i], btn, UiChrome.SurfaceTextPrimary, isCurrentTool);
            if (isCurrentTool)
                WindowsDockRenderer.PaintSelectionIndicator(g, btn);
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

    /// <summary>The current color, ringed so it stays visible when it matches the toolbar.</summary>
    private static void PaintColorDot(Graphics g, RectangleF button, Color color)
    {
        float size = UiChrome.ScaleFloat(16f);
        var dot = new RectangleF(button.X + (button.Width - size) / 2f, button.Y + (button.Height - size) / 2f, size, size);
        g.FillEllipse(SketchRenderer.GetToolColorBrush(color), dot);
        using var ring = new Pen(UiChrome.SurfaceStroke, 1f);
        g.DrawEllipse(ring, dot);
    }

    private static void DrawIcon(Graphics g, string icon, Rectangle b, Color c, bool active = false)
    {
        if (FluentIcons.HasIcon(icon))
            FluentIcons.DrawIcon(g, icon, b, c, UiChrome.ScaleFloat(8f), active);
    }

}
