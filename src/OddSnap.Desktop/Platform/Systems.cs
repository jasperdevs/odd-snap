using OddSnap.Toolkit;

namespace OddSnap.Platform;

/// <summary>The only place that asks which system this is, to choose what does everything that is different there.</summary>
internal static class Systems
{
    public static IDesktop Open() => OperatingSystem.IsMacOS() ? new Mac.MacDesktop() : OperatingSystem.IsLinux() ? new Linux.LinuxDesktop()
        : throw new PlatformNotSupportedException("This is OddSnap for Linux and macOS. The one for Windows is in src/OddSnap.");
}
