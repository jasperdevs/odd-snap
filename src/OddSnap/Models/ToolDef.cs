namespace OddSnap.Models;

/// <summary>Definition of a toolbar tool with id, label, icon, mode, and group.</summary>
public sealed record ToolDef(string Id, string Label, char Icon, CaptureMode? Mode, int Group)
{
    /// <summary>
    /// The label as shown to the user. English is the lookup key, so this
    /// resolves through the active language; it falls back to <see cref="Label"/>
    /// when no translation exists. Callers that need the stable English form
    /// (persistence, icon lookup) keep using <see cref="Label"/>.
    /// </summary>
    public string DisplayLabel => Services.LocalizationService.Translate(Label);

    /// <summary>The key that picks this tool while drawing, next to its number. The same letters other editors use, where they agree.</summary>
    public char Letter => Id switch
    {
        "select" => 'V',
        "rect" => 'C', // crops in the editor
        "arrow" => 'A',
        "curvedArrow" => 'J', // looks like one
        "line" => 'L',
        "rectShape" => 'R',
        "circleShape" => 'O',
        "draw" => 'D',
        "text" => 'T',
        "step" => 'N',
        "emoji" => 'M',
        "highlight" => 'H',
        "blackout" => 'X',
        "blur" => 'B',
        "spotlight" => 'S',
        "magnifier" => 'G',
        "eraser" => 'E',
        "cutout" => 'K',
        "ruler" => 'U',
        _ => '\0',
    };

    /// <summary>Tools that do similar things are next to each other, with a line between these sections.</summary>
    public int Section => Id switch
    {
        "select" => 0, // first: it is how everything else gets changed
        "arrow" or "curvedArrow" or "line" or "rectShape" or "circleShape" or "draw" => 11,
        "text" or "step" or "emoji" or "highlight" => 12,
        "blackout" or "blur" or "spotlight" or "magnifier" => 13,
        "eraser" or "cutout" or "ruler" => 14,
        "ocr" or "picker" or "scan" or "sticker" => 2,
        _ => Group == 1 ? 14 : 1, // ways to capture
    };
    /// <summary>All available tools in display order. Group 0=capture, 1=annotation.</summary>
    public static readonly ToolDef[] AllTools =
    {
new("rect",        "Rectangle select", '\uE257', CaptureMode.Rectangle, 0),
        new("center",      "Center select",    '\uE257', CaptureMode.Center,    0),
        new("free",        "Freeform select",  '\uE1CE', CaptureMode.Freeform,  0),
        new("ocr",         "OCR",          '\uE53C', CaptureMode.Ocr,         0),
        new("picker",      "Color picker", '\uE13E', CaptureMode.ColorPicker, 0),
        new("scan",        "QR/Barcode",   '\uE1DE', CaptureMode.Scan,        0),
        new("sticker",     "Sticker",      ToolGlyphs.StickerGlyph, CaptureMode.Sticker,     0),
        new("select",      "Select",       '\uE1E3', CaptureMode.Select,      1),
        new("arrow",       "Arrow",        '\uE051', CaptureMode.Arrow,       1),
        new("curvedArrow", "Curved arrow", '\uE146', CaptureMode.CurvedArrow, 1),
        new("line",        "Line",         '\uE11F', CaptureMode.Line,        1),
        new("rectShape",   "Rectangle",    '\uE16A', CaptureMode.RectShape,   1),
        new("circleShape", "Circle",       '\uE07A', CaptureMode.CircleShape, 1),
        new("draw",        "Draw",         '\uE1F8', CaptureMode.Draw,        1),
        new("text",        "Text",         '\uE197', CaptureMode.Text,        1),
        new("step",        "Step number",  '\uE1D0', CaptureMode.StepNumber,  1),
        new("emoji",       "Emoji",        '\uE167', CaptureMode.Emoji,       1),
        new("highlight",   "Highlight",    '\uE0F7', CaptureMode.Highlight,   1),
        new("blackout",    "Black out",    '\uE5A0', CaptureMode.Blackout,    1),
        new("blur",        "Blur",         '\uE5A0', CaptureMode.Blur,        1),
        new("spotlight",   "Spotlight",    '\uE706', CaptureMode.Spotlight,   1),
        new("magnifier",   "Magnifier",    '\uE721', CaptureMode.Magnifier,   1),
        new("eraser",      "Eraser",       '\uE28E', CaptureMode.Eraser,      1),
        new("cutout",      "Cut out",      '\uE16B', CaptureMode.CutOut,      1),
        new("ruler",       "Ruler",        '\uE14E', CaptureMode.Ruler,       1),
    };

    /// <summary>Toolbar actions that launch a capture flow instead of selecting an overlay mode.</summary>
    public static readonly ToolDef[] ToolbarActions =
    {
        new("_fullscreen",    "Fullscreen capture", ToolGlyphs.FullscreenGlyph, null, 2),
        new("_activeWindow",  "Active window",      ToolGlyphs.ActiveWindowGlyph, null, 2),
        new("_scrollCapture", "Scroll capture",     ToolGlyphs.ScrollCaptureGlyph, null, 2),
        new("_record",        "Record",             ToolGlyphs.RecordGlyph, null, 2),
    };

    /// <summary>Capture actions exposed in hotkey settings without adding toolbar chrome.</summary>
    public static readonly ToolDef[] HotkeyOnlyActions =
    {
        new("_copyOnly", "Copy without saving", '\uE8C8', null, 2),
        new("_recordGif", "Record GIF", ToolGlyphs.RecordGlyph, null, 2),
        new("_lastRegion", "Last captured region", '\uE257', null, 2),
        new("_pinLast", "Pin last capture on top", '\uE718', null, 2),
        new("_recent", "Recent captures", '\uE81C', null, 2),
        new("_toolbar", "Show/hide toolbar", '\uE713', null, 2),
    };

    /// <summary>First what to capture, then what to read from the screen, then drawing.</summary>
    public static ToolDef[] AllToolbarItems() => AllTools.Concat(ToolbarActions).OrderBy(tool => tool.Section).ToArray();

    public static List<string> DefaultToolbarOrderIds() =>
        AllToolbarItems().Select(t => t.Id).ToList();

    /// <summary>What most people use most. The rest is one click away, under More tools.</summary>
    public static List<string> DefaultPinnedToolbarIds() =>
["select", "rect", "free", "_scrollCapture", "_record", "ocr", "picker", "scan", "sticker", "arrow", "rectShape", "text", "blackout"];

    public static bool IsCaptureTool(CaptureMode mode) =>
        AllTools.Any(t => t.Mode == mode && t.Group == 0);

    /// <summary>Tools where the exact pixel matters, so the pixels around the pointer are shown larger.</summary>
    public static bool ShowsMagnifier(CaptureMode mode) => IsCaptureTool(mode) && mode != CaptureMode.ColorPicker || mode is
        CaptureMode.Ruler or CaptureMode.Line or CaptureMode.Arrow or CaptureMode.RectShape or CaptureMode.CircleShape or
        CaptureMode.Highlight or CaptureMode.Blur or CaptureMode.Blackout or CaptureMode.Spotlight or CaptureMode.Eraser or CaptureMode.CutOut;

    public static bool IsAnnotationTool(CaptureMode mode) =>
        AllTools.Any(t => t.Mode == mode && t.Group == 1);

    public static List<string> DefaultEnabledIds() =>
        AllTools.Select(t => t.Id).ToList();

    public static HashSet<string> FlyoutToolIds() =>
        new(AllTools.Where(t => t.Group == 1).Select(t => t.Id), StringComparer.OrdinalIgnoreCase);
}
