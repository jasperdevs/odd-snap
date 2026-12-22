using System.Drawing;
using OddSnap.Native;
using OddSnap.Services;
using Vortice.DXGI;
using static Vortice.DXGI.DXGI;

namespace OddSnap.Capture;

/// <param name="Handle">Windows' handle for the monitor.</param>
/// <param name="Bounds">Where it is on the desktop, in real pixels.</param>
/// <param name="IsHdr">Whether its picture has more range than a normal image and needs converting.</param>
internal sealed record DesktopMonitor(IntPtr Handle, string DeviceName, Rectangle Bounds, bool IsHdr)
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

/// <summary>The monitors as they are right now, on every graphics card.</summary>
internal static class DesktopMonitors
{
    private static readonly object Gate = new();
    private static IDXGIFactory1? _factory;
    private static List<DesktopMonitor> _monitors = [];

    /// <summary>Lets tests send a normal monitor through the HDR code.</summary>
    internal static bool TreatEveryMonitorAsHdr { get; set; }

    public static List<DesktopMonitor> HdrIntersecting(Rectangle region) => Intersecting(region).FindAll(monitor => monitor.IsHdr);

    public static List<DesktopMonitor> Intersecting(Rectangle region)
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
            AppDiagnostics.LogWarning("capture.monitors", ex.Message, ex);
            return [];
        }
    }

    private static List<DesktopMonitor> Enumerate(IDXGIFactory1 factory)
    {
        var monitors = new List<DesktopMonitor>();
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
                        Rectangle bounds = MonitorAreas.PixelBoundsOf(description.Monitor) ?? description.DesktopCoordinates;
                        monitors.Add(new DesktopMonitor(description.Monitor, description.DeviceName, bounds,
                            TreatEveryMonitorAsHdr || IsHdr(description.ColorSpace)));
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
