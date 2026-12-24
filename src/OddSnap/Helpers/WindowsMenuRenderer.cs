using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Text;
using System.Windows.Forms;

namespace OddSnap.Helpers;

public static class WindowsMenuRenderer
{
    public const int DefaultWidth = 240;
    public const int RowHeight = 32;
    private const int IconSize = 20;

    /// <summary>
    /// For every item, instead of the menu's own: WinForms sizes that one for the monitor by itself, but nothing else
    /// about the menu. Everything here follows <see cref="UiChrome.DpiScale"/>, like the toolbar the menu belongs to.
    /// </summary>
    private static Font ItemFont => UiChrome.SharedFont(UiChrome.BodyText);

    public static ContextMenuStrip Create(bool showImages = true, int minWidth = DefaultWidth)
    {
        Theme.Refresh();
        // Windows 11 flyout palette (same values as the WPF-UI menus elsewhere in the app).
        // TextRenderer ignores alpha, so text colors are flattened onto the menu background.
        var bg = UiChrome.SurfacePill;
        var fg = Flatten(UiChrome.SurfaceTextPrimary, bg);
        var muted = Flatten(UiChrome.SurfaceTextSecondary, bg);
        var hover = UiChrome.SurfaceHover;
        var active = UiChrome.SurfaceSelected;
        var sep = UiChrome.SurfaceBorderSubtle;
        var stroke = Flatten(UiChrome.SurfaceStroke, bg);

        var menu = new ContextMenuStrip
        {
            BackColor = bg,
            ForeColor = fg,
            ShowImageMargin = showImages,
            ShowCheckMargin = false,
            Padding = new Padding(0, 4, 0, 4),
            DropShadowEnabled = false,
            MinimumSize = new Size(minWidth, 0),
            Renderer = new Renderer(bg, fg, hover, active, muted, sep, stroke, showImages)
        };

        ApplyMenuMetrics(menu, minWidth);
        menu.Opening += (_, _) => ApplyMenuMetrics(menu, minWidth);
        menu.HandleCreated += (s, _) =>
        {
            try
            {
                var strip = (ContextMenuStrip)s!;
                ApplyMenuMetrics(strip, minWidth);
                var handle = strip.Handle;
                OddSnap.Native.Dwm.TrySetWindowCornerPreference(handle, OddSnap.Native.Dwm.DWMWCP_ROUND);
                OddSnap.Native.Dwm.TryRemoveOutline(handle);
                OddSnap.Native.Dwm.TrySetImmersiveDarkMode(handle, UiChrome.IsDark);
                ApplyRoundedRegion(strip);
            }
            catch { }
        };
        // The press that opens a menu can also move the focus to another part of OddSnap, which would close it right away.
        menu.Closing += (_, e) => e.Cancel |= e.CloseReason == ToolStripDropDownCloseReason.AppFocusChange && Native.User32.GetActiveWindow() != 0;
        menu.SizeChanged += (_, _) => ApplyRoundedRegion(menu);
        menu.Disposed += (_, _) => menu.Region?.Dispose();

        return menu;
    }

    public static ToolStripMenuItem Item(
        string text,
        string? shortcut = null,
        string? iconId = null,
        bool active = false,
        bool danger = false)
    {
        // Windows menus draw destructive items like any other item.
        _ = danger;
        var color = UiChrome.SurfaceTextPrimary;
        var imageColor = Color.FromArgb(255, color.R, color.G, color.B);

        return new ToolStripMenuItem(text)
        {
            AutoSize = false,
            Height = RowHeight,
            Width = DefaultWidth,
            Font = ItemFont,
            ForeColor = color,
            Image = iconId is null ? null : FluentIcons.RenderBitmap(iconId, imageColor, ScaleForScreen(IconSize), active),
            ImageScaling = ToolStripItemImageScaling.None,
            ShortcutKeyDisplayString = shortcut ?? string.Empty,
            Tag = active
        };
    }

    public static int NormalizeItemWidths(ContextMenuStrip menu, int minWidth = DefaultWidth)
    {
        ApplyMenuMetrics(menu, minWidth);

        int width = ScaleForScreen(minWidth);
        int textPadding = ScaleForScreen(menu.ShowImageMargin ? 124 : 76);
        using var g = Graphics.FromHwnd(IntPtr.Zero);
        foreach (ToolStripItem item in menu.Items)
        {
            if (item is not ToolStripMenuItem menuItem)
                continue;

            int text = TextRenderer.MeasureText(g, menuItem.Text, menuItem.Font).Width;
            int shortcut = string.IsNullOrWhiteSpace(menuItem.ShortcutKeyDisplayString)
                ? 0
                : TextRenderer.MeasureText(g, menuItem.ShortcutKeyDisplayString, menuItem.Font).Width;
            width = Math.Max(width, text + shortcut + textPadding);
        }

        SetMenuWidth(menu, width);
        return width;
    }

    public static void SetMenuWidth(ContextMenuStrip menu, int width)
    {
        int rowHeight = GetScaledRowHeight();

        width = Math.Max(ScaleForScreen(120), width);
        menu.MinimumSize = new Size(width, 0);
        menu.Width = width;
        foreach (ToolStripItem item in menu.Items)
        {
            if (item is ToolStripMenuItem menuItem)
            {
                menuItem.AutoSize = false;
                menuItem.Width = width;
                menuItem.Height = rowHeight;
            }
        }
    }

    private static int GetScaledRowHeight()
    {
        int measuredText = TextRenderer.MeasureText("Ag", ItemFont).Height + ScaleForScreen(12);
        return Math.Max(ScaleForScreen(RowHeight), measuredText);
    }

    public static int EstimateMenuHeight(int itemCount)
        => GetScaledRowHeight() * Math.Max(1, itemCount) + ScaleForScreen(12);

    private static void ApplyMenuMetrics(ContextMenuStrip menu, int minWidth)
    {
        menu.Padding = new Padding(
            0,
            ScaleForScreen(4),
            0,
            ScaleForScreen(4));

        SetMenuWidth(menu, Math.Max(menu.Width, ScaleForScreen(minWidth)));
    }

    private static int ScaleForScreen(int value)
        => Math.Max(1, (int)Math.Round(value * UiChrome.DpiScale, MidpointRounding.AwayFromZero));

    private static void ApplyRoundedRegion(ContextMenuStrip menu)
    {
        // Windows 11 rounds the window itself, with smooth corners and a proper shadow, but only
        // when it has no region. Windows 10 needs the region.
        if (menu.Width <= 0 || menu.Height <= 0 || OddSnap.Native.Dwm.IsWindows11)
            return;

        using var path = Renderer.RoundedRect(new Rectangle(0, 0, menu.Width, menu.Height), ScaleForScreen(Look.SurfaceRadius));
        var previous = menu.Region;
        menu.Region = new Region(path);
        previous?.Dispose();
    }

    internal static Color Flatten(Color color, Color background)
    {
        int Mix(int f, int b) => (f * color.A + b * (255 - color.A)) / 255;
        return Color.FromArgb(Mix(color.R, background.R), Mix(color.G, background.G), Mix(color.B, background.B));
    }

    private sealed class Renderer : ToolStripProfessionalRenderer
    {
        private readonly Color _bg;
        private readonly Color _fg;
        private readonly Color _hover;
        private readonly Color _active;
        private readonly Color _muted;
        private readonly Color _sep;
        private readonly Color _stroke;
        private readonly bool _showImages;

        public Renderer(Color bg, Color fg, Color hover, Color active, Color muted, Color sep, Color stroke, bool showImages)
            : base(new ColorTable(bg))
        {
            _bg = bg;
            _fg = fg;
            _hover = hover;
            _active = active;
            _muted = muted;
            _sep = sep;
            _stroke = stroke;
            _showImages = showImages;
        }

        /// <summary>The same place from the other side, in a language that begins there.</summary>
        private static Rectangle Place(Rectangle place, ToolStripItem item) =>
            Services.LocalizationService.ReadsFromTheRight ? place with { X = item.Width - place.Right } : place;

        protected override void OnRenderToolStripBackground(ToolStripRenderEventArgs e)
        {
            using var brush = new SolidBrush(_bg);
            e.Graphics.FillRectangle(brush, e.AffectedBounds);
        }

        protected override void OnRenderToolStripBorder(ToolStripRenderEventArgs e)
        {
            if (Theme.Contrast is null || OddSnap.Native.Dwm.IsWindows11)
                return;

            using var pen = new Pen(_stroke);
            using var path = RoundedRect(new Rectangle(0, 0, e.ToolStrip.Width - 1, e.ToolStrip.Height - 1), ScaleForScreen(Look.SurfaceRadius));
            e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
            e.Graphics.DrawPath(pen, path);
        }

        protected override void OnRenderImageMargin(ToolStripRenderEventArgs e)
        {
            // Suppress the renderer's default image-margin background.
        }

        protected override void OnRenderMenuItemBackground(ToolStripItemRenderEventArgs e)
        {
            bool active = e.Item.Tag is true;
            if (!e.Item.Selected && !active)
                return;

            e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
            int insetX = ScaleForScreen(4);
            int insetY = ScaleForScreen(2);
            var rect = new Rectangle(insetX, insetY, e.Item.Width - (insetX * 2), e.Item.Height - (insetY * 2));
            using var brush = new SolidBrush(active ? _active : _hover);
            using var path = RoundedRect(rect, ScaleForScreen(Look.ControlRadius));
            e.Graphics.FillPath(brush, path);
            if (Theme.Contrast is not null && e.Item.Selected)
            {
                // Contrast themes have no subtle fills, so outline the item instead.
                using var outline = new Pen(UiChrome.SystemAccent, 2f);
                e.Graphics.DrawPath(outline, path);
            }

            if (!active)
                return;

            // Same accent pill as the selected item in Windows lists.
            int pillWidth = ScaleForScreen(3), pillHeight = ScaleForScreen(16);
            using var pill = WindowsDockRenderer.RoundedRect(
                Place(new Rectangle(rect.X, rect.Y + (rect.Height - pillHeight) / 2, pillWidth, pillHeight), e.Item),
                pillWidth / 2f);
            using var accent = new SolidBrush(UiChrome.SystemAccent);
            e.Graphics.FillPath(accent, pill);
        }

        protected override void OnRenderItemImage(ToolStripItemImageRenderEventArgs e)
        {
            if (e.Image is null)
                return;

            // At the size it was drawn for: scaling it would blur it.
            e.Graphics.DrawImageUnscaled(e.Image, Place(new Rectangle(ScaleForScreen(12), (e.Item.Height - e.Image.Height) / 2, e.Image.Width, e.Image.Height), e.Item).Location);
        }

        protected override void OnRenderItemText(ToolStripItemTextRenderEventArgs e)
        {
            if (e.Item is not ToolStripMenuItem item)
            {
                base.OnRenderItemText(e);
                return;
            }

            e.Graphics.TextRenderingHint = TextRenderingHint.ClearTypeGridFit;
            string shortcut = item.ShortcutKeyDisplayString ?? string.Empty;
            bool turned = Services.LocalizationService.ReadsFromTheRight;
            int left = ScaleForScreen(_showImages ? 44 : 12);
            int shortcutWidth = string.IsNullOrEmpty(shortcut)
                ? 0
                : TextRenderer.MeasureText(e.Graphics, shortcut, item.Font).Width + ScaleForScreen(16);

            var labelRect = new Rectangle(
                left,
                0,
                Math.Max(ScaleForScreen(24), item.Width - left - shortcutWidth - ScaleForScreen(12)),
                item.Height);
            TextRenderer.DrawText(
                e.Graphics,
                item.Text,
                item.Font,
                Place(labelRect, item),
                item.ForeColor.IsEmpty ? _fg : item.ForeColor,
                (turned ? TextFormatFlags.Right | TextFormatFlags.RightToLeft : TextFormatFlags.Left) | TextFormatFlags.VerticalCenter | TextFormatFlags.EndEllipsis | TextFormatFlags.NoPadding);

            if (shortcut.Length == 0)
                return;

            var shortcutRect = new Rectangle(item.Width - shortcutWidth - ScaleForScreen(12), 0, shortcutWidth, item.Height);
            TextRenderer.DrawText(
                e.Graphics,
                shortcut,
                item.Font,
                Place(shortcutRect, item),
                _muted,
                (turned ? TextFormatFlags.Left : TextFormatFlags.Right) | TextFormatFlags.VerticalCenter | TextFormatFlags.NoPadding);
        }

        protected override void OnRenderSeparator(ToolStripSeparatorRenderEventArgs e)
        {
            int left = ScaleForScreen(_showImages ? 44 : 12);
            var line = Place(new Rectangle(left, e.Item.Height / 2, e.Item.Width - ScaleForScreen(12) - left, 0), e.Item);
            using var pen = new Pen(_sep);
            e.Graphics.DrawLine(pen, line.Left, line.Y, line.Right, line.Y);
        }

        public static GraphicsPath RoundedRect(Rectangle rect, int radius)
        {
            var path = new GraphicsPath();
            int d = radius * 2;
            path.AddArc(rect.X, rect.Y, d, d, 180, 90);
            path.AddArc(rect.Right - d, rect.Y, d, d, 270, 90);
            path.AddArc(rect.Right - d, rect.Bottom - d, d, d, 0, 90);
            path.AddArc(rect.X, rect.Bottom - d, d, d, 90, 90);
            path.CloseFigure();
            return path;
        }
    }

    private sealed class ColorTable : ProfessionalColorTable
    {
        private readonly Color _bg;

        public ColorTable(Color bg)
        {
            _bg = bg;
        }

        public override Color MenuBorder => Color.Transparent;
        public override Color MenuItemBorder => Color.Transparent;
        public override Color ToolStripDropDownBackground => _bg;
        public override Color ImageMarginGradientBegin => _bg;
        public override Color ImageMarginGradientMiddle => _bg;
        public override Color ImageMarginGradientEnd => _bg;
    }
}
