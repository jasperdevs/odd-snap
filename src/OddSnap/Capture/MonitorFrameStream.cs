using System.Runtime.InteropServices;
using OddSnap.Native;
using Vortice.Direct3D11;
using Vortice.DXGI;
using Windows.Graphics.Capture;
using Windows.Graphics.DirectX;
using Windows.Graphics.DirectX.Direct3D11;
using WinRT;

namespace OddSnap.Capture;

/// <summary>
/// Pictures of a monitor, with its full HDR range if wanted, through Windows' own capture service. Unlike desktop
/// duplication it always delivers the current image, also when a video draws straight to the screen.
/// </summary>
internal sealed class MonitorFrameStream : IDisposable
{
    private readonly IDirect3DDevice _direct3D;
    private readonly Direct3D11CaptureFramePool _pool;
    private readonly GraphicsCaptureSession _session;
    private readonly ManualResetEventSlim _arrived = new();

    /// <param name="hdr">Keep the full range, as half floats. Otherwise the pictures are plain BGRA.</param>
    public MonitorFrameStream(ID3D11Device device, IntPtr monitor, bool hdr) : this(device, monitor, hdr, window: false)
    {
    }

    /// <summary>Pictures of one window alone, see-through where it has no pixels, like in its rounded corners.</summary>
    public static MonitorFrameStream OfWindow(ID3D11Device device, IntPtr window) => new(device, window, hdr: false, window: true);

    private MonitorFrameStream(ID3D11Device device, IntPtr handle, bool hdr, bool window)
    {
        _direct3D = CreateDirect3DDevice(device);
        var item = CreateItem(handle, window);
        _pool = Direct3D11CaptureFramePool.CreateFreeThreaded(_direct3D, hdr ? DirectXPixelFormat.R16G16B16A16Float : DirectXPixelFormat.B8G8R8A8UIntNormalized, 2, item.Size);
        _session = _pool.CreateCaptureSession(item);
        // Windows holds on to this handler. If it held this object in turn, neither would ever be freed, and every
        // captured window would keep a picture of the screen in memory.
        var arrived = _arrived;
        _pool.FrameArrived += (_, _) =>
        {
            try { arrived.Set(); }
            catch (ObjectDisposedException) { } // a late frame while closing
        };

        HideCursorAndBorder(_session);
        _session.StartCapture();
    }

    public static bool IsSupported => OperatingSystem.IsWindowsVersionAtLeast(10, 0, 18362) && GraphicsCaptureSession.IsSupported();

    /// <summary>Windows 11 can read the screen without drawing a yellow border around it.</summary>
    public static bool CanHideBorder { get; } = IsSupported &&
        Windows.Foundation.Metadata.ApiInformation.IsPropertyPresent("Windows.Graphics.Capture.GraphicsCaptureSession", "IsBorderRequired");

    public bool WaitForFrame(TimeSpan timeout) => _arrived.Wait(timeout);

    /// <param name="use">Called with the picture, which is only valid during the call.</param>
    /// <returns>False when nothing on the monitor changed since the last call.</returns>
    public bool TryUseNewest(Action<ID3D11Texture2D> use)
    {
        Direct3D11CaptureFrame? newest = null;
        while (_pool.TryGetNextFrame() is { } frame)
        {
            newest?.Dispose();
            newest = frame;
        }

        if (newest is null)
            return false;

        using (newest)
        using (var texture = GetTexture(newest.Surface))
            use(texture);
        return true;
    }

    public void Dispose()
    {
        _session.Dispose();
        _pool.Dispose();
        _direct3D.Dispose();
        _arrived.Dispose();
    }

    private static void HideCursorAndBorder(GraphicsCaptureSession session)
    {
        if (OperatingSystem.IsWindowsVersionAtLeast(10, 0, 19041))
            session.IsCursorCaptureEnabled = false;

        // Windows 11 can leave out the yellow border. The property is newer than the SDK used here.
        try
        {
            if (CanHideBorder)
                session.As<IGraphicsCaptureSession3>().SetIsBorderRequired(0);
        }
        catch (Exception ex) when (ex is COMException or InvalidCastException or UnauthorizedAccessException)
        {
            // Then Windows marks the monitor while it is being read.
        }
    }

    private static GraphicsCaptureItem CreateItem(IntPtr handle, bool window)
    {
        var factory = ActivationFactory.Get("Windows.Graphics.Capture.GraphicsCaptureItem");
        var interop = factory.AsInterface<IGraphicsCaptureItemInterop>();
        var itemId = new Guid("79C3F95B-31F7-4EC2-A464-632EF5D30760"); // IGraphicsCaptureItem
        var pointer = window ? interop.CreateForWindow(handle, ref itemId) : interop.CreateForMonitor(handle, ref itemId);
        try { return GraphicsCaptureItem.FromAbi(pointer); }
        finally { Marshal.Release(pointer); }
    }

    private static IDirect3DDevice CreateDirect3DDevice(ID3D11Device device)
    {
        using var dxgi = device.QueryInterface<IDXGIDevice>();
        Marshal.ThrowExceptionForHR(CreateDirect3D11DeviceFromDXGIDevice(dxgi.NativePointer, out var pointer));
        try { return MarshalInterface<IDirect3DDevice>.FromAbi(pointer); }
        finally { Marshal.Release(pointer); }
    }

    private static ID3D11Texture2D GetTexture(IDirect3DSurface surface)
    {
        var textureId = typeof(ID3D11Texture2D).GUID;
        return new ID3D11Texture2D(surface.As<IDirect3DDxgiInterfaceAccess>().GetInterface(ref textureId));
    }

    [DllImport("d3d11.dll", ExactSpelling = true)]
    private static extern int CreateDirect3D11DeviceFromDXGIDevice(IntPtr dxgiDevice, out IntPtr graphicsDevice);

    [ComImport, Guid("3628E81B-3CAC-4C60-B7F4-23CE0E0C3356"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IGraphicsCaptureItemInterop
    {
        IntPtr CreateForWindow(IntPtr window, ref Guid interfaceId);
        IntPtr CreateForMonitor(IntPtr monitor, ref Guid interfaceId);
    }

    [ComImport, Guid("A9B3D012-3DF2-4EE3-B8D1-8695F457D3C1"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IDirect3DDxgiInterfaceAccess
    {
        IntPtr GetInterface(ref Guid interfaceId);
    }

    [ComImport, Guid("F2CDD966-22AE-5EA1-9596-3A289344C3BE"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IGraphicsCaptureSession3
    {
        // IInspectable comes first in the table.
        void GetIids();
        void GetRuntimeClassName();
        void GetTrustLevel();
        byte GetIsBorderRequired();
        void SetIsBorderRequired(byte value);
    }
}
