using System.Drawing;
using System.Windows.Forms;
using OddSnap.Helpers;
using OddSnap.Services;

namespace OddSnap.Capture;

/// <summary>The title bar of the editor on Windows 10, with the look of Windows 11.</summary>
internal sealed class EditorTitleBar : Panel
{
    public static int BarHeight => UiChrome.ScaleInt(32);

    public EditorTitleBar()
    {
        Dock = DockStyle.Top;
        Height = BarHeight;
        BackColor = UiChrome.SurfaceWindowBackground;
        Controls.Add(new TitleButton("Minimize", "\uE921", closes: false, form => form.WindowState = FormWindowState.Minimized));
        Controls.Add(new TitleButton("Close", "\uE8BB", closes: true, form => form.Close()));
    }

    protected override void WndProc(ref Message m)
    {
        const int WM_NCHITTEST = 0x0084, HTTRANSPARENT = -1;
        if (m.Msg == WM_NCHITTEST)
        {
            m.Result = HTTRANSPARENT; // the window handles it as its title bar
            return;
        }

        base.WndProc(ref m);
    }

    private sealed class TitleButton : Button
    {
        private readonly Font _font = UiChrome.IconFont(UiChrome.SmallIconText);
        private readonly string _glyph;
        private readonly bool _closes;
        private bool _hovered;

        public TitleButton(string name, string glyph, bool closes, Action<Form> clicked)
        {
            _glyph = glyph;
            _closes = closes;
            AccessibleName = LocalizationService.Translate(name);
            Dock = DockStyle.Right;
            Width = UiChrome.ScaleInt(46);
            TabStop = false;
            Cursor = Cursors.Default;
            SetStyle(ControlStyles.AllPaintingInWmPaint | ControlStyles.UserPaint | ControlStyles.OptimizedDoubleBuffer, true);
            Click += (_, _) =>
            {
                var form = FindForm()!;
                form.ActiveControl = null; // shortcuts go to the image again
                clicked(form);
            };
        }

        protected override void OnMouseEnter(EventArgs e)
        {
            _hovered = true;
            base.OnMouseEnter(e);
            Invalidate();
        }

        protected override void OnMouseLeave(EventArgs e)
        {
            _hovered = false;
            base.OnMouseLeave(e);
            Invalidate();
        }

        protected override void OnPaint(PaintEventArgs e)
        {
            e.Graphics.Clear(UiChrome.SurfaceWindowBackground);
            if (_hovered)
            {
                using var fill = new SolidBrush(_closes ? Color.FromArgb(0xC4, 0x2B, 0x1C) : UiChrome.SurfaceHover);
                e.Graphics.FillRectangle(fill, ClientRectangle);
            }

            TextRenderer.DrawText(e.Graphics, _glyph, _font, ClientRectangle, _hovered && _closes ? Color.White : UiChrome.SurfaceTextPrimary,
                TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.NoPadding);
        }

        protected override void Dispose(bool disposing)
        {
            if (disposing)
                _font.Dispose();
            base.Dispose(disposing);
        }
    }
}
