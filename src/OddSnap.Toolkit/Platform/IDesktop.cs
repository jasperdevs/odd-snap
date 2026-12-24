using System.Drawing;

namespace OddSnap.Toolkit;

/// <summary>A monitor, in the pixels that the whole app counts in.</summary>
public sealed record Monitor(string Name, Rectangle Bounds, Rectangle WorkingArea, double Scale, bool IsPrimary, int RefreshRate = 60);

/// <summary>A window of any program, topmost first.</summary>
public sealed record DesktopWindow(nint Handle, string Title, Rectangle Bounds, int ProcessId);

/// <summary>The picture of the mouse pointer, and the point in it that points.</summary>
public sealed record PointerPicture(Bitmap Picture, Point HotSpot, Point Position) : IDisposable
{
    public void Dispose() => Picture.Dispose();
}

/// <summary>
/// Everything OddSnap needs from the system that no library does for all of them. One implementation per system, and
/// nothing else in the app asks which one it runs on.
/// </summary>
public interface IDesktop
{
    string Name { get; }

    IReadOnlyList<Monitor> Monitors { get; }
    Point PointerPosition { get; }
    PointerPicture? GetPointer();

    /// <summary>What is on the screen now. The parts outside of every monitor are black.</summary>
    Bitmap Capture(Rectangle area);

    /// <summary>False when the user first has to allow it in the settings of the system.</summary>
    bool CanCapture { get; }
    void AskToCapture();

    IReadOnlyList<DesktopWindow> GetWindows();
    nint ActiveWindow { get; }
    void Activate(nint window);

    /// <summary>The mouse goes to whatever is below.</summary>
    void SetClickThrough(nint window, bool on);

    /// <summary>Keeps a window out of pictures and recordings. False when the system can't, and it has to be hidden instead.</summary>
    bool SetExcludedFromCapture(nint window, bool excluded);

    /// <summary>Above everything, also above panels and docks, without being asked to be the active one.</summary>
    void SetAboveEverything(nint window);

    /// <summary>Calls back whenever the keys are pressed, in any program. Null when another program has them.</summary>
    IDisposable? RegisterHotkey(uint modifiers, uint key, Action pressed);

    bool IsDark { get; }
    Color? Accent { get; }
}

public static class Desktop
{
    private static IDesktop? _current;

    public static IDesktop Current
    {
        get => _current ?? throw new InvalidOperationException("The desktop is not set up yet.");
        set => _current = value;
    }
}
