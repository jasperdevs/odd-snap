using System.Runtime.InteropServices;

namespace OddSnap.Native;

internal static unsafe class DisplayWhiteLevel
{
    // Query the active display paths so a GDI source name can be matched to its display target.
    private const uint OnlyActivePaths = 2;

    public static float GetScale(string deviceName)
    {
        var white = new SdrWhiteLevel { Header = new(11, sizeof(SdrWhiteLevel), FindTarget(deviceName)), Level = 0 };
        if (DisplayConfigGetDeviceInfo(&white.Header) == 0 && white.Level > 0)
            return white.Level / 1000f; // Windows reports a multiplier of 80 nits in thousandths.
        throw new InvalidOperationException("Cannot read the display's SDR white level.");
    }

    /// <summary>
    /// Whether Windows mixes light on this display, not the values of the colors: with HDR, and with automatic color management,
    /// where the display still calls itself a normal one. White that is let through partly looks brighter there.
    /// </summary>
    public static bool MixesLight(string deviceName)
    {
        const uint Enabled = 2, WideColorEnforced = 4;
        var color = new AdvancedColorInfo { Header = new(9, sizeof(AdvancedColorInfo), FindTarget(deviceName)), Flags = 0, Encoding = 0, BitsPerChannel = 0 };
        return DisplayConfigGetDeviceInfo(&color.Header) == 0 && (color.Flags & (Enabled | WideColorEnforced)) != 0;
    }

    private static Endpoint FindTarget(string deviceName)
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

            return path.Target;
        }
        throw new InvalidOperationException("The display is not there.");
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
    private struct AdvancedColorInfo { public Header Header; public uint Flags, Encoding, BitsPerChannel; }

    [DllImport("user32.dll")]
    private static extern int GetDisplayConfigBufferSizes(uint flags, out uint paths, out uint modes);
    [DllImport("user32.dll")]
    private static extern int QueryDisplayConfig(uint flags, ref uint pathCount, [Out] DisplayPath[] paths,
        ref uint modeCount, [Out] DisplayMode[] modes, nint topology);
    [DllImport("user32.dll")]
    private static extern int DisplayConfigGetDeviceInfo(Header* request);
}
