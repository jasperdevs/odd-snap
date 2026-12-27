using System.Drawing;
using System.Drawing.Imaging;
using System.Reflection;
using System.Windows.Forms;
using OddSnap.Capture;
using OddSnap.Models;
using Xunit;
using Theme = OddSnap.Presentation.Theme;

namespace OddSnap.Tests;

/// <summary>
/// Zoomed in, the editor keeps a copy of the finished picture and repaints only what changed. What is on the window has to be
/// what painting all of it again would give. No window here is ever visible.
/// </summary>
[Collection(nameof(LargeCaptureTests))] // alone: it changes between light and dark, and other tests set that too
public sealed class ZoomedEditorTests
{
    private const BindingFlags Any = BindingFlags.Instance | BindingFlags.NonPublic;

    private static readonly CaptureMode[] Tools =
    [
        CaptureMode.Arrow, CaptureMode.Line, CaptureMode.RectShape, CaptureMode.CircleShape, CaptureMode.Draw, CaptureMode.CurvedArrow, CaptureMode.Highlight,
        CaptureMode.Blur, CaptureMode.Blackout, CaptureMode.Spotlight, CaptureMode.Eraser, CaptureMode.Magnifier, CaptureMode.StepNumber, CaptureMode.Ruler,
    ];

    [Theory]
    [InlineData(1, false)]
    [InlineData(2, false)]
    [InlineData(3, true)]
    [InlineData(4, true)]
    public void WhatIsShownIsWhatAFullRepaintGives(int seed, bool seeThrough) => OnCaptureThread(() =>
    {
        bool dark = Theme.IsDark;
        using var editor = new ShownEditor(new Size(500, 320), seeThrough);
        var random = new Random(seed);
        try
        {
            editor.Form.ZoomEditor(1.6f);
            editor.Check("zoomed in");
            for (int i = 0; i < 25; i++)
            {
                switch (random.Next(10))
                {
                    case 0:
                        editor.Form.ZoomEditor(random.Next(2) == 0 ? 1.25f : 0.8f, editor.Somewhere(random));
                        break;
                    case 1:
                        editor.Drag(random, MouseButtons.Middle, "moving around");
                        break;
                    case 2:
                        editor.Call("Undo");
                        editor.Check("undo");
                        editor.Call("Undo");
                        editor.Check("undo again");
                        editor.Call("Redo");
                        break;
                    case 3:
                        editor.Form.ClientSize = new Size(random.Next(500, 900), random.Next(400, 650));
                        break;
                    case 4:
                        SetDark(!Theme.IsDark);
                        editor.Form.Invalidate();
                        break;
                    case 5 when editor.Drawings.Count > 0:
                        editor.Call("SetMode", CaptureMode.Select, null);
                        editor.Call("Pick", random.Next(editor.Drawings.Count));
                        editor.Form.Invalidate();
                        editor.DragSelected(random);
                        break;
                    case 6:
                        editor.Call("SetMode", CaptureMode.Rectangle, null);
                        editor.Drag(random, MouseButtons.Left, "crop");
                        break;
                    default:
                        var tool = Tools[random.Next(Tools.Length)];
                        editor.Call("SetMode", tool, null);
                        editor.Check($"{tool} chosen");
                        editor.Drag(random, MouseButtons.Left, tool.ToString());
                        break;
                }

                editor.Check($"step {i}");
            }
        }
        finally
        {
            SetDark(dark);
        }
    });

    [Fact]
    public void DrawingDoesNotScaleThePictureAgain() => OnCaptureThread(() =>
    {
        using var editor = new ShownEditor(new Size(500, 320), seeThrough: false);
        editor.Form.ZoomEditor(1.6f);
        editor.Paint();
        editor.Mouse("OnMouseDown", MouseButtons.Left, new Point(400, 300));
        editor.Mouse("OnMouseMove", MouseButtons.Left, new Point(410, 310));
        editor.Paint();
        var kept = editor.Get("_zoomedPictureOf");
        Assert.NotNull(kept);
        for (int i = 0; i < 20; i++)
        {
            editor.Mouse("OnMouseMove", MouseButtons.Left, new Point(410 + i, 310 + i));
            Assert.InRange(editor.Dirty.Width, 1, editor.Form.ClientSize.Width / 2);
            Assert.InRange(editor.Dirty.Height, 1, editor.Form.ClientSize.Height / 2);
            editor.Paint();
            Assert.Same(kept, editor.Get("_zoomedPictureOf")); // a new one is made with every picture
        }

        // Not zoomed in, that picture is only memory.
        editor.Mouse("OnMouseUp", MouseButtons.Left, new Point(440, 340));
        editor.Form.FitEditor();
        editor.Paint();
        Assert.Null(editor.Get("_zoomedPictureOf"));
    });

    private static void SetDark(bool dark) => typeof(Theme).GetProperty(nameof(Theme.IsDark))!.GetSetMethod(true)!.Invoke(null, [dark]);

    private static void OnCaptureThread(Action test)
    {
        Exception? failure = null;
        _ = System.IO.Packaging.PackUriHelper.UriSchemePack; // the editor's icon is inside the app
        var thread = new Thread(() =>
        {
            try { test(); }
            catch (Exception ex) { failure = ex; }
        });
        thread.SetApartmentState(ApartmentState.STA);
        thread.Start();
        thread.Join();
        if (failure is not null)
            throw new InvalidOperationException(failure.Message, failure);
    }

    /// <summary>An editor with what its window would show: only what it asks to be painted is.</summary>
    private sealed class ShownEditor : IDisposable
    {
        private GdiScreenReader _window, _whole;
        private Size _size;

        public ShownEditor(Size picture, bool seeThrough)
        {
            var image = new Bitmap(picture.Width, picture.Height, PixelFormat.Format32bppArgb);
            using (var g = Graphics.FromImage(image))
            {
                g.Clear(seeThrough ? Color.Transparent : Color.SteelBlue);
                for (int i = 0; i < 40; i++)
                {
                    using var brush = new SolidBrush(Color.FromArgb(seeThrough ? 90 : 255, i * 6, 255 - i * 5, 120));
                    g.FillEllipse(brush, i * 97 % picture.Width, i * 61 % picture.Height, 60, 35);
                }
            }

            Form = RegionOverlayForm.CreateEditor(image, new Rectangle(0, 0, 1000, 720));
            _ = Form.Handle; // never shown
            Form.Invalidated += (_, e) => Dirty = Dirty.IsEmpty ? e.InvalidRect : Rectangle.Union(Dirty, e.InvalidRect);
            Set("_lastCursorPos", new Point(300, 300)); // not where the real one is
            _size = Form.ClientSize;
            _window = new GdiScreenReader(_size);
            _whole = new GdiScreenReader(_size);
            Dirty = new Rectangle(Point.Empty, _size);
            Paint();
        }

        public RegionOverlayForm Form { get; }
        public Rectangle Dirty { get; private set; }
        public List<Annotation> Drawings => (List<Annotation>)Get("_drawings")!;

        public object? Get(string field) => typeof(RegionOverlayForm).GetField(field, Any)!.GetValue(Form);
        private void Set(string field, object? value) => typeof(RegionOverlayForm).GetField(field, Any)!.SetValue(Form, value);

        public object? Call(string method, params object?[] arguments) =>
            typeof(RegionOverlayForm).GetMethods(Any).Single(m => m.Name == method && m.GetParameters().Length == arguments.Length).Invoke(Form, arguments);

        public void Mouse(string method, MouseButtons button, Point at) => Call(method, new MouseEventArgs(button, 1, at.X, at.Y, 0));

        public Point Somewhere(Random random) => new(random.Next(150, _size.Width - 150), random.Next(150, _size.Height - 120));

        public void Drag(Random random, MouseButtons button, string what)
        {
            var at = Somewhere(random);
            Mouse("OnMouseMove", MouseButtons.None, at);
            Mouse("OnMouseDown", button, at);
            Move(random, button, at, what);
        }

        public void DragSelected(Random random)
        {
            var drawing = Drawings[(int)Get("_selectedAnnotationIndex")!];
            var handles = (PointF[])Call("GetHandles", drawing)!;
            var area = (Rectangle)Call("GetAnnotationBounds", drawing)!;
            var from = random.Next(2) == 0 ? handles[random.Next(handles.Length)] : new PointF(area.X + area.Width / 2f, area.Y + area.Height / 2f);
            var at = Point.Round(((RectangleF)Call("ToView", new RectangleF(from, SizeF.Empty))!).Location);
            Mouse("OnMouseDown", MouseButtons.Left, at);
            Move(random, MouseButtons.Left, at, $"changing a {drawing.GetType().Name}");
        }

        private void Move(Random random, MouseButtons button, Point at, string what)
        {
            for (int i = 0; i < 4; i++)
            {
                at.Offset(random.Next(-60, 61), random.Next(-60, 61));
                Mouse("OnMouseMove", button, at);
                Call("FlushPendingSelectionDragMove");
                Check($"{what}, move {i}");
            }

            Mouse("OnMouseUp", button, at);
            Check($"{what}, let go");
        }

        public void Paint()
        {
            if (Form.ClientSize != _size)
            {
                _size = Form.ClientSize;
                _window.Dispose();
                _whole.Dispose();
                _window = new GdiScreenReader(_size);
                _whole = new GdiScreenReader(_size);
                Dirty = new Rectangle(Point.Empty, _size);
            }

            var area = Rectangle.Intersect(Dirty, new Rectangle(Point.Empty, _size));
            Dirty = Rectangle.Empty;
            if (area is { Width: > 0, Height: > 0 })
                PaintOn(_window, area);
        }

        public void Check(string what)
        {
            Paint();
            // Without this, it paints as if the view was never seen before: everything, straight onto the window.
            var painted = Get("_paintedView");
            Set("_paintedView", null);
            PaintOn(_whole, new Rectangle(Point.Empty, _size));
            Set("_paintedView", painted);
            Assert.True(Pixels(_window).AsSpan().SequenceEqual(Pixels(_whole)), $"Not the same after: {what}");
        }

        private void PaintOn(GdiScreenReader target, Rectangle area)
        {
            using var g = Graphics.FromHdc(target.Dc);
            g.SetClip(area);
            using var e = new PaintEventArgs(g, area);
            Call("OnPaint", e);
        }

        private int[] Pixels(GdiScreenReader source)
        {
            using var bitmap = new Bitmap(_size.Width, _size.Height, PixelFormat.Format32bppArgb);
            source.CopyTo(bitmap);
            var data = bitmap.LockBits(new Rectangle(Point.Empty, _size), ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
            var pixels = new int[_size.Width * _size.Height];
            System.Runtime.InteropServices.Marshal.Copy(data.Scan0, pixels, 0, pixels.Length);
            bitmap.UnlockBits(data);
            return pixels;
        }

        public void Dispose()
        {
            Form.Dispose();
            _window.Dispose();
            _whole.Dispose();
        }
    }
}
