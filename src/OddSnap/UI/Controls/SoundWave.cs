using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Animation;
using OddSnap.Presentation;
using OddSnap.Services;
using Size = System.Windows.Size;

namespace OddSnap.UI.Controls;

/// <summary>A sound as bars. They take the accent color from left to right while it plays, and move when another one is chosen.</summary>
public sealed class SoundWave : FrameworkElement
{
    private const int Bars = 24;
    private const double BarWidth = 2, Gap = 2, Tallest = 20;

    // Most of the sounds are over in a tenth of a second, which nobody could follow.
    private static readonly TimeSpan Shortest = TimeSpan.FromMilliseconds(500), Change = TimeSpan.FromMilliseconds(220), Fade = TimeSpan.FromMilliseconds(260);

    private static readonly DependencyProperty
        TimeProperty = Moving("Time", 0), ChangedProperty = Moving("Changed", 1);

    private double _length;
    private double[] _before = new double[Bars], _levels = new double[Bars];

    public SoundWave() => LocalizationService.SetIsLeftToRight(this, true);

    private static DependencyProperty Moving(string name, double value) =>
        DependencyProperty.Register(name, typeof(double), typeof(SoundWave), new FrameworkPropertyMetadata(value, FrameworkPropertyMetadataOptions.AffectsRender));

    private double Get(DependencyProperty property) => (double)GetValue(property);

    public void Show(byte[] wav)
    {
        double changed = Get(ChangedProperty);
        _before = [.. _levels.Select((level, i) => Between(_before[i], level, changed))];
        _levels = SoundService.GetLevels(wav, Bars);
        Move(ChangedProperty, 0, 1, Change);
        InvalidateVisual(); // without animations nothing else has changed
    }

    public void Play(TimeSpan length)
    {
        length = length > Shortest ? length : Shortest;
        _length = length.TotalMilliseconds;
        // At one speed, like the sound. After it the color fades.
        Move(TimeProperty, 0, (length + Fade).TotalMilliseconds, length + Fade, even: true);
    }

    private void Move(DependencyProperty property, double from, double to, TimeSpan time, bool even = false)
    {
        BeginAnimation(property, null);
        SetValue(property, to);
        if (!Motion.Disabled)
            BeginAnimation(property, new DoubleAnimation(from, to, new Duration(time)) { EasingFunction = even ? null : new CubicEase { EasingMode = EasingMode.EaseOut }, FillBehavior = FillBehavior.Stop });
    }

    private static double Between(double from, double to, double share) => from + (to - from) * share;

    protected override Size MeasureOverride(Size availableSize) => new(Bars * (BarWidth + Gap) - Gap, Tallest);

    protected override void OnRender(DrawingContext drawingContext)
    {
        double time = Get(TimeProperty), changed = Get(ChangedProperty);
        double played = _length > 0 ? Math.Min(1, time / _length) * (Bars + 1) : 0, glow = Math.Clamp(1 - (time - _length) / Fade.TotalMilliseconds, 0, 1);
        var quiet = Theme.Brush(Theme.TextMuted);
        var loud = Theme.Brush(Theme.AccentFill);
        for (int i = 0; i < Bars; i++)
        {
            double heard = glow * Math.Clamp(played - i, 0, 1);
            // The bar that is heard right now jumps a little.
            double jump = glow * Math.Max(0, 1 - Math.Abs(played - i - 1) / 2) * 0.25;
            double height = Math.Clamp(Between(_before[i], _levels[i], changed) * (1 + jump) * Tallest, BarWidth, Tallest);
            var bar = new Rect(i * (BarWidth + Gap), (RenderSize.Height - height) / 2, BarWidth, height);
            drawingContext.DrawRoundedRectangle(quiet, null, bar, BarWidth / 2, BarWidth / 2);
            if (heard <= 0)
                continue;
            drawingContext.PushOpacity(heard);
            drawingContext.DrawRoundedRectangle(loud, null, bar, BarWidth / 2, BarWidth / 2);
            drawingContext.Pop();
        }
    }
}
