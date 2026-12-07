using System.Drawing;
using OddSnap.Native;
using OddSnap.Services;
using Vortice.DXGI;
using static Vortice.DXGI.DXGI;

namespace OddSnap.Capture;

/// <param name="Handle">Windows' handle for the monitor.</param>
/// <param name="Bounds">Where it is on the desktop.</param>
internal sealed record HdrMonitor(IntPtr Handle, string DeviceName, Rectangle Bounds)
{
    // Windows' own default, for the rare display that does not say.
    private const float UsualWhite = 2.5f;

    /// <summary>How bright paper white is, in multiples of 80 nits. Follows the SDR brightness slider in Windows.</summary>
    public float ReadWhite()
    {
        try
        {
            return DisplayWhiteLevel.GetScale(DeviceName);
        }
        catch (InvalidOperationException ex)
        {
            AppDiagnostics.LogWarning("capture.hdr-white-level", ex.Message, ex);
            return UsualWhite;
        }
    }
}

/// <summary>Which monitors show HDR right now, on every graphics card.</summary>
internal static class HdrMonitors
{
    private static readonly object Gate = new();
    private static IDXGIFactory1? _factory;
    private static List<HdrMonitor> _monitors = [];

    /// <summary>Lets tests send a normal monitor through the HDR code.</summary>
    internal static bool TreatEveryMonitorAsHdr { get; set; }

    public static List<HdrMonitor> Intersecting(Rectangle region)
    {
        try
        {
            lock (Gate)
            {
                // Windows never updates what a factory knows, so one from before HDR was turned on keeps saying it is off.
                if (_factory is null || !_factory.IsCurrent)
                {
                    _factory?.Dispose();
                    _factory = null;
                    _factory = CreateDXGIFactory1<IDXGIFactory1>();
                    _monitors = Enumerate(_factory);
                }

                return _monitors.FindAll(monitor => Rectangle.Intersect(region, monitor.Bounds) is { Width: > 0, Height: > 0 });
            }
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("capture.hdr-detection", ex.Message, ex);
            return [];
        }
    }

    private static List<HdrMonitor> Enumerate(IDXGIFactory1 factory)
    {
        var monitors = new List<HdrMonitor>();
        for (uint a = 0; factory.EnumAdapters1(a, out IDXGIAdapter1 adapter).Success; a++)
        {
            using (adapter)
            {
                for (uint o = 0; adapter.EnumOutputs(o, out IDXGIOutput output).Success; o++)
                {
                    using (output)
                    using (var output6 = output.QueryInterfaceOrNull<IDXGIOutput6>())
                    {
                        if (output6 is null)
                            continue;

                        var description = output6.Description1;
                        if (TreatEveryMonitorAsHdr || IsHdr(description.ColorSpace))
                        {
                            var r = description.DesktopCoordinates;
                            monitors.Add(new HdrMonitor(description.Monitor, description.DeviceName, Rectangle.FromLTRB(r.Left, r.Top, r.Right, r.Bottom)));
                        }
                    }
                }
            }
        }

        return monitors;
    }

    /// <summary>Everything except the plain sRGB desktop needs converting.</summary>
    internal static bool IsHdr(ColorSpaceType colorSpace) => colorSpace != ColorSpaceType.RgbFullG22NoneP709;

    internal static void Reset()
    {
        lock (Gate)
        {
            _factory?.Dispose();
            _factory = null;
            _monitors = [];
        }
    }
}
