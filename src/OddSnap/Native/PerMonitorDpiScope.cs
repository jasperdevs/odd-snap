using System.Runtime.InteropServices;

namespace OddSnap.Native;

/// <summary>
/// Makes the current thread per-monitor DPI aware until disposed. Windows refuses some calls without it,
/// and OddSnap as a whole is system DPI aware.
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
