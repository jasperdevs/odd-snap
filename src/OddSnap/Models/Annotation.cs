using System.Drawing;

namespace OddSnap.Models;

/// <summary>Base for all annotation types stored in the undo stack.</summary>
public abstract record Annotation
{
    /// <summary>Line thickness compared to normal, for drawings made of lines.</summary>
    public float Weight { get; init; } = 1f;
}

public sealed record DrawStroke(List<Point> Points, Color Color) : Annotation;
public sealed record BlurRect(Rectangle Rect) : Annotation;
public sealed record BlackoutRect(Rectangle Rect) : Annotation;
/// <summary>Everything outside the spotlights is darkened.</summary>
public sealed record SpotlightAnnotation(Rectangle Rect) : Annotation;
/// <summary>Another picture on top. The editor owns the bitmap.</summary>
public sealed record ImageAnnotation(Rectangle Rect, Bitmap Picture, float Opacity = 1f) : Annotation;
public sealed record ArrowAnnotation(Point From, Point To, Color Color) : Annotation;
public sealed record CurvedArrowAnnotation(List<Point> Points, Color Color) : Annotation;
public sealed record HighlightAnnotation(Rectangle Rect, Color Color) : Annotation;
public sealed record StepNumberAnnotation(Point Pos, int Number, Color Color) : Annotation;
public sealed record EraserFill(Rectangle Rect, Color Color) : Annotation;
public sealed record TextAnnotation(Point Pos, string Text, float FontSize, Color Color, bool Bold, bool Italic, bool Stroke, bool Shadow, bool Background, string FontFamily,
    float StrokeWidth = TextStyleDefaults.StrokeWidth, TextBackgroundStyle BackgroundStyle = TextBackgroundStyle.Fill) : Annotation;

/// <summary>How a text background is drawn.</summary>
public enum TextBackgroundStyle
{
    /// <summary>Box in the text color with white text.</summary>
    Fill,
    /// <summary>Dark translucent box behind the text.</summary>
    Dark,
    /// <summary>Light box behind the text.</summary>
    Light,
}

public static class TextStyleDefaults
{
    public const float StrokeWidth = 2f;
    public const float MinStrokeWidth = 1f;
    public const float MaxStrokeWidth = 8f;
}
public sealed record MagnifierAnnotation(Point Pos, Rectangle SrcRect) : Annotation;
public sealed record EmojiAnnotation(Point Pos, string Emoji, float Size) : Annotation;
public sealed record LineAnnotation(Point From, Point To, Color Color) : Annotation;
public sealed record RulerAnnotation(Point From, Point To) : Annotation;
public sealed record RectShapeAnnotation(Rectangle Rect, Color Color, bool Filled = false) : Annotation;
public sealed record CircleShapeAnnotation(Rectangle Rect, Color Color, bool Filled = false) : Annotation;
