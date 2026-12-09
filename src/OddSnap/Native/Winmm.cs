using System.Runtime.InteropServices;

namespace OddSnap.Native;

internal static partial class Winmm
{
    [LibraryImport("winmm.dll")]
    internal static partial uint timeBeginPeriod(uint milliseconds);

    [LibraryImport("winmm.dll")]
    internal static partial uint timeEndPeriod(uint milliseconds);
}
