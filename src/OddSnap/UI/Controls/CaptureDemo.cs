using System.Globalization;
using System.Windows;
using System.Windows.Media;
using OddSnap.Helpers;
using OddSnap.Services;
using Brush = System.Windows.Media.Brush;
using Brushes = System.Windows.Media.Brushes;
using Color = System.Windows.Media.Color;
using Pen = System.Windows.Media.Pen;
using Point = System.Windows.Point;

namespace OddSnap.UI.Controls;

/// <summary>
/// Looping picture of a screenshot being taken: shortcut, draw on the screen, drag, paste. Every frame
/// is drawn from <see cref="Time"/> alone, so a step can be shown as a still when animations are off.
/// </summary>
internal sealed class CaptureDemo : FrameworkElement
{
    private const double SceneWidth = 520, SceneHeight = 292;

    /// <summary>Start of each step in seconds, then the length of the loop.</summary>
    internal static readonly double[] StepStarts = [0, 2.4, 6.8, 10, 12.8];
    internal const int StepCount = 4;

    // Moments inside the loop.
    private const double KeysPressed = 1.3, ToolbarShown = 1.5, MoreClicked = 3.1, DrawClicked = 4.0;
    private const double StrokeStart = 4.6, StrokeEnd = 6.2, RectClicked = 7.5, DragStart = 8.2, DragEnd = 9.7, ToastShown = 10.2;

    private static readonly Rect Toolbar = new(150, 12, 220, 38);
    private static readonly Rect Menu = new(236, 58, 118, 104);
    private static readonly Lazy<ImageSource> HillsArt = new(() => LoadArt("pixel_hills.png")), SunArt = new(() => LoadArt("pixel_sun.png"));
    private static readonly Rect Picture = new(196, 110, 150, 104);
    private static readonly Rect Selection = new(158, 84, 226, 152);
    private static readonly string[] ToolbarIcons = ["rect", "ocr", "picker", "more", "color", "close"];
    private static readonly (string Icon, string Label)[] MenuItems = [("draw", "Draw"), ("arrow", "Arrow"), ("text", "Text")];
    private static readonly Color PenColor = Color.FromRgb(0xFF, 0x3B, 0x30);

    public static readonly DependencyProperty TimeProperty = DependencyProperty.Register(
        nameof(Time), typeof(double), typeof(CaptureDemo),
        new FrameworkPropertyMetadata(0d, FrameworkPropertyMetadataOptions.AffectsRender));

    public double Time
    {
        get => (double)GetValue(TimeProperty);
        set => SetValue(TimeProperty, value);
    }

    /// <summary>The shortcut shown on the key caps, such as "Alt+Shift+S".</summary>
    public string Shortcut { get; set; } = "Alt+Shift+S";

    internal static int GetStep(double time)
    {
        for (int i = StepCount - 1; i > 0; i--)
        {
            if (time >= StepStarts[i])
                return i;
        }

        return 0;
    }

    /// <summary>A moment near the end of a step, when everything it explains is visible.</summary>
    internal static double GetStillTime(int step) => step switch
    {
        0 => 2.2,
        1 => 6.5,
        2 => DragEnd - 0.05,
        _ => 11.5
    };

    public CaptureDemo() => RenderOptions.SetBitmapScalingMode(this, BitmapScalingMode.NearestNeighbor);

    private static ImageSource LoadArt(string name)
    {
        var art = new System.Windows.Media.Imaging.BitmapImage(new Uri($"pack://application:,,,/OddSnap;component/Assets/{name}"));
        art.Freeze();
        return art;
    }

    protected override System.Windows.Size MeasureOverride(System.Windows.Size available)
    {
        double width = double.IsInfinity(available.Width) ? SceneWidth : available.Width;
        return new System.Windows.Size(width, width * SceneHeight / SceneWidth);
    }

    private static double Progress(double time, double from, double to)
    {
        double t = Math.Clamp((time - from) / (to - from), 0, 1);
        return t * t * (3 - 2 * t);
    }

    private static Point Lerp(Point a, Point b, double t) => new(a.X + (b.X - a.X) * t, a.Y + (b.Y - a.Y) * t);

    private static Point ToolbarButton(int index) => new(Toolbar.X + 25 + index * 34, Toolbar.Y + Toolbar.Height / 2);

    protected override void OnRender(DrawingContext dc)
    {
        double scale = ActualWidth / SceneWidth;
        if (scale <= 0)
            return;

        double t = Time;
        dc.PushTransform(new ScaleTransform(scale, scale));
        var scene = new Rect(0, 0, SceneWidth, SceneHeight);
        dc.PushClip(new RectangleGeometry(scene, 8, 8));

        DrawDesktop(dc, scene);
        DrawStroke(dc, t);
        if (t >= ToolbarShown && t < DragStart)
            DrawToolbar(dc, t);
        if (t >= MoreClicked && t < DrawClicked + 0.15)
            DrawMenu(dc, t);
        if (t >= DragStart && t < ToastShown)
            DrawSelection(dc, t);
        if (t >= ToastShown)
            DrawToast(dc, t);
        if (t < ToolbarShown + 0.5)
            DrawKeys(dc, t);
        if (t >= ToolbarShown && t < ToastShown)
            DrawPointer(dc, t);

        dc.Pop();
        dc.Pop();
    }

    private static void DrawDesktop(DrawingContext dc, Rect scene)
    {
        // The same size of pixels both ways; the scene's own edge cuts off what is left over.
        double hillsHeight = scene.Width * HillsArt.Value.Height / HillsArt.Value.Width;
        dc.DrawImage(HillsArt.Value, new Rect(0, scene.Height - hillsHeight, scene.Width, hillsHeight));

        // A document with a picture worth pointing at.
        var page = new Rect(112, 62, 300, 200);
        dc.DrawRoundedRectangle(Theme.Brush(Color.FromArgb(50, 0, 0, 0)), null, new Rect(page.X, page.Y + 4, page.Width, page.Height), 8, 8);
        dc.DrawRoundedRectangle(Brushes.White, null, page, 8, 8);
        var line = Theme.Brush(Color.FromRgb(0xD5, 0xD9, 0xE0));
        dc.DrawRoundedRectangle(Theme.Brush(Color.FromRgb(0x9A, 0xA3, 0xB2)), null, new Rect(132, 78, 92, 7), 3, 3);
        dc.DrawRoundedRectangle(line, null, new Rect(132, 94, 220, 5), 2, 2);
        dc.DrawRoundedRectangle(line, null, new Rect(132, 226, 258, 5), 2, 2);
        dc.DrawRoundedRectangle(line, null, new Rect(132, 238, 200, 5), 2, 2);

        dc.PushClip(new RectangleGeometry(Picture, 4, 4));
        dc.DrawImage(SunArt.Value, new Rect(Picture.X, Picture.Y, Picture.Width, Picture.Width * SunArt.Value.Height / SunArt.Value.Width));
        dc.Pop();
    }

    /// <summary>A hand-drawn circle around the sun, revealed as the pointer moves.</summary>
    private static void DrawStroke(DrawingContext dc, double t)
    {
        double amount = Progress(t, StrokeStart, StrokeEnd);
        if (amount <= 0)
            return;

        int last = (int)(60 * amount);
        var geometry = new StreamGeometry();
        using (var context = geometry.Open())
        {
            context.BeginFigure(StrokePoint(0), false, false);
            for (int i = 1; i <= last; i++)
                context.LineTo(StrokePoint(i / 60d), true, true);
        }

        geometry.Freeze();
        dc.DrawGeometry(null, new Pen(Theme.Brush(PenColor), 4) { StartLineCap = PenLineCap.Round, EndLineCap = PenLineCap.Round, LineJoin = PenLineJoin.Round }, geometry);
    }

    private static Point StrokePoint(double t)
    {
        double angle = -1.9 + t * Math.PI * 2.08;
        double radius = 24 + 2.5 * Math.Sin(angle * 2);
        return new Point(306 + Math.Cos(angle) * radius * 1.12, 140 + Math.Sin(angle) * radius);
    }

    private static void DrawSurface(DrawingContext dc, Rect rect)
    {
        dc.DrawRoundedRectangle(Theme.Brush(Color.FromArgb(46, 0, 0, 0)), null, Rect.Offset(Rect.Inflate(rect, 2, 2), 0, 3), 10, 10);
        dc.DrawRoundedRectangle(Theme.Brush(Theme.SurfacePill), new Pen(Theme.Brush(Theme.SurfaceStroke), 1), rect, 8, 8);
    }

    private static void DrawIcon(DrawingContext dc, string id, Point center, double size, Color color)
    {
        if (StreamlineIcons.GetGeometry(id) is not { } geometry)
            return;

        dc.PushTransform(new TranslateTransform(center.X - size / 2, center.Y - size / 2));
        dc.PushTransform(new ScaleTransform(size / 20, size / 20));
        dc.DrawGeometry(Theme.Brush(color), null, geometry);
        dc.Pop();
        dc.Pop();
    }

    private static void DrawToolbar(DrawingContext dc, double t)
    {
        dc.PushOpacity(Progress(t, ToolbarShown, ToolbarShown + 0.25));
        DrawSurface(dc, Toolbar);
        // Drawing lives in the More menu, so that button is the selected one while drawing.
        int selected = t >= DrawClicked && t < RectClicked ? 3 : 0;
        for (int i = 0; i < ToolbarIcons.Length; i++)
        {
            var center = ToolbarButton(i);
            var button = new Rect(center.X - 15, center.Y - 15, 30, 30);
            bool menuOpen = i == 3 && t >= MoreClicked && t < DrawClicked;
            if (i == selected || menuOpen)
                dc.DrawRoundedRectangle(Theme.Brush(Theme.SurfaceSelected), null, button, 4, 4);
            if (i == selected)
                dc.DrawRoundedRectangle(Theme.Brush(Theme.AccentFill), null, new Rect(center.X - 7, button.Bottom - 3, 14, 3), 1.5, 1.5);

            if (ToolbarIcons[i] == "color")
                dc.DrawEllipse(Theme.Brush(PenColor), null, center, 7, 7);
            else
                DrawIcon(dc, ToolbarIcons[i], center, 17, Theme.SurfaceTextPrimary);
        }

        dc.Pop();
    }

    private void DrawMenu(DrawingContext dc, double t)
    {
        dc.PushOpacity(Progress(t, MoreClicked, MoreClicked + 0.15));
        DrawSurface(dc, Menu);
        for (int i = 0; i < MenuItems.Length; i++)
        {
            var row = new Rect(Menu.X + 4, Menu.Y + 4 + i * 32, Menu.Width - 8, 32);
            if (i == 0 && t > MoreClicked + 0.5)
                dc.DrawRoundedRectangle(Theme.Brush(Theme.SurfaceSelected), null, Rect.Inflate(row, 0, -1), 4, 4);
            DrawIcon(dc, MenuItems[i].Icon, new Point(row.X + 18, row.Y + 16), 15, Theme.SurfaceTextPrimary);
            DrawText(dc, LocalizationService.Translate(MenuItems[i].Label), new Point(row.X + 34, row.Y + 16), 12.5, Theme.SurfaceTextPrimary, maxWidth: row.Width - 38);
        }

        dc.Pop();
    }

    private static void DrawSelection(DrawingContext dc, double t)
    {
        var end = Lerp(Selection.TopLeft, Selection.BottomRight, Progress(t, DragStart, DragEnd));
        var rect = new Rect(Selection.TopLeft, end);
        dc.DrawRectangle(null, new Pen(Theme.Brush(Color.FromArgb(90, 0, 0, 0)), 4), rect);
        dc.DrawRectangle(Theme.Brush(Color.FromArgb(34, 0, 0, 0)), new Pen(Brushes.White, 2), rect);

        // Shutter flash the moment the button is released.
        double flash = t < DragEnd ? 0 : 1 - Progress(t, DragEnd, DragEnd + 0.4);
        if (flash > 0)
            dc.DrawRectangle(Theme.Brush(Color.FromArgb((byte)(170 * flash), 255, 255, 255)), null, rect);
    }

    private void DrawToast(DrawingContext dc, double t)
    {
        double shown = Progress(t, ToastShown, ToastShown + 0.35);
        dc.PushTransform(new TranslateTransform((1 - shown) * 190, 0));
        var toast = new Rect(SceneWidth - 182, SceneHeight - 152, 170, 140);
        DrawSurface(dc, toast);

        // The preview is the captured area, drawing included.
        var preview = new Rect(toast.X + 8, toast.Y + 8, toast.Width - 16, 98);
        dc.PushClip(new RectangleGeometry(preview, 4, 4));
        double scale = Math.Max(preview.Width / Selection.Width, preview.Height / Selection.Height);
        dc.PushTransform(new MatrixTransform(scale, 0, 0, scale, preview.X - Selection.X * scale, preview.Y - Selection.Y * scale));
        DrawDesktop(dc, new Rect(0, 0, SceneWidth, SceneHeight));
        DrawStroke(dc, StrokeEnd);
        dc.Pop();
        dc.Pop();
        DrawText(dc, LocalizationService.Translate("Copied to clipboard"), new Point(toast.X + 12, toast.Bottom - 17), 12.5, Theme.SurfaceTextPrimary, strong: true, maxWidth: toast.Width - 24);
        dc.Pop();
    }

    private void DrawKeys(DrawingContext dc, double t)
    {
        double opacity = Progress(t, 0.15, 0.45) * (1 - Progress(t, ToolbarShown + 0.2, ToolbarShown + 0.5));
        if (opacity <= 0)
            return;

        dc.PushOpacity(opacity);
        bool pressed = t >= KeysPressed && t < KeysPressed + 0.3;
        // "+" separates keys, except when it is the key itself ("Ctrl++").
        var keys = Shortcut.EndsWith("++", StringComparison.Ordinal)
            ? [.. Shortcut[..^2].Split('+'), "+"]
            : Shortcut.Split('+', StringSplitOptions.RemoveEmptyEntries);
        var widths = keys.Select(key => Math.Max(46, CreateText(key, 18, Colors.Black, strong: true).Width + 26)).ToArray();
        double x = (SceneWidth - widths.Sum() - 10 * (keys.Length - 1)) / 2, y = 124;
        for (int i = 0; i < keys.Length; i++)
        {
            var cap = new Rect(x, y + (pressed ? 4 : 0), widths[i], 44);
            dc.DrawRoundedRectangle(Theme.Brush(Color.FromArgb(110, 0, 0, 0)), null, new Rect(x, y + 5, widths[i], 44), 7, 7);
            dc.DrawRoundedRectangle(Theme.Brush(pressed ? Theme.AccentFill : Theme.SurfacePill), new Pen(Theme.Brush(Theme.SurfaceStroke), 1), cap, 7, 7);
            DrawText(dc, keys[i], new Point(cap.X + cap.Width / 2, cap.Y + cap.Height / 2), 18,
                pressed ? Theme.TextOnAccent : Theme.SurfaceTextPrimary, strong: true, centered: true);
            x += widths[i] + 10;
        }

        dc.Pop();
    }

    private static void DrawPointer(DrawingContext dc, double t)
    {
        var rest = new Point(400, 210);
        var menuItem = new Point(Menu.X + 50, Menu.Y + 20);
        var position =
            t < MoreClicked ? Lerp(rest, ToolbarButton(3), Progress(t, 2.4, MoreClicked - 0.1)) :
            t < DrawClicked ? Lerp(ToolbarButton(3), menuItem, Progress(t, MoreClicked + 0.2, DrawClicked - 0.2)) :
            t < StrokeStart ? Lerp(menuItem, StrokePoint(0), Progress(t, DrawClicked + 0.1, StrokeStart)) :
            t < StrokeEnd ? StrokePoint((int)(60 * Progress(t, StrokeStart, StrokeEnd)) / 60d) :
            t < RectClicked ? Lerp(StrokePoint(1), ToolbarButton(0), Progress(t, StrokeEnd + 0.5, RectClicked - 0.1)) :
            t < DragStart ? Lerp(ToolbarButton(0), Selection.TopLeft, Progress(t, RectClicked + 0.1, DragStart)) :
            Lerp(Selection.TopLeft, Selection.BottomRight, Progress(t, DragStart, DragEnd));

        // Ring on each click, and a steady one while a button is held.
        foreach (double click in (double[])[MoreClicked, DrawClicked, RectClicked])
        {
            double age = (t - click) / 0.35;
            if (age is >= 0 and < 1)
                dc.DrawEllipse(null, new Pen(Theme.Brush(Color.FromArgb((byte)(220 * (1 - age)), 255, 255, 255)), 2.5), position, 6 + 14 * age, 6 + 14 * age);
        }

        if (t is >= StrokeStart and < StrokeEnd or >= DragStart and < DragEnd)
            dc.DrawEllipse(Theme.Brush(Color.FromArgb(90, 255, 255, 255)), new Pen(Theme.Brush(Color.FromArgb(120, 0, 0, 0)), 1), position, 10, 10);

        dc.PushTransform(new TranslateTransform(position.X, position.Y));
        dc.DrawGeometry(Brushes.White, new Pen(Brushes.Black, 1.2) { LineJoin = PenLineJoin.Round }, PointerShape);
        dc.Pop();
    }

    private static readonly Geometry PointerShape = CreatePointer();

    private static Geometry CreatePointer()
    {
        var geometry = Geometry.Parse("M0,0 L0,17 L4.2,13.2 L7,19.6 L10,18.3 L7.3,12.1 L12.6,12.1 Z");
        geometry.Freeze();
        return geometry;
    }

    private FormattedText CreateText(string text, double size, Color color, bool strong = false)
        => new(text, CultureInfo.CurrentUICulture, System.Windows.FlowDirection.LeftToRight,
            new Typeface(UiChrome.UiFontFamily, FontStyles.Normal, strong ? FontWeights.SemiBold : FontWeights.Normal, FontStretches.Normal),
            size, Theme.Brush(color), VisualTreeHelper.GetDpi(this).PixelsPerDip);

    private void DrawText(DrawingContext dc, string text, Point anchor, double size, Color color, bool strong = false, bool centered = false, double maxWidth = 0)
    {
        var formatted = CreateText(text, size, color, strong);
        if (maxWidth > 0)
        {
            formatted.MaxTextWidth = maxWidth;
            formatted.MaxLineCount = 1;
            formatted.Trimming = TextTrimming.CharacterEllipsis;
        }

        dc.DrawText(formatted, new Point(centered ? anchor.X - formatted.Width / 2 : anchor.X, anchor.Y - formatted.Height / 2));
    }
}
