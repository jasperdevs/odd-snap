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
/// which is smoother than copying the screen, and the only way to get HDR colors right. Notices by itself when
/// HDR is switched on or off, or the SDR brightness changes, while it runs.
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

    /// <summary>True when every pixel of the region comes from here, so reading the screen the normal way is wasted.</summary>
    public bool CoversRegion { get; private set; }

    /// <summary>Writes the newest pictures over the matching parts of <paramref name="bitmap"/>.</summary>
    public void CopyTo(Bitmap bitmap)
    {
        if (Stopwatch.GetElapsedTime(_lastRefresh) >= RefreshInterval)
            Refresh();

        foreach (var source in _sources)
        {
            source.Update();
            source.CopyTo(bitmap, _region);
        }

        UpdateCoverage();
    }

    private void Refresh()
    {
        _lastRefresh = Stopwatch.GetTimestamp();
        // Windows 10 marks the monitor with a border while it is read this way, so there only HDR is worth it.
        var monitors = ScreenCapture.HdrCaptureCompatibleMode || !MonitorFrameStream.IsSupported ? []
            : DesktopMonitors.Intersecting(_region).FindAll(monitor => monitor.IsHdr || MonitorFrameStream.CanHideBorder);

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
                _sources.Add(new Source(_device, _context!, monitor, Rectangle.Intersect(monitor.Bounds, _region)));
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogWarning("capture.stream", ex.Message, ex);
            }
        }

        UpdateCoverage();
    }

    private void UpdateCoverage() =>
        CoversRegion = _sources.Sum(source => source.HasPicture ? (long)source.Part.Width * source.Part.Height : 0) ==
            (long)_region.Width * _region.Height;

    public void Dispose()
    {
        foreach (var source in _sources)
            source.Dispose();
        _sources.Clear();
        _context?.Dispose();
        _device?.Dispose();
    }

    /// <summary>One monitor. Windows only sends a picture when something changed, so the last one is kept.</summary>
    private sealed class Source : IDisposable
    {
        private readonly ID3D11DeviceContext _context;
        private readonly MonitorFrameStream _stream;
        private readonly HdrToneMapper? _toneMapper;
        private readonly ID3D11Texture2D? _readable;
        private readonly byte[] _pixels;
        private float _white = 1f;

        public Source(ID3D11Device device, ID3D11DeviceContext context, DesktopMonitor monitor, Rectangle part)
        {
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
                _stream = new MonitorFrameStream(device, monitor.Handle, monitor.IsHdr);
                if (_stream.WaitForFrame(FirstFrameTimeout))
                    Update();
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

        public void Update() => _stream.TryUseNewest(Read);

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
                for (int row = 0; row < Part.Height; row++)
                    Marshal.Copy(_pixels, row * rowBytes, data.Scan0 + row * data.Stride, rowBytes);
            }
            finally { bitmap.UnlockBits(data); }
        }

        public void Dispose()
        {
            _stream?.Dispose();
            _toneMapper?.Dispose();
            _readable?.Dispose();
        }
    }
}
