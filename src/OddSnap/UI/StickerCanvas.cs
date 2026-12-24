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

/// <summary>
/// The sticker on a checkerboard, with a faint view of everything that was cut away, and a brush to paint parts of it
/// back or away. Scroll to zoom, drag with the middle button or Space to move around.
/// </summary>
internal sealed class StickerCanvas : FrameworkElement
{
    private const double MaxZoom = 12;
    private const int MaxRemembered = 60;

    private readonly StickerDocument _sticker;
    private readonly WriteableBitmap _subject;
    private readonly BitmapSource? _picture;
    private readonly Brush _checkerboard = CreateCheckerboard();
    private readonly List<byte[]> _past = new(), _future = new();
    private BitmapSource? _finished;
    private double _zoom = 1;
    private Vector _offset;
    private Point _mouse, _last, _panFrom;
    private bool _painting, _panning, _spaceDown, _hover, _opposite;

    public StickerCanvas(StickerDocument sticker)
    {
        LocalizationService.SetIsLeftToRight(this, true);
        _sticker = sticker;
        _subject = new WriteableBitmap(sticker.Width, sticker.Height, 96, 96, PixelFormats.Pbgra32, null);
        if (sticker.HasSource)
        {
            _picture = BitmapSource.Create(sticker.Width, sticker.Height, 96, 96, PixelFormats.Bgr32, null, sticker.Source, sticker.Width * 4);
            _picture.Freeze();
        }

        Focusable = true;
        FocusVisualStyle = null;
        ClipToBounds = true;
        RenderOptions.SetBitmapScalingMode(this, BitmapScalingMode.HighQuality);
        RefreshSubject();
        RefreshFinished();
    }

    /// <summary>Painting brings parts back instead of erasing them. The right button does the other one.</summary>
    public bool BringsBack { get; set; }

    private double _brushSize = 40;

    /// <summary>Across, in pixels on the screen, so zooming in makes the brush finer.</summary>
    public double BrushSize
    {
        get => _brushSize;
        set
        {
            _brushSize = value;
            InvalidateVisual();
        }
    }

    public bool CanUndo => _past.Count > 0;
    public bool CanRedo => _future.Count > 0;

    /// <summary>Something was painted, undone or redone.</summary>
    public event Action? Changed;

    public event Action<double>? BrushSizeWanted;

    public void Undo() => Travel(_past, _future);

    public void Redo() => Travel(_future, _past);

    private void Travel(List<byte[]> from, List<byte[]> to)
    {
        if (from.Count == 0 || _painting)
            return;

        to.Add(_sticker.CopyMask());
        _sticker.RestoreMask(from[^1]);
        from.RemoveAt(from.Count - 1);
        RefreshSubject();
        RefreshFinished();
        Changed?.Invoke();
    }

    /// <summary>Call when the outline or shadow was switched.</summary>
    public void RefreshFinished()
    {
        _finished = null;
        if (_sticker.Outline || _sticker.Shadow)
        {
            using var rendered = _sticker.Render();
            _finished = BitmapPerf.ToBitmapSource(rendered);
        }

        InvalidateVisual();
    }

    private void RefreshSubject() => Refresh(new System.Drawing.Rectangle(0, 0, _sticker.Width, _sticker.Height));

    private void Refresh(System.Drawing.Rectangle area)
    {
        if (area.Width < 1 || area.Height < 1)
            return;
        _subject.WritePixels(new Int32Rect(area.X, area.Y, area.Width, area.Height), _sticker.ReadResult(area, premultiplied: true), area.Width * 4, 0);
    }

    private double Scale => FitScale * _zoom;

    private double FitScale => Math.Min(4, Math.Max(0.001, Math.Min((ActualWidth - 48) / _sticker.Width, (ActualHeight - 48) / _sticker.Height)));

    private Rect PictureRect
    {
        get
        {
            double width = _sticker.Width * Scale, height = _sticker.Height * Scale;
            return new Rect((ActualWidth - width) / 2 + _offset.X, (ActualHeight - height) / 2 + _offset.Y, width, height);
        }
    }

    private System.Drawing.PointF ToPixels(Point p)
    {
        var picture = PictureRect;
        return new System.Drawing.PointF((float)((p.X - picture.X) / Scale), (float)((p.Y - picture.Y) / Scale));
    }

    protected override void OnRender(DrawingContext drawing)
    {
        drawing.DrawRectangle(_checkerboard, null, new Rect(RenderSize));
        var picture = PictureRect;
        if (_picture is not null)
        {
            drawing.PushOpacity(0.22);
            drawing.DrawImage(_picture, picture);
            drawing.Pop();
        }

        // The outline and shadow follow once the brush is lifted: they take longer than a frame.
        if (_finished is { } finished && !_painting)
        {
            double around = (finished.PixelWidth - _sticker.Width) / 2d * Scale;
            drawing.DrawImage(finished, Rect.Inflate(picture, around, around));
        }
        else
        {
            drawing.DrawImage(_subject, picture);
        }

        drawing.DrawRectangle(null, new Pen(new SolidColorBrush(Color.FromArgb(70, 128, 128, 128)), 1), picture);
        if (!_hover || _panning || _spaceDown)
            return;

        // Dark and light, so it shows on anything. Green brings back, red erases.
        bool bringsBack = BringsBack != _opposite;
        var fill = new SolidColorBrush(bringsBack ? Color.FromArgb(60, 60, 200, 90) : Color.FromArgb(60, 235, 70, 60));
        drawing.DrawEllipse(fill, new Pen(Brushes.Black, 3), _mouse, BrushSize / 2, BrushSize / 2);
        drawing.DrawEllipse(null, new Pen(Brushes.White, 1.5), _mouse, BrushSize / 2, BrushSize / 2);
    }

    protected override void OnMouseDown(MouseButtonEventArgs e)
    {
        Focus();
        _mouse = e.GetPosition(this);
        if (e.ChangedButton == MouseButton.Middle || _spaceDown && e.ChangedButton == MouseButton.Left)
        {
            _panning = CaptureMouse();
            _panFrom = _mouse;
        }
        else if (!_painting && e.ChangedButton is MouseButton.Left or MouseButton.Right)
        {
            BeginStroke(_mouse, opposite: e.ChangedButton == MouseButton.Right);
            CaptureMouse();
        }

        e.Handled = true;
    }

    protected override void OnMouseMove(MouseEventArgs e)
    {
        _hover = true;
        MoveTo(e.GetPosition(this));
    }

    protected override void OnMouseUp(MouseButtonEventArgs e)
    {
        ReleaseMouseCapture();
        e.Handled = true;
    }

    protected override void OnLostMouseCapture(MouseEventArgs e)
    {
        _panning = false;
        EndStroke();
    }

    protected override void OnMouseLeave(MouseEventArgs e)
    {
        _hover = false;
        InvalidateVisual();
    }

    internal void BeginStroke(Point at, bool opposite)
    {
        _past.Add(_sticker.CopyMask());
        if (_past.Count > MaxRemembered)
            _past.RemoveAt(0);
        _future.Clear();
        _painting = true;
        _opposite = opposite;
        _last = at;
        Paint(at);
    }

    internal void MoveTo(Point at)
    {
        _mouse = at;
        if (_panning)
        {
            _offset += at - _panFrom;
            _panFrom = at;
        }
        else if (_painting)
        {
            Paint(at);
        }

        InvalidateVisual();
    }

    internal void EndStroke()
    {
        if (!_painting)
            return;

        _painting = _opposite = false;
        RefreshFinished();
        Changed?.Invoke();
    }

    private void Paint(Point at)
    {
        Refresh(_sticker.Stroke(ToPixels(_last), ToPixels(at), (float)(BrushSize / 2 / Scale), BringsBack != _opposite));
        _last = at;
        InvalidateVisual();
    }

    protected override void OnMouseWheel(MouseWheelEventArgs e)
    {
        if (Keyboard.Modifiers.HasFlag(ModifierKeys.Control))
            BrushSizeWanted?.Invoke(BrushSize * (e.Delta > 0 ? 1.15 : 1 / 1.15));
        else
            ZoomAround(e.Delta > 0 ? 1.2 : 1 / 1.2, e.GetPosition(this));
        e.Handled = true;
    }

    internal void ZoomAround(double factor, Point at)
    {
        double before = Scale;
        var picture = PictureRect;
        _zoom = Math.Clamp(_zoom * factor, 1, MaxZoom);
        double change = Scale / before;
        // What is under the mouse stays there.
        var center = new Point(picture.X + picture.Width / 2, picture.Y + picture.Height / 2);
        _offset = _zoom <= 1.001 ? default : _offset + (at - center) * (1 - change);
        InvalidateVisual();
    }

    public void Fit()
    {
        _zoom = 1;
        _offset = default;
        InvalidateVisual();
    }

    /// <summary>Space turns the brush into a hand.</summary>
    public void SetSpace(bool down)
    {
        if (_spaceDown == down)
            return;
        _spaceDown = down;
        Cursor = down ? Cursors.SizeAll : Cursors.None;
        InvalidateVisual();
    }

    protected override void OnMouseEnter(MouseEventArgs e) => Cursor = _spaceDown ? Cursors.SizeAll : Cursors.None;

    private static Brush CreateCheckerboard()
    {
        var (back, squares) = Theme.IsDark ? (Color.FromRgb(38, 38, 38), Color.FromRgb(50, 50, 50)) : (Color.FromRgb(250, 250, 250), Color.FromRgb(230, 230, 230));
        var group = new DrawingGroup();
        group.Children.Add(new GeometryDrawing(new SolidColorBrush(back), null, new RectangleGeometry(new Rect(0, 0, 20, 20))));
        group.Children.Add(new GeometryDrawing(new SolidColorBrush(squares), null, new GeometryGroup { Children = { new RectangleGeometry(new Rect(0, 0, 10, 10)), new RectangleGeometry(new Rect(10, 10, 10, 10)) } }));
        var brush = new DrawingBrush(group) { TileMode = TileMode.Tile, Viewport = new Rect(0, 0, 20, 20), ViewportUnits = BrushMappingMode.Absolute };
        brush.Freeze();
        return brush;
    }
}
