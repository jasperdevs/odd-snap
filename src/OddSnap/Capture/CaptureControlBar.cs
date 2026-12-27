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
/// <param name="Labeled">False for a symbol that is clear enough; the label is in its tooltip.</param>
internal sealed record CaptureBarButton(string Icon, string Label, string? Shortcut, bool Primary, Action Invoke, bool Labeled = true);

/// <summary>
/// Floating status and controls for a capture in progress. Recording and scrolling capture both use
/// this bar, so they look and behave the same. It can be dragged out of the way.
/// </summary>
internal sealed class CaptureControlBar : ScreenPixelForm
{
    private CaptureBarButton[] _buttons;
    private Rectangle _captureRegion;
    private Rectangle _screenArea;
    private Color? _indicator;
    private readonly bool _activates;
    private readonly Font _statusFont = UiChrome.ChromeFont(UiChrome.BodyText, FontStyle.Bold);
    private readonly Font _labelFont = UiChrome.ChromeFont(UiChrome.BodyText);
    private Rectangle[] _buttonRects;
    private readonly WindowsToolTip _toolTip = new();
    private Rectangle _barRect;
    private Rectangle _statusRect;
    private bool _showLabels = true;
    private string _status;
    private int _hovered = -1;
    private int _pressed = -1;
    private int _focused = -1;
    private Point? _dragOffset;
    private bool _wasDragged;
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
        KeyPreview = true;
        StartPosition = FormStartPosition.Manual;
        LayoutBar();
    }

    /// <summary>Keys the capture handles itself when no button has keyboard focus. Returns true if handled.</summary>
    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    public Func<Keys, bool>? CommandKey { get; set; }

    protected override bool ShowWithoutActivation => !_activates;

    protected override bool StaysOnTop => true;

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
        // Not every system gives the keyboard to a new window by itself.
        if (_activates)
            Activate();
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

    /// <summary>Goes on to the next step of the same capture.</summary>
    public void SetContent(string status, IReadOnlyList<CaptureBarButton> buttons, Color? indicator)
    {
        if (IsDisposed || Disposing)
            return;

        _toolTip.Hide();
        _status = status;
        _buttons = [.. buttons];
        _buttonRects = new Rectangle[buttons.Count];
        _indicator = indicator;
        _hovered = _pressed = _focused = -1;
        LayoutBar();
        UpdateSurface();
    }

    /// <summary>The area changed. A bar that was dragged somewhere stays there.</summary>
    public void MoveBeside(Rectangle captureRegion)
    {
        if (IsDisposed || Disposing)
            return;

        _captureRegion = captureRegion;
        if (!_wasDragged)
            _screenArea = Screen.FromRectangle(captureRegion).Bounds;
        LayoutBar();
        UpdateSurface();
    }

    private static int MeasureText(string text, Font font)
        => TextRenderer.MeasureText(text, font, Size.Empty, TextFormatFlags.NoPadding | TextFormatFlags.SingleLine).Width + 6;

    /// <summary>Around the bar, for its smooth edge.</summary>
    private const int Edge = 1;

    private void LayoutBar()
    {
        int maxWidth = _screenArea.Width - Edge * 2;
        int width = LayoutContent(labels: true);
        if (width > maxWidth)
            width = LayoutContent(labels: false);

        var size = new Size(width, BarHeight);
        var bar = _wasDragged
            ? KeepInside(new Rectangle(Left + (Width - width) / 2, Top + Edge, size.Width, size.Height), _screenArea)
            : GetPlacement(_captureRegion, _screenArea, size, UiChrome.ScaleInt(16), UiChrome.ScaleInt(12));
        Bounds = Rectangle.Inflate(bar, Edge, Edge);
    }

    private static int BarHeight => UiChrome.ScaleInt(40);

    internal static Rectangle KeepInside(Rectangle bar, Rectangle area) => new(
        Math.Clamp(bar.X, area.Left, Math.Max(area.Left, area.Right - bar.Width)),
        Math.Clamp(bar.Y, area.Top, Math.Max(area.Top, area.Bottom - bar.Height)),
        bar.Width, bar.Height);

    private bool ShowsLabel(CaptureBarButton button) => _showLabels && button.Labeled;

    /// <summary>Positions everything inside the window and returns the bar width.</summary>
    private int LayoutContent(bool labels)
    {
        _showLabels = labels;
        int origin = Edge;
        int height = BarHeight;
        int buttonHeight = UiChrome.ScaleInt(32), edge = (height - buttonHeight) / 2;
        int x = origin + UiChrome.ScaleInt(16);
        if (_indicator is not null)
            x += UiChrome.ScaleInt(16);

        // Round up so a ticking clock does not resize the bar for every digit.
        int step = UiChrome.ScaleInt(16);
        int statusWidth = (MeasureText(_status, _statusFont) + step - 1) / step * step;
        _statusRect = new Rectangle(x, origin, statusWidth, height);
        x = _statusRect.Right + UiChrome.ScaleInt(8);

        for (int i = 0; i < _buttons.Length; i++)
        {
            int buttonWidth = ShowsLabel(_buttons[i])
                ? UiChrome.ScaleInt(8 + 20 + 8 + 12) + MeasureText(LocalizationService.Translate(_buttons[i].Label), _labelFont)
                : buttonHeight;
            _buttonRects[i] = new Rectangle(x, origin + (height - buttonHeight) / 2, buttonWidth, buttonHeight);
            x += buttonWidth + (i == _buttons.Length - 1 ? edge : UiChrome.ScaleInt(4));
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
            bool pressed = _pressed == i, hovered = _hovered == i, labeled = ShowsLabel(button);
            if (button.Primary)
                WindowsDockRenderer.PaintAccentButton(g, rect, hovered, pressed);
            else
                WindowsDockRenderer.PaintButton(g, rect, active: false, hovered, pressed);

            var color = button.Primary ? UiChrome.TextOnAccent : UiChrome.SurfaceTextPrimary;
            int icon = UiChrome.ScaleInt(20);
            int iconX = labeled ? rect.X + UiChrome.ScaleInt(8) : rect.X + (rect.Width - icon) / 2;
            FluentIcons.DrawIcon(g, button.Icon, new RectangleF(iconX, rect.Y + (rect.Height - icon) / 2f, icon, icon), color, 0f, active: button.Primary);
            if (labeled)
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
        if (_dragOffset is { } offset)
        {
            var mouse = Cursor.Position;
            _wasDragged = true;
            _screenArea = Screen.FromPoint(mouse).Bounds;
            var bar = Rectangle.Inflate(new Rectangle(mouse.X - offset.X, mouse.Y - offset.Y, Width, Height), -Edge, -Edge);
            bar = KeepInside(bar, _screenArea);
            Location = new Point(bar.X - Edge, bar.Y - Edge);
            return;
        }

        SetHovered(ButtonAt(e.Location));
        Cursor = _hovered >= 0 ? Cursors.Hand : _barRect.Contains(e.Location) ? Cursors.SizeAll : Cursors.Default;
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
        if (_pressed < 0 && _barRect.Contains(e.Location))
            _dragOffset = e.Location;
        _toolTip.Hide();
        UpdateSurface();
    }

    protected override void OnMouseUp(MouseEventArgs e)
    {
        base.OnMouseUp(e);
        _dragOffset = null;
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
        // The arrows go between buttons once one has the focus. Before that a capture may use them.
        if (_focused < 0 && keyData is (Keys.Left or Keys.Right) && CommandKey?.Invoke(keyData) == true)
            return true;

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
