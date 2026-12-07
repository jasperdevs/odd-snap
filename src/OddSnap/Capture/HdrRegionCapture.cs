using System.Diagnostics;
using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using OddSnap.Services;
using Vortice.Direct3D11;
using Vortice.DXGI;

namespace OddSnap.Capture;

/// <summary>
/// Keeps reading the HDR monitors under a region, for recordings and scrolling capture. Notices by itself when
/// HDR is switched on or off, or the SDR brightness changes, while it runs.
/// </summary>
internal sealed class HdrRegionCapture : IDisposable
{
    private static readonly TimeSpan FirstFrameTimeout = TimeSpan.FromMilliseconds(500);
    private static readonly TimeSpan RefreshInterval = TimeSpan.FromSeconds(1);

    private readonly Rectangle _region;
    private readonly List<Source> _sources = [];
    private ID3D11Device? _device;
    private ID3D11DeviceContext? _context;
    private long _lastRefresh;

    public HdrRegionCapture(Rectangle region)
    {
        _region = region;
        Refresh();
    }

    /// <summary>True when every pixel of the region comes from here, so reading the screen the normal way is wasted.</summary>
    public bool CoversRegion { get; private set; }

    /// <summary>Writes the newest HDR pictures over the matching parts of <paramref name="bitmap"/>.</summary>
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
        var monitors = ScreenCapture.HdrCaptureCompatibleMode || !MonitorFrameStream.IsSupported ? [] : HdrMonitors.Intersecting(_region);

        foreach (var gone in _sources.FindAll(source => !monitors.Contains(source.Monitor)))
        {
            _sources.Remove(gone);
            gone.Dispose();
        }

        foreach (var monitor in monitors)
        {
            if (_sources.Find(source => source.Monitor == monitor) is { } known)
            {
                known.White = monitor.ReadWhite();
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
                AppDiagnostics.LogWarning("capture.hdr-stream", ex.Message, ex);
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
        private readonly MonitorFrameStream _stream;
        private readonly HdrToneMapper _toneMapper;
        private readonly byte[] _pixels;

        public Source(ID3D11Device device, ID3D11DeviceContext context, HdrMonitor monitor, Rectangle part)
        {
            Monitor = monitor;
            Part = part;
            White = monitor.ReadWhite();
            _pixels = new byte[part.Width * part.Height * 4];
            _toneMapper = new HdrToneMapper(device, context);
            try
            {
                _stream = new MonitorFrameStream(device, monitor.Handle);
                if (_stream.WaitForFrame(FirstFrameTimeout))
                    Update();
            }
            catch
            {
                _stream?.Dispose();
                _toneMapper.Dispose();
                throw;
            }
        }

        public HdrMonitor Monitor { get; }
        public Rectangle Part { get; }
        public float White { get; set; }
        public bool HasPicture { get; private set; }

        public unsafe void Update()
        {
            fixed (byte* pixels = _pixels)
            {
                var target = (IntPtr)pixels;
                if (_stream.TryUseNewest(frame => _toneMapper.Render(frame, ModeRotation.Identity, Monitor.Bounds, Part, White, target, Part.Width * 4)))
                    HasPicture = true;
            }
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
            _stream.Dispose();
            _toneMapper.Dispose();
        }
    }
}
