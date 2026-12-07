using System.Globalization;
using System.Windows;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using OddSnap.Helpers;
using Brush = System.Windows.Media.Brush;
using Brushes = System.Windows.Media.Brushes;
using Color = System.Windows.Media.Color;
using Cursors = System.Windows.Input.Cursors;
using MouseEventArgs = System.Windows.Input.MouseEventArgs;
using Pen = System.Windows.Media.Pen;
using Point = System.Windows.Point;

namespace OddSnap.UI;

/// <summary>A strip of pictures with a handle at the start and end, and a line for the current moment.</summary>
internal sealed class TrimBar : FrameworkElement
{
    private const double HandleWidth = 14;
    private const double LabelHeight = 18;
    private const int PictureCount = 12;
    private static readonly TimeSpan Shortest = TimeSpan.FromSeconds(0.1);

    private readonly TimeSpan _duration;
    private readonly BitmapSource?[] _pictures = new BitmapSource?[PictureCount];
    private Grab _grab;
    private double _grabOffset;

    private enum Grab { None, Start, End, Position }

    public TrimBar(TimeSpan duration)
    {
        _duration = duration;
        End = duration;
        Focusable = true;
        FocusVisualStyle = null;
        ClipToBounds = false;
    }

    public TimeSpan Start { get; private set; }
    public TimeSpan End { get; private set; }
    public TimeSpan Position { get; private set; }

    /// <summary>The user moved to another moment.</summary>
    public event Action<TimeSpan>? PositionChanged;
    public event Action? RangeChanged;

    public static string Format(TimeSpan time) => time.TotalHours >= 1
        ? time.ToString(@"h\:mm\:ss", CultureInfo.InvariantCulture)
        : time.ToString(@"m\:ss\.f", CultureInfo.InvariantCulture);

    public void MoveTo(TimeSpan time)
    {
        Position = Clamp(time, TimeSpan.Zero, _duration);
        InvalidateVisual();
    }

    public void SetStart(TimeSpan time)
    {
        Start = Clamp(time, TimeSpan.Zero, Max(TimeSpan.Zero, End - Shortest));
        RangeChanged?.Invoke();
        InvalidateVisual();
    }

    public void SetEnd(TimeSpan time)
    {
        End = Clamp(time, Min(_duration, Start + Shortest), _duration);
        RangeChanged?.Invoke();
        InvalidateVisual();
    }

    /// <summary>Whether picture <paramref name="index"/> of <paramref name="count"/> is one the strip shows.</summary>
    public bool Wants(int index, int count) => Enumerable.Range(0, PictureCount).Any(slot => SlotPicture(slot, count) == index);

    public void AddPicture(int index, int count, BitmapSource picture)
    {
        for (int slot = 0; slot < PictureCount; slot++)
        {
            if (SlotPicture(slot, count) == index)
                _pictures[slot] = picture;
        }

        InvalidateVisual();
    }

    private static int SlotPicture(int slot, int count) => Math.Min(count - 1, (int)((slot + 0.5) / PictureCount * count));

    private double StripWidth => Math.Max(1, ActualWidth - HandleWidth * 2);
    private double XOf(TimeSpan time) => HandleWidth + time / _duration * StripWidth;
    private TimeSpan TimeAt(double x) => Clamp(_duration * ((x - HandleWidth) / StripWidth), TimeSpan.Zero, _duration);

    protected override void OnRender(DrawingContext drawing)
    {
        double height = Math.Max(1, ActualHeight - LabelHeight);
        drawing.DrawRectangle(Brushes.Transparent, null, new Rect(0, 0, ActualWidth, ActualHeight));
        var strip = new Rect(HandleWidth, 0, StripWidth, height);
        var empty = TryFindResource("ControlFillColorDefaultBrush") as Brush ?? Brushes.Gray;
        drawing.DrawRectangle(empty, null, strip);

        double slotWidth = StripWidth / PictureCount;
        drawing.PushClip(new RectangleGeometry(strip));
        for (int slot = 0; slot < PictureCount; slot++)
        {
            if (_pictures[slot] is not { } picture)
                continue;
            var area = new Rect(strip.X + slot * slotWidth, 0, slotWidth + 0.5, height);
            double scale = Math.Max(area.Width / picture.PixelWidth, area.Height / picture.PixelHeight);
            double w = picture.PixelWidth * scale, h = picture.PixelHeight * scale;
            drawing.PushClip(new RectangleGeometry(area));
            drawing.DrawImage(picture, new Rect(area.X + (area.Width - w) / 2, (height - h) / 2, w, h));
            drawing.Pop();
        }

        double start = XOf(Start), end = XOf(End);
        var cut = new SolidColorBrush(Color.FromArgb(175, 0, 0, 0));
        drawing.DrawRectangle(cut, null, new Rect(strip.X, 0, Math.Max(0, start - strip.X), height));
        drawing.DrawRectangle(cut, null, new Rect(end, 0, Math.Max(0, strip.Right - end), height));
        drawing.Pop();

        var accent = TryFindResource("AccentFillColorDefaultBrush") as Brush ?? Brushes.DodgerBlue;
        var onAccent = TryFindResource("TextOnAccentFillColorPrimaryBrush") as Brush ?? Brushes.White;
        var frame = new Pen(accent, 3);
        drawing.DrawLine(frame, new Point(start - 1, 1.5), new Point(end + 1, 1.5));
        drawing.DrawLine(frame, new Point(start - 1, height - 1.5), new Point(end + 1, height - 1.5));
        DrawHandle(drawing, new Rect(start - HandleWidth, 0, HandleWidth, height), accent, onAccent, left: true);
        DrawHandle(drawing, new Rect(end, 0, HandleWidth, height), accent, onAccent, left: false);

        double now = XOf(Position);
        drawing.DrawRoundedRectangle(Brushes.White, new Pen(Brushes.Black, 1), new Rect(now - 2, -4, 4, height + 8), 2, 2);

        DrawLabel(drawing, Format(Start), start - HandleWidth, height + 3, alignRight: false);
        DrawLabel(drawing, Format(End), end + HandleWidth, height + 3, alignRight: true);
    }

    private static void DrawHandle(DrawingContext drawing, Rect area, Brush fill, Brush grip, bool left)
    {
        var shape = new StreamGeometry();
        using (var path = shape.Open())
        {
            // Rounded on the outside only.
            const double r = 5;
            double outer = left ? area.Left : area.Right, inner = left ? area.Right : area.Left, turn = left ? r : -r;
            var sweep = left ? SweepDirection.Counterclockwise : SweepDirection.Clockwise;
            path.BeginFigure(new Point(inner, area.Top), true, true);
            path.LineTo(new Point(outer + turn, area.Top), false, false);
            path.ArcTo(new Point(outer, area.Top + r), new System.Windows.Size(r, r), 0, false, sweep, false, false);
            path.LineTo(new Point(outer, area.Bottom - r), false, false);
            path.ArcTo(new Point(outer + turn, area.Bottom), new System.Windows.Size(r, r), 0, false, sweep, false, false);
            path.LineTo(new Point(inner, area.Bottom), false, false);
        }

        drawing.DrawGeometry(fill, null, shape);
        drawing.DrawRoundedRectangle(grip, null, new Rect(area.X + area.Width / 2 - 1, area.Y + area.Height / 2 - 8, 2, 16), 1, 1);
    }

    private void DrawLabel(DrawingContext drawing, string text, double x, double y, bool alignRight)
    {
        var label = new FormattedText(text, CultureInfo.CurrentUICulture, System.Windows.FlowDirection.LeftToRight, new Typeface(UiChrome.UiFontFamily, FontStyles.Normal, FontWeights.Normal, FontStretches.Normal), 12,
            TryFindResource("TextFillColorSecondaryBrush") as Brush ?? Brushes.Gray, VisualTreeHelper.GetDpi(this).PixelsPerDip);
        drawing.DrawText(label, new Point(alignRight ? x - label.Width : x, y));
    }

    private Grab HitTest(double x)
    {
        double start = XOf(Start), end = XOf(End);
        if (x >= start - HandleWidth - 4 && x <= start + 2)
            return Grab.Start;
        if (x >= end - 2 && x <= end + HandleWidth + 4)
            return Grab.End;
        return Grab.Position;
    }

    protected override void OnMouseLeftButtonDown(MouseButtonEventArgs e)
    {
        Focus();
        double x = e.GetPosition(this).X;
        _grab = HitTest(x);
        _grabOffset = _grab switch { Grab.Start => x - XOf(Start), Grab.End => x - XOf(End), _ => 0 };
        CaptureMouse();
        Drag(x);
        e.Handled = true;
    }

    protected override void OnMouseMove(MouseEventArgs e)
    {
        double x = e.GetPosition(this).X;
        if (_grab != Grab.None)
            Drag(x);
        else
            Cursor = HitTest(x) is Grab.Start or Grab.End ? Cursors.SizeWE : Cursors.Hand;
    }

    private void Drag(double x)
    {
        var time = TimeAt(x - _grabOffset);
        if (_grab == Grab.Start)
            SetStart(time);
        else if (_grab == Grab.End)
            SetEnd(time);

        // The picture follows whatever is being dragged, so you see where the cut is.
        MoveTo(_grab switch { Grab.Start => Start, Grab.End => End, _ => time });
        PositionChanged?.Invoke(Position);
    }

    protected override void OnMouseLeftButtonUp(MouseButtonEventArgs e) => ReleaseMouseCapture();

    protected override void OnLostMouseCapture(MouseEventArgs e) => _grab = Grab.None;

    private static TimeSpan Clamp(TimeSpan value, TimeSpan min, TimeSpan max) => value < min ? min : value > max ? max : value;
    private static TimeSpan Max(TimeSpan a, TimeSpan b) => a > b ? a : b;
    private static TimeSpan Min(TimeSpan a, TimeSpan b) => a < b ? a : b;
}
