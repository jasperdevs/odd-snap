using System.Globalization;
using System.Windows;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using OddSnap.Helpers;
using OddSnap.Services;
using Brush = System.Windows.Media.Brush;
using Brushes = System.Windows.Media.Brushes;
using Color = System.Windows.Media.Color;
using Cursors = System.Windows.Input.Cursors;
using MouseEventArgs = System.Windows.Input.MouseEventArgs;
using Pen = System.Windows.Media.Pen;
using Point = System.Windows.Point;

namespace OddSnap.UI;

/// <summary>A strip of pictures with a handle at the start and end, the seams between parts, and a line for the current moment.</summary>
internal sealed class TimelineBar : FrameworkElement
{
    private const double HandleWidth = 14, SeamReach = 6, LabelHeight = 18;
    private const int PictureCount = 12;
    private static readonly Brush Cut = Frozen(new SolidColorBrush(Color.FromArgb(175, 0, 0, 0)));
    private static readonly Brush Hatch = CreateHatch();

    private readonly BitmapSource?[] _pictures = new BitmapSource?[PictureCount];
    private RecordingTimeline _timeline;
    private Grab _grab;
    private int _grabbedSeam;
    private double _grabOffset;
    private int _drags;

    private enum Grab { None, Start, End, Seam, Position }

    public TimelineBar(RecordingTimeline timeline)
    {
        LocalizationService.SetIsLeftToRight(this, true);
        _timeline = timeline;
        Focusable = true;
        FocusVisualStyle = null;
        ClipToBounds = false;
    }

    public RecordingTimeline Timeline
    {
        get => _timeline;
        set
        {
            _timeline = value;
            SelectedPart = Math.Min(SelectedPart, value.Parts.Count - 1);
            InvalidateVisual();
        }
    }

    public TimeSpan Position { get; private set; }

    /// <summary>The part that Remove and Speed are about.</summary>
    public int SelectedPart { get; private set; }

    /// <summary>The user moved to another moment.</summary>
    public event Action<TimeSpan>? PositionChanged;

    /// <summary>The user is dragging a handle. The name groups what belongs to one drag.</summary>
    public event Action<RecordingTimeline, string>? Changing;
    public event Action? PartSelected;

    public static string Format(TimeSpan time) => time.TotalHours >= 1
        ? time.ToString(@"h\:mm\:ss", CultureInfo.InvariantCulture)
        : time.ToString(@"m\:ss\.f", CultureInfo.InvariantCulture);

    public void MoveTo(TimeSpan time)
    {
        Position = Clamp(time, TimeSpan.Zero, _timeline.Duration);
        InvalidateVisual();
    }

    public void SelectPart(int index)
    {
        SelectedPart = index;
        InvalidateVisual();
        PartSelected?.Invoke();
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
    private double XOf(TimeSpan time) => HandleWidth + time / _timeline.Duration * StripWidth;
    private TimeSpan TimeAt(double x) => Clamp(_timeline.Duration * ((x - HandleWidth) / StripWidth), TimeSpan.Zero, _timeline.Duration);

    protected override void OnRender(DrawingContext drawing)
    {
        double height = Math.Max(1, ActualHeight - LabelHeight);
        drawing.DrawRectangle(Brushes.Transparent, null, new Rect(0, 0, ActualWidth, ActualHeight));
        var strip = new Rect(HandleWidth, 0, StripWidth, height);
        drawing.DrawRectangle(TryFindResource("ControlFillColorDefaultBrush") as Brush ?? Brushes.Gray, null, strip);

        double start = XOf(_timeline.Start), end = XOf(_timeline.End);
        drawing.PushClip(new RectangleGeometry(strip));
        DrawPictures(drawing, strip, height);
        drawing.DrawRectangle(Cut, null, new Rect(strip.X, 0, Math.Max(0, start - strip.X), height));
        drawing.DrawRectangle(Cut, null, new Rect(end, 0, Math.Max(0, strip.Right - end), height));
        drawing.Pop();

        var accent = TryFindResource("AccentFillColorDefaultBrush") as Brush ?? Brushes.DodgerBlue;
        var onAccent = TryFindResource("TextOnAccentFillColorPrimaryBrush") as Brush ?? Brushes.White;
        var frame = new Pen(accent, 3);
        drawing.DrawLine(frame, new Point(start - 1, 1.5), new Point(end + 1, 1.5));
        drawing.DrawLine(frame, new Point(start - 1, height - 1.5), new Point(end + 1, height - 1.5));
        DrawParts(drawing, height, start, end, accent, onAccent);
        DrawHandle(drawing, new Rect(start - HandleWidth, 0, HandleWidth, height), accent, onAccent, left: true);
        DrawHandle(drawing, new Rect(end, 0, HandleWidth, height), accent, onAccent, left: false);

        double now = XOf(Position);
        drawing.DrawRoundedRectangle(Brushes.White, new Pen(Brushes.Black, 1), new Rect(now - 2, -4, 4, height + 8), 2, 2);
        DrawLabel(drawing, Format(_timeline.Start), start - HandleWidth, height + 3, alignRight: false);
        DrawLabel(drawing, Format(_timeline.End), end + HandleWidth, height + 3, alignRight: true);
    }

    private void DrawPictures(DrawingContext drawing, Rect strip, double height)
    {
        double slotWidth = StripWidth / PictureCount;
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
    }

    private void DrawParts(DrawingContext drawing, double height, double start, double end, Brush accent, Brush onAccent)
    {
        for (int i = 0; i < _timeline.Parts.Count; i++)
        {
            var part = _timeline.Parts[i];
            double left = Math.Max(start, XOf(part.From)), right = Math.Min(end, XOf(part.To));
            if (right - left < 1)
                continue;

            var area = new Rect(left, 0, right - left, height);
            if (part.Removed)
            {
                drawing.DrawRectangle(Cut, null, area);
                drawing.DrawRectangle(Hatch, null, area);
            }
            else if (part.Speed != 1)
            {
                var text = Text($"{part.Speed.ToString("0.##", CultureInfo.CurrentCulture)}×", onAccent, bold: true);
                var badge = new Rect(area.X + (area.Width - text.Width) / 2 - 7, (height - text.Height) / 2 - 2, text.Width + 14, text.Height + 4);
                if (badge.Width <= area.Width)
                {
                    drawing.DrawRoundedRectangle(accent, null, badge, badge.Height / 2, badge.Height / 2);
                    drawing.DrawText(text, new Point(badge.X + 7, badge.Y + 2));
                }
            }

            if (_timeline.Parts.Count > 1 && i == SelectedPart)
                drawing.DrawRectangle(null, new Pen(Brushes.White, 2), Rect.Inflate(area, -Math.Min(4, area.Width / 2), -4));
        }

        for (int i = 0; i < _timeline.Parts.Count - 1; i++)
        {
            double x = XOf(_timeline.Parts[i].To);
            if (x <= start || x >= end)
                continue;
            drawing.DrawRectangle(Brushes.Black, null, new Rect(x - 2.5, 0, 5, height));
            drawing.DrawRectangle(accent, null, new Rect(x - 1.5, 0, 3, height));
        }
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

    private FormattedText Text(string text, Brush brush, bool bold = false) => new(text, CultureInfo.CurrentUICulture, System.Windows.FlowDirection.LeftToRight,
        new Typeface(UiChrome.UiFontFamily, FontStyles.Normal, bold ? FontWeights.SemiBold : FontWeights.Normal, FontStretches.Normal), 12, brush, VisualTreeHelper.GetDpi(this).PixelsPerDip);

    private void DrawLabel(DrawingContext drawing, string text, double x, double y, bool alignRight)
    {
        var label = Text(text, TryFindResource("TextFillColorSecondaryBrush") as Brush ?? Brushes.Gray);
        drawing.DrawText(label, new Point(alignRight ? x - label.Width : x, y));
    }

    private (Grab Grab, int Seam) HitTest(double x)
    {
        double start = XOf(_timeline.Start), end = XOf(_timeline.End);
        if (x >= start - HandleWidth - 4 && x <= start + 2)
            return (Grab.Start, 0);
        if (x >= end - 2 && x <= end + HandleWidth + 4)
            return (Grab.End, 0);
        for (int i = 0; i < _timeline.Parts.Count - 1; i++)
        {
            if (Math.Abs(x - XOf(_timeline.Parts[i].To)) <= SeamReach)
                return (Grab.Seam, i);
        }

        return (Grab.Position, 0);
    }

    protected override void OnMouseLeftButtonDown(MouseButtonEventArgs e)
    {
        Focus();
        _drags++;
        double x = e.GetPosition(this).X;
        (_grab, _grabbedSeam) = HitTest(x);
        _grabOffset = _grab switch
        {
            Grab.Start => x - XOf(_timeline.Start),
            Grab.End => x - XOf(_timeline.End),
            Grab.Seam => x - XOf(_timeline.Parts[_grabbedSeam].To),
            _ => 0,
        };
        CaptureMouse();
        if (_grab == Grab.Position)
            SelectPart(_timeline.IndexAt(TimeAt(x)));
        // Taking hold of a handle is not a change yet.
        if (_grab == Grab.Position)
            Drag(x);
        e.Handled = true;
    }

    protected override void OnMouseMove(MouseEventArgs e)
    {
        double x = e.GetPosition(this).X;
        if (_grab != Grab.None)
            Drag(x);
        else
            Cursor = HitTest(x).Grab == Grab.Position ? Cursors.Hand : Cursors.SizeWE;
    }

    private void Drag(double x)
    {
        var time = TimeAt(x - _grabOffset);
        var next = _grab switch
        {
            Grab.Start => _timeline.WithStart(time),
            Grab.End => _timeline.WithEnd(time),
            Grab.Seam => _timeline.MoveSeam(_grabbedSeam, time),
            _ => _timeline,
        };
        if (!ReferenceEquals(next, _timeline))
            Changing?.Invoke(next, $"{_drags}");

        // The picture follows whatever is being dragged, so you see where the cut is.
        MoveTo(_grab switch { Grab.Start => _timeline.Start, Grab.End => _timeline.End, Grab.Seam => _timeline.Parts[_grabbedSeam].To, _ => time });
        PositionChanged?.Invoke(Position);
    }

    protected override void OnMouseLeftButtonUp(MouseButtonEventArgs e) => ReleaseMouseCapture();

    protected override void OnLostMouseCapture(MouseEventArgs e) => _grab = Grab.None;

    private static Brush CreateHatch()
    {
        var line = new GeometryDrawing(null, new Pen(new SolidColorBrush(Color.FromArgb(90, 255, 255, 255)), 1.5), new LineGeometry(new Point(0, 8), new Point(8, 0)));
        return Frozen(new DrawingBrush(line) { TileMode = TileMode.Tile, Viewport = new Rect(0, 0, 8, 8), ViewportUnits = BrushMappingMode.Absolute, Viewbox = new Rect(0, 0, 8, 8), ViewboxUnits = BrushMappingMode.Absolute });
    }

    private static Brush Frozen(Brush brush)
    {
        brush.Freeze();
        return brush;
    }

    private static TimeSpan Clamp(TimeSpan value, TimeSpan min, TimeSpan max) => value < min ? min : value > max ? max : value;
}
