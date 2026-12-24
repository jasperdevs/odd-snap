namespace System.Windows.Media.Animation
{
    public enum EasingMode { EaseIn, EaseOut, EaseInOut }
    public enum FillBehavior { HoldEnd, Stop }

    public interface IEasingFunction
    {
        double Ease(double progress);
    }

    public abstract class EasingFunctionBase : Freezable, IEasingFunction
    {
        public EasingMode EasingMode { get; set; } = EasingMode.EaseOut;
        private protected abstract double EaseIn(double progress);

        public double Ease(double progress) => EasingMode switch
        {
            EasingMode.EaseIn => EaseIn(progress),
            EasingMode.EaseOut => 1 - EaseIn(1 - progress),
            _ => progress < 0.5 ? EaseIn(progress * 2) / 2 : 1 - EaseIn((1 - progress) * 2) / 2
        };
    }

    public sealed class QuadraticEase : EasingFunctionBase { private protected override double EaseIn(double progress) => progress * progress; }
    public sealed class CubicEase : EasingFunctionBase { private protected override double EaseIn(double progress) => progress * progress * progress; }
    public sealed class QuarticEase : EasingFunctionBase { private protected override double EaseIn(double progress) => Math.Pow(progress, 4); }

    public sealed class KeySpline(double x1, double y1, double x2, double y2) : Freezable
    {
        /// <summary>How far the value is when this much of the time has passed.</summary>
        internal double At(double time)
        {
            double low = 0, high = 1, t = time;
            for (int i = 0; i < 24; i++)
            {
                t = (low + high) / 2;
                if (Curve(x1, x2, t) < time)
                    low = t;
                else
                    high = t;
            }

            return Curve(y1, y2, t);
        }

        private static double Curve(double a, double b, double t) => 3 * (1 - t) * (1 - t) * t * a + 3 * (1 - t) * t * t * b + t * t * t;
    }

    public readonly struct KeyTime
    {
        private readonly TimeSpan? _time;
        private readonly double _percent;
        private KeyTime(TimeSpan? time, double percent) => (_time, _percent) = (time, percent);
        public static KeyTime FromTimeSpan(TimeSpan time) => new(time, 0);
        public static KeyTime FromPercent(double percent) => new(null, percent);
        public static implicit operator KeyTime(TimeSpan time) => FromTimeSpan(time);
        internal TimeSpan In(TimeSpan all) => _time ?? all * _percent;
        internal TimeSpan? Time => _time;
    }

    public abstract class DoubleKeyFrame(double value, KeyTime time)
    {
        public double Value { get; set; } = value;
        public KeyTime KeyTime { get; set; } = time;
        internal abstract double Between(double from, double progress);
    }

    public sealed class LinearDoubleKeyFrame(double value, KeyTime time) : DoubleKeyFrame(value, time)
    {
        internal override double Between(double from, double progress) => from + (Value - from) * progress;
    }

    public sealed class DiscreteDoubleKeyFrame(double value, KeyTime time) : DoubleKeyFrame(value, time)
    {
        internal override double Between(double from, double progress) => progress >= 1 ? Value : from;
    }

    public sealed class EasingDoubleKeyFrame(double value, KeyTime time, IEasingFunction? easing = null) : DoubleKeyFrame(value, time)
    {
        internal override double Between(double from, double progress) => from + (Value - from) * (easing?.Ease(progress) ?? progress);
    }

    public sealed class SplineDoubleKeyFrame(double value, KeyTime time, KeySpline spline) : DoubleKeyFrame(value, time)
    {
        internal override double Between(double from, double progress) => from + (Value - from) * spline.At(progress);
    }

    public sealed class DoubleKeyFrameCollection : List<DoubleKeyFrame>;

    public readonly struct RepeatBehavior
    {
        internal bool IsForever { get; private init; }
        public static RepeatBehavior Forever => new() { IsForever = true };
    }

    public abstract class Timeline : Freezable
    {
        public Duration? Duration { get; set; }
        public TimeSpan? BeginTime { get; set; }
        public FillBehavior FillBehavior { get; set; }
        public RepeatBehavior RepeatBehavior { get; set; }
        public bool AutoReverse { get; set; }
        public event EventHandler? Completed;
        public static void SetDesiredFrameRate(Timeline timeline, int? rate) { }

        internal virtual TimeSpan Length => Duration?.TimeSpan ?? TimeSpan.FromSeconds(1);
        internal void RaiseCompleted() => Completed?.Invoke(this, EventArgs.Empty);
    }

    public abstract class AnimationTimeline : Timeline
    {
        /// <param name="origin">The value when it started, for the parts that aren't given.</param>
        internal abstract double At(double origin, double current, TimeSpan time);
    }

    public sealed class DoubleAnimation : AnimationTimeline
    {
        public DoubleAnimation() { }
        public DoubleAnimation(double to, Duration duration) => (To, Duration) = (to, duration);
        public DoubleAnimation(double from, double to, Duration duration) : this(to, duration) => From = from;
        public double? From { get; set; }
        public double? To { get; set; }
        public IEasingFunction? EasingFunction { get; set; }

        internal override double At(double origin, double current, TimeSpan time)
        {
            double progress = Length <= TimeSpan.Zero ? 1 : Math.Clamp(time / Length, 0, 1), from = From ?? origin, to = To ?? current;
            return progress >= 1 ? to : from + (to - from) * (EasingFunction?.Ease(progress) ?? progress);
        }
    }

    public sealed class DoubleAnimationUsingKeyFrames : AnimationTimeline
    {
        public DoubleKeyFrameCollection KeyFrames { get; } = [];
        internal override TimeSpan Length => Duration?.TimeSpan ?? KeyFrames.Max(frame => frame.KeyTime.Time) ?? TimeSpan.FromSeconds(1);

        internal override double At(double origin, double current, TimeSpan time)
        {
            var before = TimeSpan.Zero;
            double value = origin;
            foreach (var frame in KeyFrames)
            {
                var end = frame.KeyTime.In(Length);
                if (time < end)
                    return frame.Between(value, (time - before) / (end - before));
                (before, value) = (end, frame.Value);
            }

            return value;
        }
    }

    /// <summary>Moves values along with the frames of the screen.</summary>
    internal static class Clock
    {
        private sealed record Running(DependencyObject Target, DependencyProperty Property, AnimationTimeline Animation, double Origin, TimeSpan Start);

        private static readonly List<Running> All = [];
        private static bool _runs;

        public static void Begin(DependencyObject target, DependencyProperty property, AnimationTimeline? animation)
        {
            double origin = (double)target.GetValue(property)!;
            All.RemoveAll(running => running.Target == target && running.Property == property);
            if (animation is null)
            {
                target.ClearLayer(property, ValueLayer.Animation);
                return;
            }

            var added = new Running(target, property, animation, origin, CompositionTarget.Now + (animation.BeginTime ?? TimeSpan.Zero));
            All.Add(added);
            Step(added, CompositionTarget.Now);
            if (_runs || All.Count == 0)
                return;
            _runs = true;
            CompositionTarget.Rendering += Tick;
        }

        private static void Tick(object? sender, EventArgs e)
        {
            var now = ((RenderingEventArgs)e).RenderingTime;
            foreach (var running in All.ToArray())
                if (All.Contains(running)) // what one of them does when it ends can stop another
                    Step(running, now);
            if (All.Count > 0)
                return;
            _runs = false;
            CompositionTarget.Rendering -= Tick;
        }

        private static void Step(Running running, TimeSpan now)
        {
            var (target, property, animation, origin, start) = running;
            var time = now - start;
            if (time < TimeSpan.Zero)
                return;
            var length = animation.Length;
            var round = animation.AutoReverse ? length * 2 : length;
            bool ends = !animation.RepeatBehavior.IsForever && time >= round;
            if (animation.RepeatBehavior.IsForever && round > TimeSpan.Zero)
                time = TimeSpan.FromTicks(time.Ticks % round.Ticks);
            if (animation.AutoReverse && time > length)
                time = round > time ? round - time : TimeSpan.Zero;

            if (ends && animation.FillBehavior == FillBehavior.Stop)
                target.ClearLayer(property, ValueLayer.Animation);
            else
                target.SetLayer(property, ValueLayer.Animation, animation.At(origin, origin, time));
            if (!ends)
                return;
            // The value stays. Nothing has to be worked out for it any more.
            All.Remove(running);
            animation.RaiseCompleted();
        }
    }

    public abstract class Animatable : Freezable
    {
        public void BeginAnimation(DependencyProperty property, AnimationTimeline? animation) => Clock.Begin(this, property, animation);
    }

    public abstract class AnimatableTransform : GeneralTransform
    {
        public void BeginAnimation(DependencyProperty property, AnimationTimeline? animation) => Clock.Begin(this, property, animation);
    }
}

namespace System.Windows.Media
{
    public sealed class RenderingEventArgs(TimeSpan time) : EventArgs
    {
        public TimeSpan RenderingTime { get; } = time;
    }

    /// <summary>Raises an event before every frame, for as long as somebody listens.</summary>
    public static class CompositionTarget
    {
        private static readonly Diagnostics.Stopwatch Watch = Diagnostics.Stopwatch.StartNew();
        private static Avalonia.Threading.DispatcherTimer? _timer;
        private static EventHandler? _rendering;

        internal static TimeSpan Now => Watch.Elapsed;

        /// <summary>The fastest screen. Set when the app starts.</summary>
        internal static int FramesPerSecond { get; set; } = 60;

        public static event EventHandler? Rendering
        {
            add
            {
                _rendering += value;
                _timer ??= new Avalonia.Threading.DispatcherTimer(TimeSpan.FromSeconds(1.0 / FramesPerSecond), Avalonia.Threading.DispatcherPriority.Render,
                    (_, _) => _rendering?.Invoke(null, new RenderingEventArgs(Now)));
                _timer.Start();
            }
            remove
            {
                _rendering -= value;
                if (_rendering is null)
                    _timer?.Stop();
            }
        }
    }
}

namespace System.Windows.Markup
{
    /// <summary>The property that what is inside the element in XAML goes to.</summary>
    [AttributeUsage(AttributeTargets.Class)]
    public sealed class ContentPropertyAttribute(string name) : Attribute
    {
        public string Name { get; } = name;
    }
}
