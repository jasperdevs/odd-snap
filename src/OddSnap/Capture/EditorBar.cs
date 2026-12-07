using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Text;
using System.Windows.Forms;
using OddSnap.Helpers;
using OddSnap.Services;

namespace OddSnap.Capture;

/// <summary>The strip at the bottom of the editor: undo and redo on the left, zoom in the middle, close and save on the right.</summary>
internal sealed class EditorBar : Panel
{
    private readonly BarButton _undo, _redo, _zoomOut, _zoom, _zoomIn, _close, _save;

    public event Action? UndoClicked, RedoClicked, ZoomOutClicked, FitClicked, ZoomInClicked, CloseClicked, SaveClicked;

    public static int BarHeight => UiChrome.ScaleInt(64);

    public EditorBar()
    {
        Dock = DockStyle.Bottom;
        Height = BarHeight;
        SetStyle(ControlStyles.AllPaintingInWmPaint | ControlStyles.UserPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);
        BackColor = UiChrome.SurfaceWindowBackground;

        _undo = Add(new BarButton("Undo", "undo", "Ctrl+Z"), () => UndoClicked?.Invoke());
        _redo = Add(new BarButton("Redo", "redo", "Ctrl+Y"), () => RedoClicked?.Invoke());
        _zoomOut = Add(new BarButton("Zoom out", "line", "Ctrl+-"), () => ZoomOutClicked?.Invoke());
        _zoom = Add(new BarButton("Fit to window", null, "Ctrl+0") { Quiet = true }, () => FitClicked?.Invoke());
        _zoomIn = Add(new BarButton("Zoom in", "plus", "Ctrl++"), () => ZoomInClicked?.Invoke());
        _close = Add(new BarButton("Close", null, null), () => CloseClicked?.Invoke());
        _save = Add(new BarButton("Save", null, "Ctrl+S") { Primary = true }, () => SaveClicked?.Invoke());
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

    protected override void OnLayout(LayoutEventArgs e)
    {
        base.OnLayout(e);
        if (_save is null)
            return;

        int edge = UiChrome.ScaleInt(16), gap = UiChrome.ScaleInt(8), height = UiChrome.ScaleInt(32), y = (Height - height) / 2;
        _undo.Bounds = new Rectangle(edge, y, height + gap, height);
        _redo.Bounds = new Rectangle(_undo.Right + gap / 2, y, height + gap, height);
        int zoomWidth = UiChrome.ScaleInt(64), zoomX = (Width - zoomWidth) / 2;
        _zoom.Bounds = new Rectangle(zoomX, y, zoomWidth, height);
        _zoomOut.Bounds = new Rectangle(zoomX - height - gap / 2, y, height, height);
        _zoomIn.Bounds = new Rectangle(_zoom.Right + gap / 2, y, height, height);
        int width = Math.Max(UiChrome.ScaleInt(112), Math.Max(_save.TextWidth, _close.TextWidth) + UiChrome.ScaleInt(32));
        _save.Bounds = new Rectangle(Width - edge - width, y, width, height);
        _close.Bounds = new Rectangle(_save.Left - gap - width, y, width, height);
    }

    protected override void OnPaint(PaintEventArgs e)
    {
        e.Graphics.Clear(UiChrome.SurfaceWindowBackground);
        WindowsDockRenderer.PaintDivider(e.Graphics, new Point(0, 0), new Point(Width, 0));
    }

    /// <summary>A real button (focus, Space, screen readers) with the look of the capture bars.</summary>
    private sealed class BarButton : Button
    {
        private readonly string? _icon;
        private readonly Font _font = UiChrome.ChromeFont(10.5f);
        private readonly ToolTip _toolTip = new();
        private bool _hovered, _pressed;

        public BarButton(string label, string? icon, string? shortcut)
        {
            _icon = icon;
            Text = AccessibleName = LocalizationService.Translate(label);
            TextWidth = TextRenderer.MeasureText(Text, _font).Width;
            Cursor = Cursors.Hand;
            SetStyle(ControlStyles.AllPaintingInWmPaint | ControlStyles.UserPaint | ControlStyles.OptimizedDoubleBuffer, true);
            if (shortcut is not null)
                _toolTip.SetToolTip(this, $"{Text} ({shortcut})");
        }

        [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
        public bool Primary { get; init; }
        public int TextWidth { get; }

        /// <summary>No fill until pointed at.</summary>
        [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
        public bool Quiet { get; init; }

        protected override void OnMouseEnter(EventArgs e) => SetState(hovered: true, _pressed, () => base.OnMouseEnter(e));
        protected override void OnMouseLeave(EventArgs e) => SetState(hovered: false, pressed: false, () => base.OnMouseLeave(e));
        protected override void OnMouseDown(MouseEventArgs e) => SetState(_hovered, pressed: true, () => base.OnMouseDown(e));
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
                WindowsDockRenderer.PaintButton(g, rect, active: _icon is null && !Quiet, _hovered && Enabled, _pressed);

            var color = Primary ? UiChrome.TextOnAccent : UiChrome.SurfaceTextPrimary;
            if (!Enabled)
                color = Color.FromArgb(90, color);
            if (_icon is not null)
            {
                float size = UiChrome.ScaleInt(18);
                FluentIcons.DrawIcon(g, _icon, new RectangleF((Width - size) / 2, (Height - size) / 2, size, size), color, 0f);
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
                _toolTip.Dispose();
            }
            base.Dispose(disposing);
        }
    }
}
