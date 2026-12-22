using System.Runtime.InteropServices;

namespace OddSnap.Native;

/// <summary>
/// Makes the current thread per-monitor DPI aware until disposed, so Windows gives and takes real screen pixels.
/// OddSnap as a whole is system DPI aware: on a monitor whose scaling differs from the main one, Windows converts
/// coordinates and stretches windows and pictures, which is right for its WPF windows but not for capturing.
/// Everything that captures runs in this: the threads of the overlays and recorders, and <see cref="Capture.ScreenCapture"/>.
/// Windows made in it keep it. Never hand coordinates from inside to a WPF window, or the other way round.
/// </summary>
internal readonly partial struct PerMonitorDpiScope : IDisposable
{
    private const nint PerMonitorAwareV2 = -4;
    private readonly nint _previous;

    public PerMonitorDpiScope() => _previous = SetThreadDpiAwarenessContext(PerMonitorAwareV2);

    public void Dispose()
    {
        if (_previous != 0)
            SetThreadDpiAwarenessContext(_previous);
    }

    [LibraryImport("user32.dll")]
    private static partial nint SetThreadDpiAwarenessContext(nint context);
}
