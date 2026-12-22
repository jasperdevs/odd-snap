using System.Runtime.CompilerServices;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using TextBoxBase = System.Windows.Controls.Primitives.TextBoxBase;

namespace OddSnap.UI;

/// <summary>
/// WPF scrolls the same distance for every wheel message, however far the wheel turned. Touchpads and
/// high-resolution wheels send many small turns, so pages flew by. Here a notch scrolls as far as before, a
/// part of a notch scrolls that part, and the number of lines set in Windows counts.
/// </summary>
internal static class WheelScrolling
{
    private const double LineHeight = 16;
    private static readonly ConditionalWeakTable<ScrollViewer, Target> Targets = [];
    private static bool s_registered;

    /// <summary>Where a page is going until its next layout.</summary>
    private sealed class Target
    {
        public double? Offset;
    }

    public static void Register()
    {
        if (s_registered)
            return;

        s_registered = true;
        EventManager.RegisterClassHandler(typeof(ScrollViewer), UIElement.MouseWheelEvent, new MouseWheelEventHandler(OnMouseWheel));
    }

    private static void OnMouseWheel(object sender, MouseWheelEventArgs e)
    {
        var viewer = (ScrollViewer)sender;
        // Lists that scroll by item, and text boxes, keep their own way.
        if (e.Handled || viewer.CanContentScroll || viewer.ScrollableHeight <= 0 || viewer.TemplatedParent is TextBoxBase)
            return;

        double notch = NotchDistance(SystemParameters.WheelScrollLines, viewer.ViewportHeight);

        // The offset only changes with the next layout. Turns that arrive before it add up.
        var target = Targets.GetValue(viewer, static v =>
        {
            var created = new Target();
            v.ScrollChanged += (_, _) => created.Offset = null;
            return created;
        });
        double start = target.Offset ?? viewer.VerticalOffset;
        double end = Math.Clamp(start - e.Delta / (double)Mouse.MouseWheelDeltaForOneLine * notch, 0, viewer.ScrollableHeight);
        target.Offset = end == viewer.VerticalOffset ? null : end;
        viewer.ScrollToVerticalOffset(end);
        e.Handled = true;
    }

    /// <summary>A negative number of lines is the Windows setting to scroll one screen at a time.</summary>
    internal static double NotchDistance(int lines, double viewport) => lines < 0 ? viewport : lines * LineHeight;
}
