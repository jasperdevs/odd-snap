namespace OddSnap.Presentation;

/// <summary>
/// The sizes of everything OddSnap draws, on every system. A window uses these and no others, and SizeTests fails when
/// one has a size of its own. They are given as Windows has them: macOS and GNOME make their text a little
/// smaller and their corners rounder, for all windows at once, in <c>Look</c> and <c>SystemLook</c>.
/// </summary>
public static class Sizes
{
    /// <summary>Notes, descriptions, time codes and labels on pictures.</summary>
    public const double SmallText = 12;

    /// <summary>All other text: settings, buttons, menus and messages. Headings are the same size and semibold.</summary>
    public const double Text = 14;

    /// <summary>The question of a dialog, and the title of a small window.</summary>
    public const double Subtitle = 20;

    /// <summary>The title of a page.</summary>
    public const double Title = 28;

    /// <summary>Icons that are characters: in title bars, beside small text, beside text, and alone on a button.</summary>
    public const double TitleBarIcon = 10, SmallIcon = 12, TextIcon = 14, Icon = 16;

    /// <summary>Icons that are pictures, as on toolbars and buttons.</summary>
    public const double PictureIcon = 20;

    /// <summary>Buttons, fields, drop-down lists, title bars and the rows of menus.</summary>
    public const double ControlHeight = 32;

    /// <summary>The buttons that answer a question.</summary>
    public const double AnswerWidth = 96;

    /// <summary>Questions, news and other small windows with one thing to decide.</summary>
    public const double DialogWidth = 448;

    /// <summary>From the edge of a window to what is in it, and of a small one that floats.</summary>
    public const double WindowEdge = 24, PanelEdge = 16;

    /// <summary>All space is a multiple of this. Only what belongs very close together has half of it.</summary>
    public const double Step = 4;
}
