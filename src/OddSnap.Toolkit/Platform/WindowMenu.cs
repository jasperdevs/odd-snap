namespace OddSnap.Toolkit;

/// <summary>
/// The menu at the side of a window with pages, for a system that shows it by itself: a Mac has its own, with a search box
/// on top, and a toolbar with the name of the page and the way back. Elsewhere we draw it.
/// </summary>
public sealed record WindowMenu(IWindowMenuOwner Owner, IReadOnlyList<WindowMenuItem> Items)
{
    public int Chosen { get; init; }

    /// <summary>Of the page that is open.</summary>
    public string Title { get; init; } = "";
    public string AppName { get; init; } = "";
    public string AppVersion { get; init; } = "";

    /// <summary>A PNG.</summary>
    public byte[]? AppPicture { get; init; }
    public string Search { get; init; } = "";
    public string SearchHint { get; init; } = "";
    public bool CanGoBack { get; init; }
    public bool CanGoForward { get; init; }
    public bool IsDark { get; init; }
}

/// <param name="Icon">A character of the icon font, which the system may have an icon of its own for.</param>
/// <param name="StartsGroup">There is some room above it.</param>
public sealed record WindowMenuItem(string Icon, string Text, bool StartsGroup);

public enum MenuKey { Up, Down, Enter, Escape }

public interface IWindowMenuOwner
{
    void Open(int item);
    void Go(bool back);
    void Search(string text);

    /// <summary>A key in the search box. True when it was for the results.</summary>
    bool SearchKey(MenuKey key);
}
