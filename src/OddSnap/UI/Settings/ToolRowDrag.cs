using System.Windows;
using System.Windows.Controls;
using System.Windows.Documents;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Media.Imaging;
using ButtonBase = System.Windows.Controls.Primitives.ButtonBase;
using LayoutInformation = System.Windows.Controls.Primitives.LayoutInformation;
using MouseEventArgs = System.Windows.Input.MouseEventArgs;
using Panel = System.Windows.Controls.Panel;
using Point = System.Windows.Point;
using Size = System.Windows.Size;
using TextBoxBase = System.Windows.Controls.Primitives.TextBoxBase;

namespace OddSnap.UI;

/// <summary>
/// Reorders rows by dragging. The row is lifted and stays under the pointer, the others slide aside to
/// show where it will land, and it settles into that gap when let go. Escape puts everything back.
/// </summary>
internal sealed class ToolRowDrag
{
    private const double ScrollEdge = 56, MaxScrollPerSecond = 900;
    private static readonly TimeSpan SlideTime = TimeSpan.FromMilliseconds(180);

    private readonly ScrollViewer _viewer;
    private readonly Panel[] _lists;
    private readonly Action<FrameworkElement> _dropped;
    private readonly Action _cancelled;

    private FrameworkElement? _pressedRow;
    private Point _pressedAt;
    private FrameworkElement? _row;
    private RowGhost? _ghost;
    private Point _grabOffset;
    private TimeSpan _lastFrame;
    private bool _moved, _landing;

    /// <param name="dropped">Called with the row once it is in its new place.</param>
    /// <param name="cancelled">Called when the drag ends without a change and the rows must be put back.</param>
    public ToolRowDrag(ScrollViewer viewer, Panel[] lists, Action<FrameworkElement> dropped, Action cancelled)
    {
        _viewer = viewer;
        _lists = lists;
        _dropped = dropped;
        _cancelled = cancelled;
        foreach (var list in lists)
        {
            list.PreviewMouseLeftButtonDown += List_PreviewMouseLeftButtonDown;
            list.PreviewMouseMove += List_PreviewMouseMove;
        }
    }

    private void List_PreviewMouseLeftButtonDown(object sender, MouseButtonEventArgs e)
    {
        _pressedRow = null;
        if (_row is not null || _landing)
            return;

        // Buttons, switches and shortcut boxes keep their own clicks.
        for (var element = e.OriginalSource as DependencyObject; element is not null and not ScrollViewer; element = VisualTreeHelper.GetParent(element))
        {
            if (element is ButtonBase or TextBoxBase)
                return;
            if (element is FrameworkElement row && ReferenceEquals(VisualTreeHelper.GetParent(row), sender))
            {
                _pressedRow = row;
                _pressedAt = e.GetPosition(_viewer);
                return;
            }
        }
    }

    private void List_PreviewMouseMove(object sender, MouseEventArgs e)
    {
        if (_pressedRow is not { } row || _row is not null)
            return;
        if (e.LeftButton != MouseButtonState.Pressed)
        {
            _pressedRow = null;
            return;
        }

        var position = e.GetPosition(_viewer);
        if (Math.Abs(position.X - _pressedAt.X) >= SystemParameters.MinimumHorizontalDragDistance ||
            Math.Abs(position.Y - _pressedAt.Y) >= SystemParameters.MinimumVerticalDragDistance)
        {
            _pressedRow = null;
            if (_viewer.CaptureMouse())
                Lift(row);
        }
    }

    private void Lift(FrameworkElement row)
    {
        _row = row;
        _moved = false;
        var corner = row.TranslatePoint(new Point(), _viewer);
        _grabOffset = new Point(_pressedAt.X - corner.X, _pressedAt.Y - corner.Y);
        _ghost = new RowGhost(_viewer, row, corner);
        AdornerLayer.GetAdornerLayer(_viewer)!.Add(_ghost);
        row.Opacity = 0; // keeps its space, which is the gap the row will land in

        _viewer.Cursor = System.Windows.Input.Cursors.SizeAll;
        _viewer.ForceCursor = true;
        _viewer.PreviewMouseLeftButtonUp += Viewer_PreviewMouseLeftButtonUp;
        _viewer.LostMouseCapture += Viewer_LostMouseCapture;
        Keyboard.AddPreviewKeyDownHandler(Window.GetWindow(_viewer), Window_PreviewKeyDown);
        _lastFrame = TimeSpan.Zero;
        CompositionTarget.Rendering += Frame;
    }

    private void Frame(object? sender, EventArgs e)
    {
        if (_row is null || _ghost is null)
            return;

        var now = ((RenderingEventArgs)e).RenderingTime;
        double seconds = _lastFrame == TimeSpan.Zero ? 0 : Math.Min((now - _lastFrame).TotalSeconds, 0.1);
        _lastFrame = now;

        var pointer = Mouse.GetPosition(_viewer);
        double speed = GetScrollSpeed(pointer.Y, _viewer.ActualHeight);
        if (speed != 0)
            _viewer.ScrollToVerticalOffset(_viewer.VerticalOffset + speed * seconds);

        Follow(pointer);
    }

    /// <summary>Puts the lifted row at the pointer and opens the gap nearest to it.</summary>
    internal void Follow(Point pointer)
    {
        if (_row is null || _ghost is null)
            return;

        _ghost.MoveTo(new Point(pointer.X - _grabOffset.X, pointer.Y - _grabOffset.Y));
        double center = pointer.Y - _grabOffset.Y + _row.ActualHeight / 2;

        var list = _lists.MinBy(candidate =>
        {
            double top = candidate.TranslatePoint(new Point(), _viewer).Y;
            return Math.Max(0, Math.Max(top - center, center - (top + candidate.ActualHeight)));
        })!;
        double listTop = list.TranslatePoint(new Point(), _viewer).Y;
        int index = GetInsertIndex(
            list.Children.OfType<FrameworkElement>().Where(row => !ReferenceEquals(row, _row)).Select(LayoutInformation.GetLayoutSlot),
            center - listTop);

        if (!ReferenceEquals(_row.Parent, list) || list.Children.IndexOf(_row) != index)
            MoveRow(list, index);
    }

    /// <summary>The place among the other rows for a row whose middle is at <paramref name="center"/>.</summary>
    internal static int GetInsertIndex(IEnumerable<Rect> otherRows, double center)
        => otherRows.Count(slot => slot.Top + slot.Height / 2 < center);

    /// <summary>Faster the closer the pointer is to the edge, and zero away from it.</summary>
    internal static double GetScrollSpeed(double y, double height)
    {
        if (y < ScrollEdge)
            return -MaxScrollPerSecond * Math.Min(1, (ScrollEdge - y) / ScrollEdge);
        return y > height - ScrollEdge ? MaxScrollPerSecond * Math.Min(1, (y - height + ScrollEdge) / ScrollEdge) : 0;
    }

    private void MoveRow(Panel list, int index)
    {
        // Remember where everything is, change the order, then let each piece slide from its old place.
        var content = (Panel)_viewer.Content;
        var pieces = _lists.SelectMany(rows => rows.Children.OfType<FrameworkElement>())
            .Concat(content.Children.OfType<FrameworkElement>())
            .Where(piece => !ReferenceEquals(piece, _row))
            .Select(piece => (Piece: piece, Top: LayoutInformation.GetLayoutSlot(piece).Top + GetSlide(piece)))
            .ToArray();

        ((Panel)_row!.Parent).Children.Remove(_row);
        list.Children.Insert(index, _row);
        _moved = true;
        foreach (var rows in _lists)
            UpdateDividers(rows);
        _viewer.UpdateLayout();

        foreach (var (piece, top) in pieces)
            Slide(piece, top - LayoutInformation.GetLayoutSlot(piece).Top);
    }

    private static void UpdateDividers(Panel list)
    {
        for (int i = 0; i < list.Children.Count; i++)
        {
            if (list.Children[i] is Border row)
                row.BorderThickness = new Thickness(0, i == 0 ? 0 : 1, 0, 0);
        }
    }

    private static double GetSlide(FrameworkElement piece) => piece.RenderTransform is TranslateTransform slide ? slide.Y : 0;

    private static void Slide(FrameworkElement piece, double from)
    {
        if (Math.Abs(from) < 0.5 || Motion.Disabled)
        {
            piece.RenderTransform = Transform.Identity;
            return;
        }

        var offset = new TranslateTransform(0, from);
        piece.RenderTransform = offset;
        offset.BeginAnimation(TranslateTransform.YProperty, CreateGlide(0));
    }

    private static DoubleAnimationUsingKeyFrames CreateGlide(double to)
    {
        var glide = new DoubleAnimationUsingKeyFrames();
        glide.KeyFrames.Add(new SplineDoubleKeyFrame(to, KeyTime.FromTimeSpan(SlideTime), PageTransition.FastOutSlowIn));
        PageTransition.UseScreenRefreshRate(glide);
        return glide;
    }

    private void Viewer_PreviewMouseLeftButtonUp(object sender, MouseButtonEventArgs e)
    {
        e.Handled = true;
        Finish(keep: true);
    }

    private void Viewer_LostMouseCapture(object sender, MouseEventArgs e) => Finish(keep: false);

    private void Window_PreviewKeyDown(object sender, System.Windows.Input.KeyEventArgs e)
    {
        if (e.Key == Key.Escape)
            Finish(keep: false);
        e.Handled = true; // nothing else should react to keys while a row is in the air
    }

    internal void Finish(bool keep)
    {
        if (_row is not { } row || _ghost is not { } ghost)
            return;

        _row = null;
        _ghost = null;
        CompositionTarget.Rendering -= Frame;
        _viewer.PreviewMouseLeftButtonUp -= Viewer_PreviewMouseLeftButtonUp;
        _viewer.LostMouseCapture -= Viewer_LostMouseCapture;
        if (Window.GetWindow(_viewer) is { } window)
            Keyboard.RemovePreviewKeyDownHandler(window, Window_PreviewKeyDown);
        _viewer.ReleaseMouseCapture();
        _viewer.ClearValue(FrameworkElement.CursorProperty);
        _viewer.ForceCursor = false;

        bool moved = _moved;
        _landing = true;
        void Land()
        {
            _landing = false;
            AdornerLayer.GetAdornerLayer(_viewer)?.Remove(ghost);
            row.Opacity = 1;
            if (!moved)
                return;
            if (keep)
                _dropped(row);
            else
                _cancelled();
        }

        if (!keep || Motion.Disabled)
            Land();
        else
            ghost.SettleAt(row.TranslatePoint(new Point(), _viewer), Land);
    }

    /// <summary>A picture of the row, raised above the page.</summary>
    private sealed class RowGhost : Adorner
    {
        private readonly Border _card;
        private readonly TranslateTransform _position;

        public RowGhost(UIElement viewer, FrameworkElement row, Point corner) : base(viewer)
        {
            IsHitTestVisible = false;
            _position = new TranslateTransform(corner.X, corner.Y);
            _card = new Border
            {
                Width = row.ActualWidth,
                Height = row.ActualHeight,
                CornerRadius = new CornerRadius(4),
                BorderThickness = Look.Outline,
                Child = new System.Windows.Controls.Image { Source = Picture(row), Stretch = Stretch.Fill, Margin = new Thickness(-1) },
                RenderTransform = _position,
            };
            _card.SetResourceReference(Border.BackgroundProperty, "SolidBackgroundFillColorQuarternaryBrush");
            _card.SetResourceReference(Border.BorderBrushProperty, "ControlStrokeColorDefaultBrush");
            AddVisualChild(_card);
        }

        private static BitmapSource Picture(FrameworkElement row)
        {
            var screen = PresentationSource.FromVisual(row)?.CompositionTarget?.TransformToDevice.M11 ?? 1;
            var root = Window.GetWindow(row);
            double zoom = root is null ? 1 : row.TransformToAncestor(root).TransformBounds(new Rect(0, 0, 100, 1)).Width / 100;
            double scale = screen * zoom;
            // A brush sees the row where it sits in its list. Start one pixel down to leave out the divider line.
            var place = VisualTreeHelper.GetOffset(row);
            var area = new Rect(0, 1, row.ActualWidth, row.ActualHeight - 1);
            var drawing = new DrawingVisual();
            using (var context = drawing.RenderOpen())
            {
                // It also sees a row that is read from right to left the wrong way round, as it is before the window turns it.
                context.PushTransform(new ScaleTransform(row.FlowDirection == System.Windows.FlowDirection.RightToLeft ? -1 : 1, 1, row.ActualWidth / 2, 0));
                context.DrawRectangle(new VisualBrush(row) { Stretch = Stretch.None, ViewboxUnits = BrushMappingMode.Absolute, Viewbox = Rect.Offset(area, place) }, null, area);
                context.Pop();
            }

            var picture = new RenderTargetBitmap(
                (int)Math.Ceiling(row.ActualWidth * scale), (int)Math.Ceiling(row.ActualHeight * scale), 96 * scale, 96 * scale, PixelFormats.Pbgra32);
            picture.Render(drawing);
            picture.Freeze();
            return picture;
        }

        public void MoveTo(Point corner)
        {
            _position.X = Math.Round(corner.X); // whole pixels keep the text sharp
            _position.Y = Math.Round(corner.Y);
        }

        public void SettleAt(Point corner, Action landed)
        {
            _position.BeginAnimation(TranslateTransform.XProperty, CreateGlide(corner.X));
            var drop = CreateGlide(corner.Y);
            drop.Completed += (_, _) => landed();
            _position.BeginAnimation(TranslateTransform.YProperty, drop);
        }

        protected override int VisualChildrenCount => 1;
        protected override Visual GetVisualChild(int index) => _card;

        protected override Size MeasureOverride(Size constraint)
        {
            _card.Measure(new Size(double.PositiveInfinity, double.PositiveInfinity));
            return AdornedElement.RenderSize;
        }

        protected override Size ArrangeOverride(Size finalSize)
        {
            _card.Arrange(new Rect(_card.DesiredSize));
            return finalSize;
        }
    }
}
