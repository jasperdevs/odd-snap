using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Threading;

namespace OddSnap.UI;

/// <summary>
/// Windows 11 page motion as a short push, without a fade. Content comes from the direction you are
/// going: further down the list from below, back up from above, and tabs from their own side.
/// </summary>
internal static class PageTransition
{
    private const double Distance = 28;
    private static readonly TimeSpan Duration = TimeSpan.FromMilliseconds(200);
    internal static readonly KeySpline FastOutSlowIn = CreateSpline(0.1, 0.9, 0.2, 1);

    /// <param name="forward">True when moving to a page further down the list.</param>
    public static void EnterPage(FrameworkElement element, bool forward) => Push(element, TranslateTransform.YProperty, forward);

    /// <param name="forward">True when moving to a tab further along.</param>
    public static void EnterTab(FrameworkElement element, bool forward) => Push(element, TranslateTransform.XProperty, forward);

    private static void Push(FrameworkElement element, DependencyProperty axis, bool forward)
    {
        if (Motion.Disabled)
        {
            element.RenderTransform = Transform.Identity;
            return;
        }

        var offset = new TranslateTransform();
        offset.SetValue(axis, forward ? Distance : -Distance);
        element.RenderTransform = offset;

        // Start once the page is laid out, so a heavy page does not swallow the first frames.
        element.Dispatcher.BeginInvoke(DispatcherPriority.Loaded, () =>
        {
            var slide = new DoubleAnimationUsingKeyFrames();
            slide.KeyFrames.Add(new SplineDoubleKeyFrame(0, KeyTime.FromTimeSpan(Duration), FastOutSlowIn));
            UseScreenRefreshRate(slide);
            offset.BeginAnimation(axis, slide);
        });
    }

    /// <summary>WPF animates at 60 frames per second unless told otherwise, which looks choppy on faster screens.</summary>
    internal static void UseScreenRefreshRate(Timeline animation)
        => Timeline.SetDesiredFrameRate(animation, Math.Clamp(Helpers.UiChrome.RefreshRateHz, 60, 240));

    private static KeySpline CreateSpline(double x1, double y1, double x2, double y2)
    {
        var spline = new KeySpline(x1, y1, x2, y2);
        spline.Freeze();
        return spline;
    }
}
