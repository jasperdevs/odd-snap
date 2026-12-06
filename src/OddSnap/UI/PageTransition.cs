using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Threading;

namespace OddSnap.UI;

/// <summary>
/// Windows 11 page motion as a push, without a fade: navigation pages slide up into place, and tabs
/// slide in from the side they are on. Duration and easing are the WinUI values for entering content.
/// </summary>
internal static class PageTransition
{
    private const double PageOffset = 100, TabOffset = 140;
    private static readonly TimeSpan Duration = TimeSpan.FromMilliseconds(250); // ControlNormalAnimationDuration
    internal static readonly KeySpline FastOutSlowIn = CreateSpline(0, 0, 0, 1);

    public static void EnterPage(params FrameworkElement[] elements) => Push(elements, 0, PageOffset);

    /// <param name="forward">True when moving to a tab further along.</param>
    public static void EnterTab(FrameworkElement element, bool forward) => Push([element], forward ? TabOffset : -TabOffset, 0);

    private static void Push(FrameworkElement[] elements, double fromX, double fromY)
    {
        foreach (var element in elements)
        {
            if (Motion.Disabled)
            {
                element.RenderTransform = Transform.Identity;
                continue;
            }

            // Wait at the starting point until the page is laid out, so a heavy page does not swallow
            // the first frames.
            var offset = new TranslateTransform(fromX, fromY);
            element.RenderTransform = offset;
            element.Dispatcher.BeginInvoke(DispatcherPriority.Loaded, () =>
            {
                offset.BeginAnimation(TranslateTransform.XProperty, SlideToRest());
                offset.BeginAnimation(TranslateTransform.YProperty, SlideToRest());
            });
        }
    }

    private static DoubleAnimationUsingKeyFrames SlideToRest()
    {
        var animation = new DoubleAnimationUsingKeyFrames();
        animation.KeyFrames.Add(new SplineDoubleKeyFrame(0, KeyTime.FromTimeSpan(Duration), FastOutSlowIn));
        return animation;
    }

    private static KeySpline CreateSpline(double x1, double y1, double x2, double y2)
    {
        var spline = new KeySpline(x1, y1, x2, y2);
        spline.Freeze();
        return spline;
    }
}
