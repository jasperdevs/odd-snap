using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Drawing.Text;
using System.Windows.Forms;
using OddSnap.Helpers;
using OddSnap.Native;
using OddSnap.Services;

namespace OddSnap.Capture;

/// <param name="Label">English label; translated when drawn.</param>
/// <param name="Shortcut">Key shown in the tooltip, such as "Esc".</param>
/// <param name="Primary">The one action drawn as an accent button.</param>
internal sealed record CaptureBarButton(string Icon, string Label, string? Shortcut, bool Primary, Action Invoke);

/// <summary>
/// Floating status and controls for a capture in progress. Recording and scrolling capture both use
/// this bar, so they look and behave the same.
/// </summary>
internal sealed class CaptureControlBar : Form
{
    private readonly CaptureBarButton[] _buttons;
    private readonly Rectangle _captureRegion;
    private readonly Rectangle _screenArea;
    private Color? _indicator;
    private readonly bool _activates;
    private readonly Font _statusFont = UiChrome.ChromeFont(10.5f, FontStyle.Bold);
    private readonly Font _labelFont = UiChrome.ChromeFont(10.5f);
    private readonly Rectangle[] _buttonRects;
    private readonly WindowsToolTip _toolTip = new();
    private Rectangle _barRect;
    private Rectangle _statusRect;
    private bool _showLabels = true;
    private string _status;
    private int _hovered = -1;
    private int _pressed = -1;
    private int _focused = -1;
    private Bitmap? _surface;
    private Graphics? _surfaceGraphics;

    private static readonly StringFormat TextFormat = new()
    {
        LineAlignment = StringAlignment.Center,
        Trimming = StringTrimming.EllipsisCharacter,
        FormatFlags = StringFormatFlags.NoWrap
    };

    /// <param name="activates">True when the bar takes keyboard focus; recording keeps focus in the recorded app.</param>
    public CaptureControlBar(
        Rectangle captureRegion,
        string status,
        IReadOnlyList<CaptureBarButton> buttons,
        Color? indicator = null,
        bool activates = false)
    {
        _captureRegion = captureRegion;
        _screenArea = Screen.FromRectangle(captureRegion).Bounds;
        _buttons = [.. buttons];
        _buttonRects = new Rectangle[buttons.Count];
        _indicator = indicator;
        _activates = activates;
        _status = status;

        Text = "OddSnap";
        FormBorderStyle = FormBorderStyle.None;
        ShowInTaskbar = false;
        TopMost = true;
        KeyPreview = true;
        StartPosition = FormStartPosition.Manual;
        LayoutBar();
    }

    /// <summary>Keys the capture handles itself when no button has keyboard focus. Returns true if handled.</summary>
    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    public Func<Keys, bool>? CommandKey { get; set; }

    protected override bool ShowWithoutActivation => !_activates;

    protected override CreateParams CreateParams
    {
        get
        {
            var cp = base.CreateParams;
            cp.ExStyle |= User32.WS_EX_TOOLWINDOW | User32.WS_EX_LAYERED;
            if (!_activates)
                cp.ExStyle |= User32.WS_EX_NOACTIVATE;
            return cp;
        }
    }

    protected override AccessibleObject CreateAccessibilityInstance()
        => new ChromeAccessibleObject(this, "OddSnap", () => _buttons
            .Select((button, i) => new ChromeAccessibleItem(
                LocalizationService.Translate(button.Label),
                button.Shortcut,
                RectangleToScreen(_buttonRects[i]),
                Selected: false,
                button.Invoke))
            .ToArray());

    protected override void OnHandleCreated(EventArgs e)
    {
        base.OnHandleCreated(e);
        CaptureWindowExclusion.Apply(this);
    }

    protected override void OnShown(EventArgs e)
    {
        base.OnShown(e);
        UpdateSurface();
    }

    public void SetStatus(string status)
    {
        if (IsDisposed || Disposing || _status == status)
            return;

        _status = status;
        if (MeasureText(status, _statusFont) > _statusRect.Width)
            LayoutBar();
        UpdateSurface();
    }

    /// <summary>Swaps a button for another, such as Pause for Resume, and recolors the status dot.</summary>
    public void SetButton(int index, CaptureBarButton button, Color indicator)
    {
        if (IsDisposed || Disposing)
            return;

        _toolTip.Hide();
        _buttons[index] = button;
        _indicator = indicator;
        LayoutBar();
        UpdateSurface();
    }

    private static int MeasureText(string text, Font font)
        => TextRenderer.MeasureText(text, font, Size.Empty, TextFormatFlags.NoPadding | TextFormatFlags.SingleLine).Width + 6;

    private void LayoutBar()
    {
        int maxWidth = _screenArea.Width - WindowsDockRenderer.ShadowExtent * 2;
        int width = LayoutContent(labels: true);
        if (width > maxWidth)
            width = LayoutContent(labels: false);

        var bar = GetPlacement(
            _captureRegion,
            _screenArea,
            new Size(width, WindowsDockRenderer.SurfaceHeight),
            UiChrome.ScaleInt(14),
            UiChrome.ScaleInt(12));
        Bounds = Rectangle.Inflate(bar, WindowsDockRenderer.ShadowExtent, WindowsDockRenderer.ShadowExtent);
    }

    /// <summary>Positions everything inside the window and returns the bar width.</summary>
    private int LayoutContent(bool labels)
    {
        _showLabels = labels;
        int origin = WindowsDockRenderer.ShadowExtent;
        int height = WindowsDockRenderer.SurfaceHeight;
        int buttonHeight = UiChrome.ScaleInt(32);
        int x = origin + UiChrome.ScaleInt(16);
        if (_indicator is not null)
            x += UiChrome.ScaleInt(18);

        // Round up so a ticking clock does not resize the bar for every digit.
        int step = UiChrome.ScaleInt(16);
        int statusWidth = (MeasureText(_status, _statusFont) + step - 1) / step * step;
        _statusRect = new Rectangle(x, origin, statusWidth, height);
        x = _statusRect.Right + UiChrome.ScaleInt(16);

        for (int i = 0; i < _buttons.Length; i++)
        {
            int buttonWidth = labels
                ? UiChrome.ScaleInt(11 + 16 + 8 + 11) + MeasureText(LocalizationService.Translate(_buttons[i].Label), _labelFont)
                : buttonHeight;
            _buttonRects[i] = new Rectangle(x, origin + (height - buttonHeight) / 2, buttonWidth, buttonHeight);
            x += buttonWidth + UiChrome.ScaleInt(i == _buttons.Length - 1 ? 8 : 4);
        }

        _barRect = new Rectangle(origin, origin, x - origin, height);
        return _barRect.Width;
    }

    /// <summary>
    /// Picks the first spot that does not cover the captured region: above, below, right, left, then the
    /// screen edges. A region that fills the screen gets the spot with the least overlap.
    /// </summary>
    internal static Rectangle GetPlacement(Rectangle region, Rectangle area, Size size, int gap, int edge)
    {
        size = new Size(
            Math.Min(size.Width, Math.Max(1, area.Width - edge * 2)),
            Math.Min(size.Height, Math.Max(1, area.Height - edge * 2)));
        int minX = area.Left + edge, minY = area.Top + edge;
        int maxX = Math.Max(minX, area.Right - edge - size.Width), maxY = Math.Max(minY, area.Bottom - edge - size.Height);
        int centerX = region.Left + (region.Width - size.Width) / 2;
        int centerY = region.Top + (region.Height - size.Height) / 2;
        int screenCenterX = area.Left + (area.Width - size.Width) / 2;

        Rectangle At(int x, int y) => new(new Point(Math.Clamp(x, minX, maxX), Math.Clamp(y, minY, maxY)), size);
        Rectangle[] candidates =
        [
            At(centerX, region.Top - size.Height - gap),
            At(centerX, region.Bottom + gap),
            At(region.Right + gap, centerY),
            At(region.Left - size.Width - gap, centerY),
            At(screenCenterX, minY),
            At(screenCenterX, maxY),
            At(minX, minY),
            At(maxX, minY),
            At(minX, maxY),
            At(maxX, maxY)
        ];

        static long Overlap(Rectangle a, Rectangle b)
        {
            var shared = Rectangle.Intersect(a, b);
            return (long)shared.Width * shared.Height;
        }

        return candidates.MinBy(candidate => Overlap(candidate, region));
    }

    private void UpdateSurface()
    {
        var size = Size;
        if (size.Width <= 0 || size.Height <= 0 || IsDisposed || !IsHandleCreated)
            return;

        if (_surface is null || _surface.Size != size)
        {
            _surfaceGraphics?.Dispose();
            _surface?.Dispose();
            _surface = new Bitmap(size.Width, size.Height, PixelFormat.Format32bppPArgb);
            _surfaceGraphics = Graphics.FromImage(_surface);
        }

        var g = _surfaceGraphics!;
        g.Clear(Color.Transparent);
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.InterpolationMode = InterpolationMode.HighQualityBicubic;
        g.PixelOffsetMode = PixelOffsetMode.HighQuality;
        g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;
        PaintBar(g);
        g.Flush(FlushIntention.Sync);
        LayeredWindowSurface.Update(Handle, _surface, Bounds);
    }

    private void PaintBar(Graphics g)
    {
        WindowsDockRenderer.PaintSurface(g, _barRect);

        if (_indicator is { } indicator)
        {
            int dot = UiChrome.ScaleInt(8);
            g.FillEllipse(SketchRenderer.GetToolColorBrush(indicator),
                _barRect.X + UiChrome.ScaleInt(16), _barRect.Y + (_barRect.Height - dot) / 2f, dot, dot);
        }

        g.DrawString(_status, _statusFont, SketchRenderer.GetToolColorBrush(UiChrome.SurfaceTextPrimary), _statusRect, TextFormat);

        for (int i = 0; i < _buttons.Length; i++)
        {
            var button = _buttons[i];
            var rect = _buttonRects[i];
            bool pressed = _pressed == i, hovered = _hovered == i;
            if (button.Primary)
                WindowsDockRenderer.PaintAccentButton(g, rect, hovered, pressed);
            else
                WindowsDockRenderer.PaintButton(g, rect, active: false, hovered, pressed);

            var color = button.Primary ? UiChrome.TextOnAccent : UiChrome.SurfaceTextPrimary;
            int icon = UiChrome.ScaleInt(16);
            int iconX = _showLabels ? rect.X + UiChrome.ScaleInt(11) : rect.X + (rect.Width - icon) / 2;
            FluentIcons.DrawIcon(g, button.Icon, new RectangleF(iconX, rect.Y + (rect.Height - icon) / 2f, icon, icon), color, 0f, active: button.Primary);
            if (_showLabels)
            {
                int textX = iconX + icon + UiChrome.ScaleInt(8);
                g.DrawString(LocalizationService.Translate(button.Label), _labelFont, SketchRenderer.GetToolColorBrush(color),
                    new RectangleF(textX, rect.Y, rect.Right - textX, rect.Height), TextFormat);
            }

            if (_focused == i)
                WindowsDockRenderer.PaintFocusRing(g, rect);
        }
    }

    private int ButtonAt(Point point) => Array.FindIndex(_buttonRects, rect => rect.Contains(point));

    protected override void OnMouseMove(MouseEventArgs e)
    {
        base.OnMouseMove(e);
        SetHovered(ButtonAt(e.Location));
    }

    protected override void OnMouseLeave(EventArgs e)
    {
        base.OnMouseLeave(e);
        _pressed = -1;
        SetHovered(-1);
    }

    private void SetHovered(int index)
    {
        if (_hovered == index)
            return;

        _hovered = index;
        Cursor = index >= 0 ? Cursors.Hand : Cursors.Default;
        UpdateSurface();
        if (index < 0)
        {
            _toolTip.Hide();
            return;
        }

        var button = _buttons[index];
        string text = LocalizationService.Translate(button.Label);
        if (button.Shortcut is not null)
            text += $" ({button.Shortcut})";
        _toolTip.ShowNear(this, text, RectangleToScreen(_buttonRects[index]), above: Top < _captureRegion.Top);
    }

    protected override void OnMouseDown(MouseEventArgs e)
    {
        base.OnMouseDown(e);
        if (e.Button != MouseButtons.Left)
            return;

        _focused = -1;
        _pressed = ButtonAt(e.Location);
        _toolTip.Hide();
        UpdateSurface();
    }

    protected override void OnMouseUp(MouseEventArgs e)
    {
        base.OnMouseUp(e);
        int pressed = _pressed;
        _pressed = -1;
        if (e.Button != MouseButtons.Left || pressed < 0)
            return;

        UpdateSurface();
        if (ButtonAt(e.Location) == pressed)
            _buttons[pressed].Invoke();
    }

    protected override void OnDeactivate(EventArgs e)
    {
        base.OnDeactivate(e);
        if (_focused < 0)
            return;

        _focused = -1;
        UpdateSurface();
    }

    protected override bool ProcessCmdKey(ref Message msg, Keys keyData)
    {
        int step = keyData switch
        {
            Keys.Tab or Keys.Right => 1,
            Keys.Tab | Keys.Shift or Keys.Left => -1,
            _ => 0
        };
        if (step != 0)
        {
            _focused = _focused < 0
                ? (step > 0 ? 0 : _buttons.Length - 1)
                : (_focused + step + _buttons.Length) % _buttons.Length;
            UpdateSurface();
            return true;
        }

        if (_focused >= 0 && keyData is (Keys.Enter or Keys.Space))
        {
            _buttons[_focused].Invoke();
            return true;
        }

        return CommandKey?.Invoke(keyData) == true || base.ProcessCmdKey(ref msg, keyData);
    }

    protected override void Dispose(bool disposing)
    {
        if (disposing)
        {
            if (IsHandleCreated)
                CaptureWindowExclusion.Unregister(Handle);
            _toolTip.Dispose();
            _surfaceGraphics?.Dispose();
            _surface?.Dispose();
            _statusFont.Dispose();
            _labelFont.Dispose();
        }

        base.Dispose(disposing);
    }
}
