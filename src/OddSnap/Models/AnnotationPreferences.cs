namespace OddSnap.Models;

/// <summary>
/// Annotation choices remembered between captures: the last color, text style and font,
/// plus the user's saved colors and starred fonts.
/// </summary>
public sealed class AnnotationPreferences
{
    public int? ToolColorArgb { get; set; }
    /// <summary>Text keeps its own color.</summary>
    public int? TextColorArgb { get; set; }
    public float? LineWeight { get; set; }
    public bool? FillShapes { get; set; }
    public bool? HandDrawn { get; set; }
    public string? TextFontFamily { get; set; }
    public float? TextFontSize { get; set; }
    public bool? TextBold { get; set; }
    public bool? TextItalic { get; set; }
    public bool? TextStroke { get; set; }
    public bool? TextShadow { get; set; }
    public bool? TextBackground { get; set; }
    public float? TextStrokeWidth { get; set; }
    public TextBackgroundStyle? TextBackgroundStyle { get; set; }
    // Red is the default color, so it starts out saved.
    public List<int> SavedColors { get; set; } = new() { unchecked((int)0xFFFF0000) };
    public List<string> FavoriteFonts { get; set; } = new();
}
