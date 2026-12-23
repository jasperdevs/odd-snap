using System.Runtime.InteropServices;

namespace OddSnap.Native;

/// <summary>
/// Makes the current thread per-monitor DPI aware until disposed, so Windows gives and takes real screen pixels.
/// OddSnap as a whole asks for that in app.manifest, but someone can turn it off for a program in its compatibility
/// settings, and Windows would then stretch what is captured. So everything that captures still runs in this: the threads
/// of the overlays and recorders, and <see cref="Capture.ScreenCapture"/>. Windows made in it keep it.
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
