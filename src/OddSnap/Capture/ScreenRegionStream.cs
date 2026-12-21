using System.Diagnostics;
using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using OddSnap.Services;
using Vortice.Direct3D11;
using Vortice.DXGI;

namespace OddSnap.Capture;

/// <summary>
/// Keeps reading the part of the screen a recording needs. Windows hands over each new picture as it is drawn,
/// which is much faster than copying the screen, and Windows' capture service is the only way to get HDR colors
/// right. Notices by itself when HDR is switched on or off, or the SDR brightness changes, while it runs.
/// </summary>
internal sealed class ScreenRegionStream : IDisposable
{
    private static readonly TimeSpan FirstFrameTimeout = TimeSpan.FromMilliseconds(500);
    private static readonly TimeSpan RefreshInterval = TimeSpan.FromSeconds(1);

    private readonly Rectangle _region;
    private readonly List<Source> _sources = [];
    private ID3D11Device? _device;
    private ID3D11DeviceContext? _context;
    private long _lastRefresh;

    public ScreenRegionStream(Rectangle region)
    {
        _region = region;
        Refresh();
    }

    /// <summary>Check coverage after updating. A lost monitor needs the fallback in this same frame.</summary>
    public bool Update()
    {
        if (Stopwatch.GetElapsedTime(_lastRefresh) >= RefreshInterval)
            Refresh();

        long covered = 0;
        foreach (var source in _sources)
        {
            source.Update();
            if (source.HasPicture)
                covered += (long)source.Part.Width * source.Part.Height;
        }
        return covered == (long)_region.Width * _region.Height;
    }

    public void CopyTo(Bitmap bitmap)
    {
        foreach (var source in _sources)
            source.CopyTo(bitmap, _region);
    }

    private void Refresh()
    {
        _lastRefresh = Stopwatch.GetTimestamp();
        var monitors = ScreenCapture.HdrCaptureCompatibleMode ? []
            : DesktopMonitors.Intersecting(_region).FindAll(monitor => !monitor.IsHdr || MonitorFrameStream.IsSupported);

        foreach (var gone in _sources.FindAll(source => !monitors.Contains(source.Monitor)))
        {
            _sources.Remove(gone);
            gone.Dispose();
        }

        foreach (var monitor in monitors)
        {
            if (_sources.Find(source => source.Monitor == monitor) is { } known)
            {
                known.RefreshWhite();
                continue;
            }

            try
            {
                if (_device is null)
                    (_device, _context) = DxgiScreenCapture.CreateDevice();
                _sources.Add(new Source(_device, _context!, monitor, Rectangle.Intersect(monitor.Bounds, _region), UsesCaptureService(monitor)));
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogWarning("capture.stream", ex.Message, ex);
            }
        }
    }

    /// <summary>
    /// Windows' capture service draws a yellow border around the monitor on Windows 10, so there it is only used for
    /// HDR. Elsewhere desktop duplication hands over new pictures just as well, without a border.
    /// </summary>
    internal static bool CaptureServiceWithoutBorder { get; set; } = MonitorFrameStream.CanHideBorder;

    private static bool UsesCaptureService(DesktopMonitor monitor) => monitor.IsHdr || CaptureServiceWithoutBorder;

    public void Dispose()
    {
        foreach (var source in _sources)
            source.Dispose();
        _sources.Clear();
        if (_device is not null && _context is not null)
            DxgiScreenCapture.Release(_device, _context);
        (_device, _context) = (null, null);
    }

    /// <summary>One monitor. Windows only sends a picture when something changed, so the last one is kept.</summary>
    private sealed class Source : IDisposable
    {
        private readonly ID3D11Device _device;
        private readonly ID3D11DeviceContext _context;
        private readonly MonitorFrameStream? _stream;
        private readonly IDXGIOutput1? _output;
        private IDXGIOutputDuplication? _duplication;
        private readonly HdrToneMapper? _toneMapper;
        private readonly ID3D11Texture2D? _readable;
        private readonly byte[] _pixels;
        private float _white = 1f;

        public Source(ID3D11Device device, ID3D11DeviceContext context, DesktopMonitor monitor, Rectangle part, bool captureService)
        {
            _device = device;
            _context = context;
            Monitor = monitor;
            Part = part;
            RefreshWhite();
            _pixels = new byte[part.Width * part.Height * 4];
            try
            {
                if (monitor.IsHdr)
                    _toneMapper = new HdrToneMapper(device, context);
                else
                    _readable = DxgiScreenCapture.CreateStagingTexture(device, part.Width, part.Height);
                if (captureService)
                {
                    _stream = new MonitorFrameStream(device, monitor.Handle, monitor.IsHdr);
                    if (_stream.WaitForFrame(FirstFrameTimeout))
                        Update();
                }
                else
                {
                    _output = FindOutput(device, monitor.Handle);
                    Duplicate(FirstFrameTimeout);
                }
            }
            catch
            {
                Dispose();
                throw;
            }
        }

        public DesktopMonitor Monitor { get; }
        public Rectangle Part { get; }
        public bool HasPicture { get; private set; }

        public void RefreshWhite()
        {
            if (Monitor.IsHdr)
                _white = Monitor.ReadWhite();
        }

        public void Update()
        {
            if (_stream is not null)
                _stream.TryUseNewest(Read);
            else
                Duplicate(TimeSpan.Zero);
        }

        private void Duplicate(TimeSpan wait)
        {
            try
            {
                _duplication ??= _output!.DuplicateOutput(_device);
                var result = _duplication.AcquireNextFrame((uint)wait.TotalMilliseconds, out var frame, out var resource);
                if (result == Vortice.DXGI.ResultCode.WaitTimeout)
                    return; // nothing changed
                result.CheckError();
                try
                {
                    // Only the pointer moved: the picture is the same.
                    if (frame.LastPresentTime != 0 || !HasPicture)
                    {
                        using var texture = resource.QueryInterface<ID3D11Texture2D>();
                        Read(texture);
                    }
                }
                finally
                {
                    resource.Dispose();
                    _duplication.ReleaseFrame();
                }
            }
            catch (SharpGen.Runtime.SharpGenException ex)
            {
                // The screen was locked, changed mode, or showed a secure dialog. Until it can be read again,
                // the screen is copied the normal way, and a stale picture is never kept.
                AppDiagnostics.LogWarning("capture.stream-duplication", ex.Message, ex);
                _duplication?.Dispose();
                _duplication = null;
                HasPicture = false;
            }
        }

        private static IDXGIOutput1 FindOutput(ID3D11Device device, IntPtr monitor)
        {
            using var dxgi = device.QueryInterface<IDXGIDevice>();
            using var adapter = dxgi.GetAdapter();
            for (uint index = 0; adapter.EnumOutputs(index, out IDXGIOutput output).Success; index++)
            {
                using (output)
                {
                    if (output.Description.Monitor == monitor)
                        return output.QueryInterface<IDXGIOutput1>();
                }
            }

            throw new InvalidOperationException("The monitor is not on the graphics card used for recording.");
        }

        private unsafe void Read(ID3D11Texture2D frame)
        {
            fixed (byte* pixels = _pixels)
            {
                if (_toneMapper is not null)
                {
                    _toneMapper.Render(frame, ModeRotation.Identity, Monitor.Bounds, Part, _white, (IntPtr)pixels, Part.Width * 4);
                }
                else
                {
                    // Windows describes a monitor with another display scale in other pixels. Copying the screen handles that.
                    if (frame.Description.Width != Monitor.Bounds.Width || frame.Description.Height != Monitor.Bounds.Height)
                        return;

                    int x = Part.X - Monitor.Bounds.X, y = Part.Y - Monitor.Bounds.Y;
                    _context.CopySubresourceRegion(_readable!, 0, 0, 0, 0, frame, 0, new Vortice.Mathematics.Box(x, y, 0, x + Part.Width, y + Part.Height, 1));
                    var map = _context.Map(_readable!, 0, MapMode.Read, Vortice.Direct3D11.MapFlags.None);
                    try
                    {
                        int rowBytes = Part.Width * 4;
                        for (int row = 0; row < Part.Height; row++)
                            Buffer.MemoryCopy((byte*)map.DataPointer + row * (long)map.RowPitch, pixels + row * rowBytes, rowBytes, rowBytes);
                    }
                    finally { _context.Unmap(_readable!, 0); }
                }
            }

            HasPicture = true;
        }

        public void CopyTo(Bitmap bitmap, Rectangle region)
        {
            if (!HasPicture)
                return;

            var data = bitmap.LockBits(new Rectangle(Part.X - region.X, Part.Y - region.Y, Part.Width, Part.Height),
                ImageLockMode.WriteOnly, PixelFormat.Format32bppArgb);
            try
            {
                int rowBytes = Part.Width * 4;
                if (rowBytes == data.Stride)
                    Marshal.Copy(_pixels, 0, data.Scan0, _pixels.Length);
                else
                    for (int row = 0; row < Part.Height; row++)
                        Marshal.Copy(_pixels, row * rowBytes, data.Scan0 + row * data.Stride, rowBytes);
            }
            finally { bitmap.UnlockBits(data); }
        }

        public void Dispose()
        {
            _stream?.Dispose();
            _duplication?.Dispose();
            _output?.Dispose();
            _toneMapper?.Dispose();
            _readable?.Dispose();
        }
    }
}
