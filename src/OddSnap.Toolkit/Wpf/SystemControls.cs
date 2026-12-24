using OddSnap.Toolkit;
using SkiaSharp;
using RectangleF = System.Drawing.RectangleF;

namespace System.Windows.Controls
{
    using System.Windows.Controls.Primitives;
    using System.Windows.Documents;

    /// <summary>
    /// The part of a control that the system can draw itself. On a Mac the real switches, buttons, lists and sliders of
    /// Apple are there, and what is in here is not drawn. Elsewhere it is.
    /// </summary>
    public sealed class SystemFace : Decorator
    {
        internal override SystemControl? ForSystem => TemplatedParent switch
        {
            CheckBox or RadioButton or Button or ComboBox => (TemplatedParent as Control)!.ForSystemAs(new Rect(RenderSize)),
            _ => null
        };
    }

    /// <summary>What a button shows, when that is no more than one icon and one line of text.</summary>
    internal static class PlainContent
    {
        public static (string? Icon, string Text)? Of(object? content) => content switch
        {
            null => (null, ""),
            string text => text.Contains('\n') ? null : (null, text),
            Wpf.Ui.Controls.SymbolIcon symbol => (symbol.Text, ""),
            TextBlock block when block.FontFamily.Source.Contains("Icons", StringComparison.Ordinal) => (block.AllText, ""),
            TextBlock block => block.AllText.Contains('\n') ? null : (null, block.AllText),
            StackPanel { Orientation: Orientation.Horizontal } panel => Together(panel),
            _ => null
        };

        private static (string?, string)? Together(StackPanel panel)
        {
            string? icon = null;
            string text = "";
            foreach (var child in panel.Children)
            {
                if (child is not UIElement { Visibility: Visibility.Visible } element)
                    continue;
                if (Of(element) is not { } part || part.Icon is not null && (icon is not null || text.Length > 0) || part.Text.Length > 0 && text.Length > 0)
                    return null;
                icon ??= part.Icon;
                text += part.Text;
            }

            return (icon, text);
        }
    }
}

namespace System.Windows
{
    /// <summary>Finds out which controls of a window the system is to show, and where, while the window is drawn.</summary>
    internal static class SystemControls
    {
        private static List<SystemControl>? _found;

        public static (List<SystemControl>, T) Collect<T>(Func<T> draw)
        {
            var found = _found = [];
            try
            {
                return (found, draw());
            }
            finally
            {
                _found = null;
            }
        }

        /// <summary>Whether the system shows it, and it must not be drawn.</summary>
        public static bool Show(UIElement element, SKCanvas canvas)
        {
            if (_found is null || element.ForSystem is not { } control || !Desktop.Current.HasControl(control.Kind))
                return false;
            var matrix = canvas.TotalMatrix;
            // The ones of the system have one size. Pictures of windows and what grows into view are drawn.
            if (Math.Abs(Math.Abs(matrix.ScaleX) - 1) > 0.001 || Math.Abs(matrix.ScaleY - 1) > 0.001 || matrix.SkewX != 0 || matrix.SkewY != 0)
                return false;
            var area = matrix.MapRect(new SKRect(control.Bounds.Left, control.Bounds.Top, control.Bounds.Right, control.Bounds.Bottom));
            var clip = canvas.DeviceClipBounds;
            if (clip.Width > 0 && clip.Height > 0 && area.IntersectsWith(clip))
                _found.Add(control with { Bounds = new RectangleF(area.Left, area.Top, area.Width, area.Height), Visible = new RectangleF(clip.Left, clip.Top, clip.Width, clip.Height), Opacity = Media.Glass.Opacity });
            return true;
        }
    }
}
