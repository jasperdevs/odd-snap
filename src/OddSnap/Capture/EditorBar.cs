using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Text;
using System.Windows.Forms;
using OddSnap.Helpers;
using OddSnap.Services;

namespace OddSnap.Capture;

/// <summary>The strip at the bottom of the editor: changes to the whole picture on the left, then zoom, and everything you can do with the result.</summary>
internal sealed class EditorBar : Panel
{
    private readonly BarButton _undo, _redo, _turn, _resize, _addImage, _backdrop, _pin, _zoomOut, _zoom, _zoomIn, _copy, _print, _pdf, _saveCopy, _save;

    public event Action? UndoClicked, RedoClicked, ZoomOutClicked, FitClicked, ZoomInClicked, CopyClicked, PrintClicked, PdfClicked, SaveCopyClicked, SaveClicked, ResizeClicked, BackdropClicked, PinClicked;
    public event Action<Control>? TurnClicked, AddImageClicked;

    public static int BarHeight => UiChrome.ScaleInt(64);

    public EditorBar()
    {
        Dock = DockStyle.Bottom;
        Height = BarHeight;
        SetStyle(ControlStyles.AllPaintingInWmPaint | ControlStyles.UserPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);
        BackColor = UiChrome.SurfaceWindowBackground;

        _undo = Add(new BarButton("Undo", "undo", "Ctrl+Z"), () => UndoClicked?.Invoke());
        _redo = Add(new BarButton("Redo", "redo", "Ctrl+Y"), () => RedoClicked?.Invoke());
        _turn = Add(new BarButton("Rotate or flip", "rotateRight", "Ctrl+R"), () => TurnClicked?.Invoke(_turn!));
        _resize = Add(new BarButton("Resize", "resize", ""), () => ResizeClicked?.Invoke());
        _addImage = Add(new BarButton("Add a picture", "addImage", "Ctrl+V"), () => AddImageClicked?.Invoke(_addImage!));
        _backdrop = Add(new BarButton("Background", "backdrop", "Ctrl+B") { ShowText = true }, () => BackdropClicked?.Invoke());
        _pin = Add(new BarButton("Pin on top", "pin", ""), () => PinClicked?.Invoke());
        _zoomOut = Add(new BarButton("Zoom out", "minimize", "Ctrl+-"), () => ZoomOutClicked?.Invoke());
        _zoom = Add(new BarButton("Fit to window", null, "Ctrl+0") { Quiet = true }, () => FitClicked?.Invoke());
        _zoomIn = Add(new BarButton("Zoom in", "plus", "Ctrl++"), () => ZoomInClicked?.Invoke());
        _copy = Add(new BarButton("Copy", "copy", "Ctrl+C"), () => CopyClicked?.Invoke());
        _print = Add(new BarButton("Print", "print", "Ctrl+P"), () => PrintClicked?.Invoke());
        _pdf = Add(new BarButton("Save as PDF", "pdf", ""), () => PdfClicked?.Invoke());
        _saveCopy = Add(new BarButton("Save as new", null, "Ctrl+Shift+S") { Visible = false }, () => SaveCopyClicked?.Invoke());
        _save = Add(new BarButton("Save", null, "Ctrl+S") { Primary = true }, () => SaveClicked?.Invoke());
    }

    private bool _showsSaveCopy;

    /// <summary>Not for something that was never saved: there saving always makes a new file.</summary>
    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    public bool ShowsSaveCopy
    {
        get => _showsSaveCopy;
        set
        {
            _showsSaveCopy = _saveCopy.Visible = value;
            PerformLayout();
        }
    }

    public void SetHistory(bool canUndo, bool canRedo)
    {
        _undo.Enabled = canUndo;
        _redo.Enabled = canRedo;
    }

    public void SetZoom(int percent, bool canZoomOut, bool canZoomIn)
    {
        _zoom.Text = $"{percent}%";
        _zoom.Invalidate();
        _zoomOut.Enabled = canZoomOut;
        _zoomIn.Enabled = canZoomIn;
    }

    private BarButton Add(BarButton button, Action clicked)
    {
        button.Click += (_, _) => clicked();
        Controls.Add(button);
        return button;
    }

    /// <summary>The narrowest the bar can be with none of its buttons on top of each other.</summary>
    public int NeededWidth
    {
        get
        {
            PerformLayout(); // the buttons are placed from both ends, so what is between them says nothing
            return _zoomIn.Right + UiChrome.ScaleInt(24) + Width - _copy.Left;
        }
    }

    protected override void WndProc(ref Message m)
    {
        const int WM_NCHITTEST = 0x0084, HTCLIENT = 1, HTTRANSPARENT = -1;
        base.WndProc(ref m);
        // On Windows 10 the edges of the window are under this bar.
        if (m.Msg == WM_NCHITTEST && !Native.Dwm.IsWindows11 && FindForm() is { WindowState: FormWindowState.Normal } form
            && RegionOverlayForm.HitTestFrame(form.PointToClient(new Point(unchecked((int)m.LParam.ToInt64()))), form.ClientSize, RegionOverlayForm.FrameGrip, 0) != HTCLIENT)
            m.Result = HTTRANSPARENT;
    }

    protected override void OnLayout(LayoutEventArgs e)
    {
        base.OnLayout(e);
        if (_save is null)
            return;

        int edge = UiChrome.ScaleInt(16), gap = UiChrome.ScaleInt(8), height = UiChrome.ScaleInt(32), y = (Height - height) / 2;
        _undo.Bounds = new Rectangle(edge, y, height + gap, height);
        _redo.Bounds = new Rectangle(_undo.Right + gap / 2, y, height + gap, height);
        int group = gap * 2, icon = height + gap;
        _turn.Bounds = new Rectangle(_redo.Right + group, y, icon, height);
        _resize.Bounds = new Rectangle(_turn.Right + gap / 2, y, icon, height);
        _addImage.Bounds = new Rectangle(_resize.Right + gap / 2, y, icon, height);
        _backdrop.Bounds = new Rectangle(_addImage.Right + gap, y, _backdrop.TextWidth + UiChrome.ScaleInt(52), height);

        int width = Math.Max(UiChrome.ScaleInt(96), _save.TextWidth + UiChrome.ScaleInt(24)), copyWidth = _saveCopy.TextWidth + UiChrome.ScaleInt(24);
        _save.Bounds = new Rectangle(Width - edge - width, y, width, height);
        _saveCopy.Bounds = new Rectangle(_save.Left - gap - copyWidth, y, copyWidth, height);
        _pin.Bounds = new Rectangle((_showsSaveCopy ? _saveCopy : _save).Left - group - icon, y, icon, height);
        _pdf.Bounds = new Rectangle(_pin.Left - gap / 2 - icon, y, icon, height);
        _print.Bounds = new Rectangle(_pdf.Left - gap / 2 - icon, y, icon, height);
        _copy.Bounds = new Rectangle(_print.Left - gap / 2 - icon, y, icon, height);
        // Everything about the picture on the left, everything to do with the result on the right.
        int zoomWidth = UiChrome.ScaleInt(48);
        _zoomOut.Bounds = new Rectangle(_backdrop.Right + group, y, height, height);
        _zoom.Bounds = new Rectangle(_zoomOut.Right, y, zoomWidth, height);
        _zoomIn.Bounds = new Rectangle(_zoom.Right, y, height, height);
    }

    protected override void OnPaint(PaintEventArgs e)
    {
        e.Graphics.Clear(UiChrome.SurfaceWindowBackground);
    }

    /// <summary>A real button (focus, Space, screen readers) with the look of the capture bars.</summary>
    private sealed class BarButton : Button
    {
        private readonly string? _icon;
        private readonly Font _font = UiChrome.ChromeFont(UiChrome.BodyText);
        private readonly string? _tip;
        private WindowsToolTip? _toolTip;
        private bool _hovered, _pressed;

        public BarButton(string label, string? icon, string? shortcut)
        {
            _icon = icon;
            Text = AccessibleName = LocalizationService.Translate(label);
            TextWidth = TextRenderer.MeasureText(Text, _font).Width;
            Cursor = Cursors.Hand;
            SetStyle(ControlStyles.AllPaintingInWmPaint | ControlStyles.UserPaint | ControlStyles.OptimizedDoubleBuffer, true);
            if (shortcut is not null)
                _tip = shortcut.Length > 0 ? $"{Text} ({Helpers.HotkeyFormatter.Shown(shortcut)})" : Text;
        }

        [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
        public bool Primary { get; init; }
        public int TextWidth { get; }

        /// <summary>The name next to the icon.</summary>
        [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
        public bool ShowText { get; init; }

        /// <summary>No fill until pointed at.</summary>
        [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
        public bool Quiet { get; init; }

        protected override void OnMouseEnter(EventArgs e)
        {
            SetState(hovered: true, _pressed, () => base.OnMouseEnter(e));
            if (_tip is not null && FindForm() is { } form)
                (_toolTip ??= new WindowsToolTip()).ShowNear(form, _tip, RectangleToScreen(ClientRectangle), above: true);
        }

        protected override void OnMouseLeave(EventArgs e)
        {
            _toolTip?.Hide();
            SetState(hovered: false, pressed: false, () => base.OnMouseLeave(e));
        }

        protected override void OnMouseDown(MouseEventArgs e)
        {
            _toolTip?.Hide();
            SetState(_hovered, pressed: true, () => base.OnMouseDown(e));
        }

        protected override void OnMouseUp(MouseEventArgs e) => SetState(_hovered, pressed: false, () => base.OnMouseUp(e));

        private void SetState(bool hovered, bool pressed, Action raise)
        {
            _hovered = hovered;
            _pressed = pressed;
            Invalidate();
            raise();
        }

        protected override void OnPaint(PaintEventArgs e)
        {
            var g = e.Graphics;
            g.Clear(UiChrome.SurfaceWindowBackground);
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.TextRenderingHint = TextRenderingHint.ClearTypeGridFit;
            var rect = new RectangleF(1, 1, Width - 2, Height - 2);
            if (Primary)
                WindowsDockRenderer.PaintAccentButton(g, rect, _hovered, _pressed);
            else
                WindowsDockRenderer.PaintButton(g, rect, active: (_icon is null || ShowText) && !Quiet, _hovered && Enabled, _pressed);

            var color = Primary ? UiChrome.TextOnAccent : UiChrome.SurfaceTextPrimary;
            if (!Enabled)
                color = Color.FromArgb(90, color);
            if (_icon is not null)
            {
                float size = UiChrome.ScaleInt(20);
                float x = ShowText ? UiChrome.ScaleInt(12) : (Width - size) / 2;
                FluentIcons.DrawIcon(g, _icon, new RectangleF(x, (Height - size) / 2, size, size), color, 0f);
                if (ShowText)
                    TextRenderer.DrawText(g, Text, _font, Rectangle.FromLTRB((int)(x + size) + UiChrome.ScaleInt(8), 0, Width, Height), color,
                        TextFormatFlags.Left | TextFormatFlags.VerticalCenter | TextFormatFlags.SingleLine | TextFormatFlags.NoPadding);
            }
            else
            {
                TextRenderer.DrawText(g, Text, _font, ClientRectangle, color,
                    TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.SingleLine);
            }

            if (Focused && ShowFocusCues)
                WindowsDockRenderer.PaintFocusRing(g, rect);
        }

        protected override void Dispose(bool disposing)
        {
            if (disposing)
            {
                _font.Dispose();
                _toolTip?.Dispose();
            }
            base.Dispose(disposing);
        }
    }
}
