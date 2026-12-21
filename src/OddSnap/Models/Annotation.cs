using System.Drawing;
using System.Text.Json.Serialization;

namespace OddSnap.Models;

/// <summary>Base for everything that can be drawn on a capture. Never changed in place, because undo keeps the old ones.</summary>
[JsonDerivedType(typeof(DrawStroke), "drawstroke")]
[JsonDerivedType(typeof(BlurRect), "blurrect")]
[JsonDerivedType(typeof(BlackoutRect), "blackoutrect")]
[JsonDerivedType(typeof(SpotlightAnnotation), "spotlight")]
[JsonDerivedType(typeof(ImageAnnotation), "image")]
[JsonDerivedType(typeof(ArrowAnnotation), "arrow")]
[JsonDerivedType(typeof(CurvedArrowAnnotation), "curvedarrow")]
[JsonDerivedType(typeof(HighlightAnnotation), "highlight")]
[JsonDerivedType(typeof(StepNumberAnnotation), "stepnumber")]
[JsonDerivedType(typeof(EraserFill), "eraserfill")]
[JsonDerivedType(typeof(TextAnnotation), "text")]
[JsonDerivedType(typeof(MagnifierAnnotation), "magnifier")]
[JsonDerivedType(typeof(EmojiAnnotation), "emoji")]
[JsonDerivedType(typeof(LineAnnotation), "line")]
[JsonDerivedType(typeof(RulerAnnotation), "ruler")]
[JsonDerivedType(typeof(RectShapeAnnotation), "rectshape")]
[JsonDerivedType(typeof(CircleShapeAnnotation), "circleshape")]
public abstract record Annotation
{
    /// <summary>Line thickness compared to normal, for drawings made of lines.</summary>
    public float Weight { get; init; } = 1f;

    /// <summary>How much larger or smaller than normal it is drawn: the picture was resized, or the drawing was.</summary>
    public float Scale { get; init; } = 1f;

    /// <summary>Wobbly, as if drawn with a pen.</summary>
    public bool HandDrawn { get; init; }

    /// <summary>Which wobble, so it looks the same every time.</summary>
    public int Seed { get; init; }

    /// <summary>Degrees it is turned clockwise around its own middle. Lines and pen strokes have their points turned instead.</summary>
    public float Rotation { get; init; }

    [JsonIgnore]
    public float Thickness => Weight * Scale;
}

public sealed record DrawStroke(List<Point> Points, Color Color) : Annotation
{
    public bool PreservePoints { get; init; }
}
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
/// <param name="Pos">The top left of the glass.</param>
/// <param name="SrcRect">What it shows.</param>
public sealed record MagnifierAnnotation(Point Pos, Rectangle SrcRect) : Annotation;
public sealed record EmojiAnnotation(Point Pos, string Emoji, float Size) : Annotation;
public sealed record LineAnnotation(Point From, Point To, Color Color) : Annotation;
public sealed record RulerAnnotation(Point From, Point To) : Annotation;
public sealed record RectShapeAnnotation(Rectangle Rect, Color Color, bool Filled = false) : Annotation;
public sealed record CircleShapeAnnotation(Rectangle Rect, Color Color, bool Filled = false) : Annotation;
