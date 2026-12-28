using System.Drawing;
using System.Windows.Forms;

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

/// <summary>A capture, and whether the system already put the pointer into it.</summary>
/// <param name="Picture">What was on the screen.</param>
/// <param name="PointerIncluded">True when the pointer is in <paramref name="Picture"/> and must not be drawn again.</param>
public sealed record CaptureResult(Bitmap Picture, bool PointerIncluded);

/// <summary>
/// Everything OddSnap needs from the system that no library does for all of them. One implementation per system, and
/// nothing else in the app asks which one it runs on.
/// </summary>
public interface IDesktop
{
    string Name { get; }

    IReadOnlyList<Monitor> Monitors { get; }
    Point PointerPosition { get; }
    void MovePointer(Point position);

    /// <summary>The pointer right now, or null when the system cannot tell in the moment, for example on Wayland outside of an X window.</summary>
    PointerPicture? GetPointer();

    /// <summary>What is on the screen now, and whether the pointer is already in it. The parts outside of every monitor are black.</summary>
    /// <param name="pointer">Whether to show it, for systems that draw it themselves because <see cref="GetPointer"/> can't.</param>
    CaptureResult Capture(Rectangle area, bool pointer = false);

    /// <summary>One window without anything in front of or behind it, see-through where it is. Null when the system can't.</summary>
    Bitmap? CaptureWindow(nint window);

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

    /// <summary>Out of sight until the result is disposed, for systems where <see cref="SetExcludedFromCapture"/> does nothing.</summary>
    IDisposable? MakeInvisible(IReadOnlyList<nint> windows) => null;

    /// <summary>
    /// White over a part of the screen for a moment, fading as <paramref name="level"/> says, from 0 to 1. Clicks go through
    /// it, and nobody waits for it. Nothing happens where it could not be see-through.
    /// </summary>
    /// <param name="outline">The shape of it, from the corner of the area. Null for all of the area.</param>
    /// <param name="isWindow">The area is exactly a window, which can have round corners.</param>
    /// <returns>Ends it before a picture is taken. Null when pictures leave it out anyway.</returns>
    IDisposable? Flash(Rectangle area, Point[]? outline, bool isWindow, TimeSpan length, Func<TimeSpan, double> level) => null;

    /// <summary>Above everything, also above panels and docks, without being asked to be the active one.</summary>
    void SetAboveEverything(nint window, Rectangle bounds);
    /// <summary>For small windows, before they are shown: exactly where they are put, also over a panel. They get the keyboard only with <see cref="Activate"/>.</summary>
    void SetFree(nint window) { }
    void SetBelow(nint window, nint other) { }

    /// <summary>A mouse button is down, and no window may go away now because the others would not hear of the mouse any more.</summary>
    bool KeepsWindowsForMouse => false;

    /// <summary>The window of a tip gets the mouse although it is click-through, and only gives it back once the mouse moves.</summary>
    bool TipsTakeTheMouse => false;

    /// <summary>False when windows can't be see-through. Some Linux desktops are like that.</summary>
    bool BlendsWindows => true;

    /// <summary>Whether the buttons and the menu of a window begin on the right. Where nothing is said they do so with the language.</summary>
    bool? IsRightToLeft => null;

    /// <summary>Tells the system how the language of OddSnap reads. macOS only changes that when an app starts.</summary>
    void SetDirection(bool rightToLeft) { }

    /// <summary>What <see cref="SetGlass"/> puts there.</summary>
    GlassKind Glass => GlassKind.None;

    /// <summary>All parts of a window that have glass behind them now. The window is see-through there.</summary>
    void SetGlass(nint window, IReadOnlyList<GlassArea> areas, bool dark) { }

    /// <summary>Whether the system can show a control like this in our windows by itself: a Mac can.</summary>
    bool HasControl(ControlKind kind) => false;

    /// <summary>All of its controls that a window has now. They are drawn over the window.</summary>
    void SetControls(nint window, IReadOnlyList<SystemControl> controls, bool dark) { }

    /// <summary>Opens the list that is there for this one.</summary>
    void OpenList(ISystemControlOwner owner) { }

    /// <summary>How wide the menu is that <see cref="SetMenu"/> shows, or 0 when the system has none.</summary>
    double MenuWidth => 0;

    /// <summary>The menu that a window has now. It is over the left side of the window, from the top to the bottom.</summary>
    void SetMenu(nint window, WindowMenu menu) { }

    /// <summary>The tall title bar of a Mac, for a window that draws below the window buttons itself.</summary>
    void SetTallTitleBar(nint window) { }
    /// <summary>Only these parts of the window are there. For desktops that don't blend windows.</summary>
    void SetShape(nint window, IReadOnlyList<Rectangle> parts) { }
    /// <summary>Keeps the window in front of the other one. Called before and after it is shown.</summary>
    void SetOwner(nint window, nint owner) { }

    /// <summary>The shadow of the system around what can be seen of a window without a frame.</summary>
    void AddShadow(nint window) { }

    /// <summary>How wide the shadow is that a window has drawn around itself, so that it is not taken for a part of it.</summary>
    void SetShadow(nint window, int width) { }

    /// <summary>The buttons in title bars, those for the left side before the colon.</summary>
    string WindowButtons => ":minimize,maximize,close";

    /// <summary>Calls back whenever the keys are pressed, in any program. Null when another program has them.</summary>
    /// <param name="name">What it does, for systems that show the user a list of them. Without one it is only for a moment.</param>
    IDisposable? RegisterHotkey(uint modifiers, uint key, Action pressed, string? name = null);

    /// <summary>
    /// Tells about every click and key while it is kept, in any program, for showing them in a recording. The text is what
    /// the key types. Null when the system does not allow it.
    /// </summary>
    IDisposable? WatchInput(Action<Point, MouseButtons, bool> mouse, Action<uint, uint, string?> key);

    /// <summary>Whether a key is held right now. Counts keys like Windows does.</summary>
    bool IsKeyDown(uint key);

    /// <summary>Whether <see cref="ScrollWheel"/> reaches other programs.</summary>
    bool CanScrollWheel { get; }

    /// <summary>Turns the mouse wheel over whatever is under the pointer: 120 is one notch, negative is down. Less than a notch adds up.</summary>
    void ScrollWheel(int amount);

    /// <summary>For many pictures of the same area in a row.</summary>
    /// <param name="pointer">Whether the pointer should be in them, see <see cref="IScreenStream.HasPointer"/>.</param>
    IScreenStream OpenStream(Rectangle area, bool pointer);

    /// <summary>Asks for what the next <see cref="OpenStream"/> needs, while none of our windows are in the way of the question.</summary>
    void PrepareRecording(bool pointer) { }
    /// <summary>There will be no recording after <see cref="PrepareRecording"/>. Does nothing once it has started.</summary>
    void CancelRecording() { }

    /// <summary>What a program says it consists of around this point, the largest first. Empty when it says nothing.</summary>
    IReadOnlyList<Rectangle> GetWindowParts(nint window, Point point);

    /// <summary>The screen stays on until this is disposed.</summary>
    IDisposable KeepAwake(string reason);

    void MoveToTrash(string path);

    /// <summary>Opens the folder of a file and selects the file there.</summary>
    void ShowInFolder(string path);

    /// <summary>A message in the notifications of the system, without a sound.</summary>
    void Notify(string title, string text);

    /// <summary>The picture behind the desktop, or null for a plain color.</summary>
    string? WallpaperPath { get; }

    /// <summary>
    /// Whether it can be read without a question. macOS asks first when the picture is one of the user's own files, and
    /// the app stands still until that is answered.
    /// </summary>
    bool CanReadWallpaper => WallpaperPath is not null;

    /// <summary>
    /// The system's own picture for an icon of the app, or null when it has none. The icon is a character of Windows' icon
    /// font, or the name of a tool. How large it is follows from the text beside it, and only how see-through it is counts.
    /// </summary>
    Bitmap? GetIcon(string icon, bool filled, float textSize) => null;

    /// <summary>How much memory is there only for OddSnap, in bytes.</summary>
    long MemoryInUse => Environment.WorkingSet;
    /// <summary>Gives memory that was freed, but kept for the next time, back to the system.</summary>
    void GiveBackMemory() { }

    /// <summary>The user turned animations off for the whole system.</summary>
    bool ReducesMotion { get; }

    bool IsDark { get; }
    Color? Accent { get; }

    /// <summary>The user switched between light and dark, or chose another color. Raised on any thread.</summary>
    event Action? LookChanged;
}

public interface IScreenStream : IDisposable
{
    /// <summary>Writes what is on the screen now into a picture of the size of the area.</summary>
    void CopyTo(Bitmap target);

    /// <summary>The system has already put the pointer into the pictures.</summary>
    bool HasPointer { get; }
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
