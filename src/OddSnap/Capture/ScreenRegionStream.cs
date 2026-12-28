using System.Diagnostics;
using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using OddSnap.Services;
using Vortice.Direct3D;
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

    /// <summary>Lets tests record a picture they draw themselves instead of the screen. Null everywhere else.</summary>
    internal static SyntheticMonitor? Synthetic { get; set; }

    /// <param name="Next">Gets the device, and gives the monitor's next picture, or null when it is still the same.</param>
    /// <param name="OnConvert">Called before every step on the graphics card, to make one fail.</param>
    internal sealed record SyntheticMonitor(Rectangle Bounds, Func<ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D?> Next, DriverType Driver = DriverType.Hardware, Action? OnConvert = null);

    private readonly Rectangle _region;
    private readonly bool _keepOnCard;
    private readonly List<Source> _sources = [];
    private ID3D11Device? _device;
    private ID3D11DeviceContext? _context;
    private long _lastRefresh;

    /// <param name="keepOnCard">Leave the pictures on the graphics card until they are asked for.</param>
    public ScreenRegionStream(Rectangle region, bool keepOnCard = false)
    {
        _region = region;
        _keepOnCard = keepOnCard;
        Refresh();
    }

    /// <summary>Whether one monitor, which can be read without copying the screen, shows all of the region.</summary>
    public static bool IsOnOneMonitor(Rectangle region)
        => FindMonitors(region) is [var monitor] && monitor.Bounds.Contains(region);

    /// <summary>Whether the last <see cref="Update"/> found another picture than the one before.</summary>
    public bool Changed { get; private set; }

    /// <summary>The picture of the region on the graphics card, if there is one for all of it. The next update changes it.</summary>
    public (ID3D11Device Device, ID3D11DeviceContext Context, ID3D11Texture2D Texture)? GetPictureOnCard()
        => _sources is [{ HasPicture: true, Picture: { } texture } source] && source.Part == _region ? (_device!, _context!, texture) : null;

    /// <summary>Check coverage after updating. A lost monitor needs the fallback in this same frame.</summary>
    public bool Update()
    {
        if (Stopwatch.GetElapsedTime(_lastRefresh) >= RefreshInterval || _device?.DeviceRemovedReason is { Failure: true })
            Refresh();

        Changed = false;
        long covered = 0;
        foreach (var source in _sources)
        {
            source.Update();
            Changed |= source.TakeChanged();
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
        if (_device?.DeviceRemovedReason is { Failure: true } reason)
        {
            // The driver was updated or crashed. This device never gives another picture, but a new one does.
            AppDiagnostics.LogWarning("capture.stream-device", $"The graphics device was lost ({reason}).");
            Dispose();
        }

        var monitors = FindMonitors(_region);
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
                    (_device, _context) = DxgiScreenCapture.CreateDevice(Synthetic?.Driver ?? DriverType.Hardware);
                _sources.Add(new Source(_device, _context!, monitor, Rectangle.Intersect(monitor.Bounds, _region), UsesCaptureService(monitor), _keepOnCard));
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogWarning("capture.stream", ex.Message, ex);
            }
        }
    }

    private static List<DesktopMonitor> FindMonitors(Rectangle region)
    {
        if (Synthetic is { } synthetic)
            return [new DesktopMonitor(IntPtr.Zero, "", synthetic.Bounds, IsHdr: false)];
        return ScreenCapture.HdrCaptureCompatibleMode ? []
            : DesktopMonitors.Intersecting(region).FindAll(monitor => !monitor.IsHdr || MonitorFrameStream.IsSupported);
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
        private readonly SyntheticMonitor? _synthetic = Synthetic;
        private readonly bool _keepOnCard;
        private byte[] _pixels;
        private bool _pixelsAreOld;
        private bool _changed;
        private float _white = 1f;

        public Source(ID3D11Device device, ID3D11DeviceContext context, DesktopMonitor monitor, Rectangle part, bool captureService, bool keepOnCard)
        {
            _device = device;
            _context = context;
            Monitor = monitor;
            Part = part;
            _keepOnCard = keepOnCard;
            RefreshWhite();
            _pixels = keepOnCard ? [] : new byte[part.Width * part.Height * 4];
            try
            {
                if (monitor.IsHdr)
                    _toneMapper = new HdrToneMapper(device, context);
                else
                    _readable = DxgiScreenCapture.CreateStagingTexture(device, part.Width, part.Height);
                if (_synthetic is not null)
                {
                    Update();
                }
                else if (captureService)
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

        /// <summary>The picture on the graphics card. Only when it was asked to stay there.</summary>
        public ID3D11Texture2D? Picture { get; private set; }

        public bool TakeChanged()
        {
            bool changed = _changed;
            _changed = false;
            return changed;
        }

        public void RefreshWhite()
        {
            if (Monitor.IsHdr)
                _white = Monitor.ReadWhite();
        }

        public void Update()
        {
            if (_synthetic is not null)
            {
                if (_synthetic.Next(_device, _context) is { } picture)
                    Read(picture);
            }
            else if (_stream is not null)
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

        private void Read(ID3D11Texture2D frame)
        {
            if (_toneMapper is not null)
            {
                var picture = _toneMapper.Render(frame, ModeRotation.Identity, Monitor.Bounds, Part, _white);
                if (_keepOnCard)
                    Picture = picture;
            }
            else
            {
                // Windows describes a monitor with another display scale in other pixels. Copying the screen handles that.
                if (frame.Description.Width != Monitor.Bounds.Width || frame.Description.Height != Monitor.Bounds.Height)
                    return;

                if (_keepOnCard)
                    Picture ??= _device.CreateTexture2D(new Texture2DDescription(Format.B8G8R8A8_UNorm, (uint)Part.Width, (uint)Part.Height, 1, 1, BindFlags.ShaderResource));
                int x = Part.X - Monitor.Bounds.X, y = Part.Y - Monitor.Bounds.Y;
                _context.CopySubresourceRegion(Picture ?? _readable!, 0, 0, 0, 0, frame, 0, new Vortice.Mathematics.Box(x, y, 0, x + Part.Width, y + Part.Height, 1));
            }

            _pixelsAreOld = true;
            if (!_keepOnCard)
                ReadPixels();
            HasPicture = _changed = true;
        }

        private unsafe void ReadPixels()
        {
            _pixels = _pixels.Length > 0 ? _pixels : new byte[Part.Width * Part.Height * 4];
            fixed (byte* pixels = _pixels)
            {
                if (_toneMapper is not null)
                {
                    _toneMapper.Read((IntPtr)pixels, Part.Width * 4);
                }
                else
                {
                    if (Picture is not null)
                        _context.CopyResource(_readable!, Picture);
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

            _pixelsAreOld = false;
        }

        public void CopyTo(Bitmap bitmap, Rectangle region)
        {
            if (!HasPicture)
                return;

            if (_pixelsAreOld)
                ReadPixels();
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
            if (_toneMapper is null) // or it is that one's
                Picture?.Dispose();
            _stream?.Dispose();
            _duplication?.Dispose();
            _output?.Dispose();
            _toneMapper?.Dispose();
            _readable?.Dispose();
        }
    }
}
