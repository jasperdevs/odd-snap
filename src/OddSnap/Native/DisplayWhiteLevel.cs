using System.Runtime.InteropServices;

namespace OddSnap.Native;

internal static unsafe class DisplayWhiteLevel
{
    // Query the active display paths so a GDI source name can be matched to its display target.
    private const uint OnlyActivePaths = 2;

    public static float GetScale(string deviceName)
    {
        if (GetDisplayConfigBufferSizes(OnlyActivePaths, out uint pathCount, out uint modeCount) != 0)
            throw new InvalidOperationException("Cannot enumerate active displays.");

        var paths = new DisplayPath[pathCount];
        var modes = new DisplayMode[modeCount];
        if (QueryDisplayConfig(OnlyActivePaths, ref pathCount, paths, ref modeCount, modes, 0) != 0)
            throw new InvalidOperationException("Display configuration changed during capture.");

        for (int i = 0; i < pathCount; i++)
        {
            var path = paths[i];
            var source = new SourceName { Header = new(1, sizeof(SourceName), path.Source) };
            if (DisplayConfigGetDeviceInfo(&source.Header) != 0 ||
                !string.Equals(new string(source.Name), deviceName, StringComparison.OrdinalIgnoreCase))
                continue;

            var white = new SdrWhiteLevel { Header = new(11, sizeof(SdrWhiteLevel), path.Target), Level = 0 };
            if (DisplayConfigGetDeviceInfo(&white.Header) == 0 && white.Level > 0)
                return white.Level / 1000f; // Windows reports a multiplier of 80 nits in thousandths.
        }
        throw new InvalidOperationException("Cannot read the display's SDR white level.");
    }

    [StructLayout(LayoutKind.Sequential, Pack = 4)]
    private struct Endpoint { public long Adapter; public uint Id; }

    // DISPLAYCONFIG_PATH_INFO and DISPLAYCONFIG_MODE_INFO use 4-byte aligned LUIDs.
    [StructLayout(LayoutKind.Explicit, Size = 72)]
    private struct DisplayPath
    {
        [FieldOffset(0)] public Endpoint Source;
        [FieldOffset(20)] public Endpoint Target;
    }

    [StructLayout(LayoutKind.Explicit, Size = 64)]
    private struct DisplayMode { }

    [StructLayout(LayoutKind.Sequential, Pack = 4)]
    private struct Header(uint type, int size, Endpoint endpoint)
    {
        public uint Type = type;
        public int Size = size;
        public Endpoint Endpoint = endpoint;
    }

    private struct SourceName { public Header Header; public fixed char Name[32]; }
    private struct SdrWhiteLevel { public Header Header; public uint Level; }

    [DllImport("user32.dll")]
    private static extern int GetDisplayConfigBufferSizes(uint flags, out uint paths, out uint modes);
    [DllImport("user32.dll")]
    private static extern int QueryDisplayConfig(uint flags, ref uint pathCount, [Out] DisplayPath[] paths,
        ref uint modeCount, [Out] DisplayMode[] modes, nint topology);
    [DllImport("user32.dll")]
    private static extern int DisplayConfigGetDeviceInfo(Header* request);
}
