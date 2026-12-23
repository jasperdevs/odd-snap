namespace OddSnap.Models;

/// <summary>What a screenshot is framed with before it goes on its background.</summary>
public enum BackdropFrame
{
    None,
    /// <summary>A thin see-through edge, like glass.</summary>
    Glass,
    /// <summary>A title bar with the Windows buttons.</summary>
    Window,
    /// <summary>A title bar with three dots.</summary>
    Dots,
    /// <summary>A browser's address bar.</summary>
    Browser,
    /// <summary>An instant photo.</summary>
    Photo,
    /// <summary>A solid white edge.</summary>
    Edge,
    /// <summary>More cards peeking out from behind.</summary>
    Stack
}

/// <summary>The shape of the whole picture, background included.</summary>
public enum BackdropShape
{
    Auto,
    Square,
    Landscape4x3,
    Widescreen16x9,
    Portrait4x5,
    Portrait9x16
}

/// <summary>Where the screenshot sits: in the middle, or against an edge.</summary>
public enum BackdropPlacement
{
    Center,
    Top,
    Bottom,
    Left,
    Right
}

/// <summary>How a screenshot is put on a background. Sizes are relative, so a look fits small and large screenshots.</summary>
public sealed record BackdropStyle
{
    public const string Wallpaper = "wallpaper", Blur = "blur", Transparent = "none", OwnImage = "image", OwnColors = "colors";

    /// <summary>OddSnap's own: a selected area, with dark around it. The names are from before, so saved looks keep working.</summary>
    public const string Blue = "hills", Sunset = "hills-sunset", Night = "hills-night";

    /// <summary>Colors picked to go with the screenshot.</summary>
    public const string Match = "match";

    /// <summary>The name of a gradient or color the renderer knows, or one of the constants above.</summary>
    public string Background { get; init; } = Blue;

    /// <summary>The file for <see cref="OwnImage"/>.</summary>
    public string? ImagePath { get; init; }

    /// <summary>The colors for <see cref="OwnColors"/>, like "#FF8800, #2266CC".</summary>
    public string? OwnColorList { get; init; }

    public BackdropFrame Frame { get; init; } = BackdropFrame.None;

    public BackdropShape Shape { get; init; } = BackdropShape.Auto;

    public BackdropPlacement Placement { get; init; } = BackdropPlacement.Center;

    /// <summary>Gives what is in the screenshot the same space on every side.</summary>
    public bool EvenMargins { get; init; }

    /// <summary>Space around the screenshot, in percent of its longer edge.</summary>
    public double Padding { get; init; } = 7;

    /// <summary>Corner radius, in thousandths of the longer edge.</summary>
    public double Corners { get; init; } = 10;

    /// <summary>0 is none, 100 is strong.</summary>
    public double Shadow { get; init; } = 50;
}
