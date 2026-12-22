using System.Runtime.InteropServices;

namespace OddSnap.Native;

internal static partial class Kernel32
{
    internal const uint SEM_FAILCRITICALERRORS = 0x0001;
    internal const uint SEM_NOGPFAULTERRORBOX = 0x0002;
    internal const uint SEM_NOOPENFILEERRORBOX = 0x8000;

    [LibraryImport("kernel32.dll")]
    internal static partial uint SetErrorMode(uint uMode);

    private const uint ES_SYSTEM_REQUIRED = 0x00000001;
    private const uint ES_DISPLAY_REQUIRED = 0x00000002;
    private const uint ES_CONTINUOUS = 0x80000000;

    [LibraryImport("kernel32.dll")]
    private static partial uint SetThreadExecutionState(uint esFlags);

    /// <summary>
    /// Keeps the PC and its screen on until disposed, as a video player does. Belongs to the calling thread, so
    /// dispose it there.
    /// </summary>
    internal static IDisposable KeepAwake()
    {
        SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED);
        return new AwakeScope();
    }

    private sealed class AwakeScope : IDisposable
    {
        public void Dispose() => SetThreadExecutionState(ES_CONTINUOUS);
    }

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    internal static extern IntPtr GetModuleHandle(string? lpModuleName);
}
