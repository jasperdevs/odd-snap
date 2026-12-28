using System.Windows.Forms;

namespace OddSnap.Capture;

// The same on every system. What shows it is in CaptureFlash.Windows.cs, and in src/OddSnap.Desktop for the others.
internal static partial class CaptureFlash
{
    private const double Strength = 0.18;
    internal static readonly TimeSpan Length = TimeSpan.FromMilliseconds(110);

    private static bool IsWanted() => !UI.Motion.Disabled && RecordingForm.Current is null;

    private static bool IsWanted(Rectangle area)
        => IsWanted() && IsWanted(area, Screen.AllScreens.Select(screen => screen.Bounds), recording: false);

    /// <summary>
    /// A whole white screen is too much, whichever way it was selected: dragged from corner to corner it misses a pixel.
    /// And on some computers a window that is left out of pictures leaves a hole in a recording.
    /// </summary>
    internal static bool IsWanted(Rectangle area, IEnumerable<Rectangle> screens, bool recording)
        => !recording && area is { Width: > 0, Height: > 0 } && !screens.Any(Rectangle.Inflate(area, 2, 2).Contains);

    /// <summary>How white it is, from 0 to 1: at once, and then gone quickly at first and softly at the end.</summary>
    /// <param name="mixesLight">Windows mixes light on some screens, where white looks stronger. See DisplayWhiteLevel.</param>
    internal static double LevelAt(TimeSpan time, bool mixesLight = false)
    {
        double level = Strength * Math.Pow(Math.Clamp(1 - time / Length, 0, 1), 1.6);
        return mixesLight ? Math.Pow(level, 1.5) : level;
    }
}
