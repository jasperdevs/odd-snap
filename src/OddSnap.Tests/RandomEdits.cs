using System.Drawing;
using System.Drawing.Imaging;
using System.Reflection;
using System.Runtime.InteropServices;
using OddSnap.Capture;
using OddSnap.Models;

namespace OddSnap.Tests;

/// <summary>Draws, changes, moves, deletes, undoes and redoes at random, the way the overlay does it for the mouse and the keyboard.</summary>
internal sealed class RandomEdits(RegionOverlayForm overlay, int seed)
{
    private const BindingFlags Hidden = BindingFlags.Instance | BindingFlags.Static | BindingFlags.NonPublic | BindingFlags.Public;
    private static readonly Color[] Colors = [Color.Red, Color.FromArgb(255, 220, 0), Color.White, Color.FromArgb(0, 136, 255)];
    private readonly Random _random = new(seed);
    private readonly Bitmap _sticker = Sticker();

    public List<Annotation> Drawings { get; } = (List<Annotation>)Field(overlay, "_drawings").GetValue(overlay)!;

    private static FieldInfo Field(object on, string name) => on.GetType().GetField(name, Hidden)!;

    public object? Call(string name, params object?[] with) =>
        typeof(RegionOverlayForm).GetMethods(Hidden).Single(method => method.Name == name && method.GetParameters().Length == with.Length).Invoke(overlay, with);

    public void Set(string name, object? value) => Field(overlay, name).SetValue(overlay, value);

    public bool IsMoving => (bool)Field(overlay, "_isSelectDragging").GetValue(overlay)!;

    private static Bitmap Sticker()
    {
        var picture = new Bitmap(90, 60, PixelFormat.Format32bppArgb);
        for (int y = 0; y < 60; y++)
            for (int x = 0; x < 90; x++)
                picture.SetPixel(x, y, Color.FromArgb(x < 60 ? 255 : 120, x * 2, y * 4, (x ^ y) & 255));
        return picture;
    }

    private Point Anywhere(int beyond = 60) => new(_random.Next(-beyond, overlay.Width + beyond), _random.Next(-beyond, overlay.Height + beyond));
    private Point Near(Point p, int reach) => new(p.X + _random.Next(-reach, reach), p.Y + _random.Next(-reach, reach));
    private Rectangle Area(int most = 260) => new(Anywhere(), new Size(_random.Next(3, most), _random.Next(3, most)));
    private Color AnyColor => Colors[_random.Next(Colors.Length)];
    private bool Maybe(int oneIn = 2) => _random.Next(oneIn) == 0;

    private List<Point> Points()
    {
        var points = new List<Point> { Anywhere() };
        bool quick = Maybe(3); // few points far apart
        for (int i = _random.Next(2, quick ? 8 : 60); i > 0; i--)
            points.Add(Near(points[^1], quick ? 260 : 25));
        return points;
    }

    public const int Kinds = 17;

    public Annotation Make(int kind)
    {
        var from = Anywhere();
        Annotation made = kind switch
        {
            0 => new ArrowAnnotation(from, Near(from, 300), AnyColor),
            1 => new CurvedArrowAnnotation(Points(), AnyColor),
            2 => new LineAnnotation(from, Near(from, 400), AnyColor),
            3 => new RulerAnnotation(from, Near(from, 400)),
            4 => new DrawStroke(Points(), AnyColor) { PreservePoints = Maybe() },
            5 => new BlurRect(Area()),
            6 => new BlackoutRect(Area(120)),
            7 => new SpotlightAnnotation(Area(500)),
            8 => new ImageAnnotation(Area(), _sticker, Maybe() ? 1f : 0.5f),
            9 => new HighlightAnnotation(Area(), Maybe() ? Color.Yellow : AnyColor),
            10 => new RectShapeAnnotation(Area(), AnyColor, Maybe(3)),
            11 => new CircleShapeAnnotation(Area(), AnyColor, Maybe(3)),
            12 => new EraserFill(Area(), AnyColor),
            13 => new StepNumberAnnotation(from, _random.Next(1, 14), AnyColor),
            14 => new TextAnnotation(from, Maybe() ? "Look at fj\u00c5g" : "Two lines\nof it", _random.Next(9, 60), AnyColor, Maybe(), Maybe(), Maybe(), Maybe(), Maybe(3), "Segoe UI",
                _random.Next(1, 9), (TextBackgroundStyle)_random.Next(3)),
            15 => new MagnifierAnnotation(from, (Rectangle)Call("GetMagnifierSource", Near(from, 200))!),
            _ => new EmojiAnnotation(from, "\U0001F600", _random.Next(12, 130)),
        };
        if ((bool)Call("CanTurn", made)! && made is not DrawStroke && Maybe(4))
            made = made with { Rotation = _random.Next(-179, 180) };
        return made;
    }

    /// <summary>One change. Says what it was.</summary>
    public string Step()
    {
        if (IsMoving)
        {
            Set("_selectPreviewAnnotation", Maybe(5) ? Field(overlay, "_selectResizeOriginalAnnotation").GetValue(overlay) : Changed(Drawings[Selected]));
            if (Maybe(6))
            {
                Call("CancelActivePointerInteraction");
                return "cancel";
            }

            Call("EndChangingDrawing");
            return "let go";
        }

        int what = _random.Next(100);
        if (what < 38 || Drawings.Count == 0 && what < 90)
        {
            Set("_lineWeight", new[] { 0.25f, 0.5f, 1f, 2f }[_random.Next(4)]);
            Set("_handDrawn", Maybe(3));
            Set("_nextSeed", _random.Next());
            // A spotlight changes everything, so there should not be one all the time.
            int kind = _random.Next(Kinds);
            var made = Make(kind == 7 && Maybe() ? 0 : kind);
            Call("AddAnnotation", made);
            return "add " + made.GetType().Name;
        }

        if (what < 52)
        {
            Call("Undo");
            return "undo";
        }

        if (what < 60)
        {
            Call("Redo");
            return "redo";
        }

        if (what == 99)
        {
            overlay.AnnotationStrokeShadow = !overlay.AnnotationStrokeShadow;
            Call("DrawingsChanged");
            return "shadow";
        }

        if (Drawings.Count == 0)
            return "nothing";

        Call("Pick", _random.Next(Drawings.Count));
        string name = Drawings[Selected].GetType().Name;
        if (what < 72)
        {
            Call("DrawingsChanged"); // it is selected
            Call("ReplaceSelectedDrawing", Changed(Drawings[Selected]), Maybe() ? "nudge" : null);
            return "change " + name;
        }

        if (what < 78)
        {
            Call("DeleteSelectedDrawing");
            return "delete " + name;
        }

        if (what < 81)
        {
            Call("DuplicateSelectedDrawing");
            return "duplicate " + name;
        }

        if (what < 85)
        {
            Call("DrawingsChanged");
            Call("MoveSelectedDrawingTo", _random.Next(Drawings.Count));
            return "reorder " + name;
        }

        Set("_isSelectDragging", true);
        Call("BeginChange", new Point(5, 5));
        return "grab " + name;
    }

    private int Selected => (int)Field(overlay, "_selectedAnnotationIndex").GetValue(overlay)!;

    private Annotation Changed(Annotation drawing)
    {
        switch (_random.Next(4))
        {
            case 0:
                return (Annotation)Call("WithColor", drawing, AnyColor)!;
            case 1:
                var old = (Rectangle)Call("GetUnturnedBounds", drawing)!;
                return old.Width < 1 || old.Height < 1 ? drawing
                    : (Annotation)Call("ScaleAnnotation", drawing, old, new Rectangle(old.X, old.Y, Math.Max(6, old.Width * _random.Next(50, 160) / 100), Math.Max(6, old.Height * _random.Next(50, 160) / 100)))!;
            case 2 when (bool)Call("CanTurn", drawing)! && drawing is not DrawStroke:
                return drawing with { Rotation = _random.Next(-179, 180) };
            default:
                return (Annotation)Call("MoveAnnotation", drawing, _random.Next(-90, 90), _random.Next(-90, 90))!;
        }
    }

    /// <summary>The picture that is kept, which only had its changed parts drawn again.</summary>
    public Bitmap Kept() => ((GdiPicture?)Call("GetCommittedPicture"))?.Bitmap ?? (Bitmap)Field(overlay, "_screenshot").GetValue(overlay)!;

    /// <summary>The same drawings, all drawn on a new picture.</summary>
    public Bitmap DrawnAtOnce() => (Bitmap)Call("CreateCommittedAnnotationsBitmap")!;

    public static int[] Read(Bitmap bitmap)
    {
        var pixels = new int[bitmap.Width * bitmap.Height];
        var data = bitmap.LockBits(new Rectangle(Point.Empty, bitmap.Size), ImageLockMode.ReadOnly, PixelFormat.Format32bppPArgb);
        Marshal.Copy(data.Scan0, pixels, 0, pixels.Length);
        bitmap.UnlockBits(data);
        return pixels;
    }

    public static string? Difference(int[] expected, int[] actual, int width)
    {
        int count = 0, largest = 0, left = width, top = int.MaxValue, right = 0, bottom = 0;
        for (int i = 0; i < expected.Length; i++)
        {
            if (expected[i] == actual[i])
                continue;
            count++;
            (left, top, right, bottom) = (Math.Min(left, i % width), Math.Min(top, i / width), Math.Max(right, i % width), Math.Max(bottom, i / width));
            for (int shift = 0; shift < 32; shift += 8)
                largest = Math.Max(largest, Math.Abs((expected[i] >> shift & 255) - (actual[i] >> shift & 255)));
        }

        return count == 0 ? null : $"{count} pixels differ by up to {largest}, within {Rectangle.FromLTRB(left, top, right + 1, bottom + 1)}";
    }
}
