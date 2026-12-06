using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Animation;
using Orientation = System.Windows.Controls.Orientation;
using Point = System.Windows.Point;
using RadioButton = System.Windows.Controls.RadioButton;

namespace OddSnap.UI.Controls;

/// <summary>
/// The accent pill that marks the selected navigation item or tab. Like in Windows 11 it stretches
/// toward the new item and then catches up, instead of jumping.
/// </summary>
internal sealed class SlidingIndicator
{
    private const double Length = 16;
    private static readonly TimeSpan Stretched = TimeSpan.FromMilliseconds(70), Settled = TimeSpan.FromMilliseconds(220);

    private readonly FrameworkElement _pill;
    private readonly System.Windows.Controls.Panel _items;
    private readonly bool _vertical;
    private readonly TranslateTransform _offset = new();

    /// <param name="pill">Placed at the top left of the same container as <paramref name="items"/>.</param>
    public SlidingIndicator(FrameworkElement pill, System.Windows.Controls.Panel items, Orientation orientation)
    {
        _pill = pill;
        _items = items;
        _vertical = orientation == Orientation.Vertical;
        _pill.RenderTransform = _offset;
        foreach (var item in items.Children.OfType<RadioButton>())
        {
            item.Checked += (_, _) => Place(animate: true);
            item.SizeChanged += (_, _) => Place(animate: false);
        }

        items.SizeChanged += (_, _) => Place(animate: false);
        items.Loaded += (_, _) => Place(animate: false);
    }

    private DependencyProperty OffsetProperty => _vertical ? TranslateTransform.YProperty : TranslateTransform.XProperty;
    private DependencyProperty LengthProperty => _vertical ? FrameworkElement.HeightProperty : FrameworkElement.WidthProperty;

    private void Place(bool animate)
    {
        var selected = _items.Children.OfType<RadioButton>().FirstOrDefault(item => item.IsChecked == true);
        if (selected is null || selected.ActualHeight <= 0)
            return;

        var origin = selected.TranslatePoint(new Point(), _items);
        double target = _vertical
            ? origin.Y + (selected.ActualHeight - Length) / 2
            : origin.X + (selected.ActualWidth - Length) / 2;
        double current = (double)_offset.GetValue(OffsetProperty);

        _offset.BeginAnimation(OffsetProperty, null);
        _pill.BeginAnimation(LengthProperty, null);
        _offset.SetValue(OffsetProperty, target);
        _pill.SetValue(LengthProperty, Length);
        if (!_vertical)
            _offset.Y = origin.Y + selected.ActualHeight - 5;

        if (!animate || Motion.Disabled || !_pill.IsVisible || Math.Abs(target - current) < 1)
            return;

        bool forward = target > current;
        _offset.BeginAnimation(OffsetProperty, Frames(current, forward ? current : target, target));
        _pill.BeginAnimation(LengthProperty, Frames(Length, Math.Abs(target - current) + Length, Length));
    }

    private static DoubleAnimationUsingKeyFrames Frames(double from, double stretched, double to)
    {
        // Stop at the end: the property already holds the final value, so a resize can move it later.
        var animation = new DoubleAnimationUsingKeyFrames { FillBehavior = FillBehavior.Stop };
        animation.KeyFrames.Add(new DiscreteDoubleKeyFrame(from, KeyTime.FromTimeSpan(TimeSpan.Zero)));
        animation.KeyFrames.Add(new EasingDoubleKeyFrame(stretched, KeyTime.FromTimeSpan(Stretched), new QuadraticEase { EasingMode = EasingMode.EaseIn }));
        animation.KeyFrames.Add(new SplineDoubleKeyFrame(to, KeyTime.FromTimeSpan(Settled), PageTransition.FastOutSlowIn));
        PageTransition.UseScreenRefreshRate(animation);
        return animation;
    }
}
