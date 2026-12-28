using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using OddSnap.Native;
using OddSnap.Services;
using Vortice.Direct3D;
using Vortice.Direct3D11;
using Vortice.DXGI;
using static Vortice.Direct3D11.D3D11;

namespace OddSnap.Capture;

internal static partial class DxgiScreenCapture
{
    private const int CaptureFrameTimeoutMs = 60;
    private const int WarmupFrameTimeoutMs = 40;
    private static readonly object CacheLock = new();
    private static DeviceBundle? _cachedBundle;

    public static (Bitmap Bitmap, Rectangle Bounds) CaptureAllScreens()
    {
        int left = User32.GetSystemMetrics(User32.SM_XVIRTUALSCREEN);
        int top = User32.GetSystemMetrics(User32.SM_YVIRTUALSCREEN);
        int width = User32.GetSystemMetrics(User32.SM_CXVIRTUALSCREEN);
        int height = User32.GetSystemMetrics(User32.SM_CYVIRTUALSCREEN);

        var bounds = new Rectangle(left, top, width, height);
        return (CaptureRegion(bounds), bounds);
    }

    public static Bitmap CaptureRegion(Rectangle region)
    {
        // Cache eviction also takes this lock, so a device cannot be disposed in use.
        lock (CacheLock)
            return CaptureRegionWithCachedDevice(region);
    }

    private static Bitmap CaptureRegionWithCachedDevice(Rectangle region)
    {
        var deviceBundle = GetOrCreateDeviceBundle();
        Bitmap? result = null;
        try
        {
            lock (deviceBundle.CaptureSyncRoot)
            {
                var outputs = deviceBundle.GetOutputs();
                if (!IsRegionFullyCoveredByOutputs(region, outputs.Select(output => output.Bounds)))
                    throw new InvalidOperationException("DXGI capture outputs do not cover the requested screen region.");

                result = new Bitmap(region.Width, region.Height, PixelFormat.Format32bppArgb);

                using var graphics = Graphics.FromImage(result);
                graphics.Clear(Color.Transparent);

                foreach (var output in outputs)
                {
                    var outputBounds = output.Bounds;
                    var overlap = Rectangle.Intersect(region, outputBounds);
                    if (overlap.Width <= 0 || overlap.Height <= 0)
                        continue;

                    var duplication = output.GetOrCreateDuplication(deviceBundle.Device);
                    using var frame = AcquireFrame(duplication, timeoutMs: CaptureFrameTimeoutMs);
                    // A frame with no present time only carries a pointer update; its image is the
                    // last desktop composition, which is stale when a fullscreen game presents
                    // directly to the display. Let the caller read the screen another way.
                    if (frame.LastPresentTime == 0)
                        throw new StaleFrameException();
                    using var desktopTexture = frame.Resource.QueryInterface<ID3D11Texture2D>();
                    // A turned monitor comes unturned, so this part of it would show something else.
                    if (desktopTexture.Description.Width != outputBounds.Width || desktopTexture.Description.Height != outputBounds.Height)
                        throw new InvalidOperationException("The monitor's picture is turned or has another size.");
                    var staging = deviceBundle.GetOrCreateStagingTexture(overlap.Width, overlap.Height);

                    int sourceX = overlap.Left - outputBounds.Left;
                    int sourceY = overlap.Top - outputBounds.Top;
                    var sourceBox = new Vortice.Mathematics.Box(
                        sourceX,
                        sourceY,
                        0,
                        sourceX + overlap.Width,
                        sourceY + overlap.Height,
                        1);
                    deviceBundle.Context.CopySubresourceRegion(staging, 0, 0, 0, 0, desktopTexture, 0, sourceBox);

                    var target = new Rectangle(overlap.Left - region.Left, overlap.Top - region.Top, overlap.Width, overlap.Height);
                    CopyTextureToBitmap(deviceBundle.Context, staging, result, target);
                }

                return result;
            }
        }
        catch (StaleFrameException)
        {
            result?.Dispose();
            throw;
        }
        catch
        {
            result?.Dispose();
            ResetCache();
            throw;
        }
    }

    public static void WarmUp()
    {
        lock (CacheLock)
            WarmUpCachedDevice();
    }

    private static void WarmUpCachedDevice()
    {
        var deviceBundle = GetOrCreateDeviceBundle();
        if (!Monitor.TryEnter(deviceBundle.CaptureSyncRoot))
            return;

        try
        {
            foreach (var output in deviceBundle.GetOutputs())
            {
                try
                {
                    var outputBounds = output.Bounds;
                    if (outputBounds.Width <= 0 || outputBounds.Height <= 0)
                        continue;
                    if (UsesAdvancedColor(outputBounds))
                    {
                        _ = deviceBundle.ToneMapper;
                        continue;
                    }

                    var duplication = output.GetOrCreateDuplication(deviceBundle.Device);
                    using var frame = AcquireFrame(duplication, timeoutMs: WarmupFrameTimeoutMs);
                    using var desktopTexture = frame.Resource.QueryInterface<ID3D11Texture2D>();
                    _ = deviceBundle.GetOrCreateStagingTexture(outputBounds.Width, outputBounds.Height);
                }
                catch
                {
                    // Best-effort warmup only. A failure here should not block first capture.
                }
            }
        }
        finally
        {
            Monitor.Exit(deviceBundle.CaptureSyncRoot);
        }
    }

    public static bool UsesAdvancedColor(Rectangle region) => DesktopMonitors.HdrIntersecting(region).Count > 0;

    public static void ResetCache()
    {
        lock (CacheLock)
        {
            _cachedBundle?.Dispose();
            _cachedBundle = null;
        }
    }

    private static DeviceBundle GetOrCreateDeviceBundle()
    {
        lock (CacheLock)
        {
            // Monitors were added, removed or changed since.
            if (_cachedBundle is { IsCurrent: false })
                ResetCache();
            if (_cachedBundle is not null)
                return _cachedBundle;

            _cachedBundle = CreateDeviceBundle();
            return _cachedBundle;
        }
    }

    private static DeviceBundle CreateDeviceBundle()
    {
        var (device, context) = CreateDevice();
        using var dxgiDevice = device.QueryInterface<IDXGIDevice>();
        return new DeviceBundle(device, context, dxgiDevice.GetAdapter());
    }

    internal static (ID3D11Device Device, ID3D11DeviceContext Context) CreateDevice(DriverType driver = DriverType.Hardware)
    {
        var featureLevels = new[]
        {
            FeatureLevel.Level_11_1,
            FeatureLevel.Level_11_0,
            FeatureLevel.Level_10_1,
            FeatureLevel.Level_10_0
        };

        D3D11CreateDevice(
            null,
            driver,
            DeviceCreationFlags.BgraSupport,
            featureLevels,
            out ID3D11Device device,
            out ID3D11DeviceContext context).CheckError();

        // Windows' capture service also draws with this device, on a thread of its own.
        using (var threads = context.QueryInterface<ID3D11Multithread>())
            threads.SetMultithreadProtected(true);
        return (device, context);
    }

    /// <summary>
    /// Lets go of a device. Asked to first, the graphics driver frees the memory it read pictures into; otherwise
    /// it keeps that for as long as OddSnap runs.
    /// </summary>
    internal static void Release(ID3D11Device device, ID3D11DeviceContext context)
    {
        try
        {
            context.ClearState();
            context.Flush();
            using var dxgi = device.QueryInterface<IDXGIDevice3>();
            dxgi.Trim();
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("capture.device-trim", ex.Message, ex);
        }

        context.Dispose();
        device.Dispose();
    }

    /// <summary>A window as Windows draws it, alone. Null when no picture came in time.</summary>
    public static Bitmap? ReadWindow(IntPtr window, TimeSpan timeout)
    {
        lock (CacheLock)
        {
            // Not a device of its own: making one for every window takes longer than reading the window.
            var bundle = GetOrCreateDeviceBundle();
            using var stream = MonitorFrameStream.OfWindow(bundle.Device, window);
            if (!stream.WaitForFrame(timeout))
                return null;

            Bitmap? result = null;
            stream.TryUseNewest(frame => result = CopyWithTransparency(bundle, frame));
            return result;
        }
    }

    private static unsafe Bitmap CopyWithTransparency(DeviceBundle bundle, ID3D11Texture2D picture)
    {
        int width = (int)picture.Description.Width, height = (int)picture.Description.Height;
        var readable = bundle.GetOrCreateStagingTexture(width, height);
        bundle.Context.CopySubresourceRegion(readable, 0, 0, 0, 0, picture, 0);
        var map = bundle.Context.Map(readable, 0, MapMode.Read, Vortice.Direct3D11.MapFlags.None);
        try
        {
            var result = new Bitmap(width, height, PixelFormat.Format32bppArgb);
            var data = result.LockBits(new Rectangle(0, 0, width, height), ImageLockMode.WriteOnly, PixelFormat.Format32bppArgb);
            try
            {
                for (int y = 0; y < height; y++)
                    Buffer.MemoryCopy((byte*)map.DataPointer + y * (long)map.RowPitch, (byte*)data.Scan0 + y * data.Stride, width * 4, width * 4);
            }
            finally { result.UnlockBits(data); }
            return result;
        }
        finally
        {
            bundle.Context.Unmap(readable, 0);
        }
    }

    private static List<OutputBundle> EnumerateOutputs(IDXGIAdapter adapter)
    {
        var outputs = new List<OutputBundle>();
        int index = 0;
        while (adapter.EnumOutputs((uint)index, out IDXGIOutput output).Success)
        {
            var output1 = output.QueryInterface<IDXGIOutput1>();
            var desc = output.Description;
            output.Dispose();
            outputs.Add(new OutputBundle(output1, desc));
            index++;
        }
        return outputs;
    }

    private static FrameBundle AcquireFrame(IDXGIOutputDuplication duplication, int timeoutMs)
    {
        duplication.AcquireNextFrame((uint)timeoutMs, out var frameInfo, out IDXGIResource resource).CheckError();
        return new FrameBundle(duplication, resource, frameInfo.LastPresentTime);
    }

    internal static ID3D11Texture2D CreateStagingTexture(ID3D11Device device, int width, int height, Format format = Format.B8G8R8A8_UNorm)
    {
        var description = new Texture2DDescription
        {
            Width = (uint)width,
            Height = (uint)height,
            MipLevels = 1,
            ArraySize = 1,
            Format = format,
            SampleDescription = new SampleDescription(1, 0),
            Usage = ResourceUsage.Staging,
            BindFlags = BindFlags.None,
            CPUAccessFlags = CpuAccessFlags.Read
        };

        return device.CreateTexture2D(description);
    }

    private static void CopyTextureToBitmap(
        ID3D11DeviceContext context,
        ID3D11Texture2D texture,
        Bitmap bitmap,
        Rectangle destination)
    {
        var map = context.Map(texture, 0, MapMode.Read, Vortice.Direct3D11.MapFlags.None);
        try
        {
            var bitmapData = bitmap.LockBits(destination, ImageLockMode.WriteOnly, PixelFormat.Format32bppArgb);
            try
            {
                unsafe
                {
                    for (int row = 0; row < destination.Height; row++)
                    {
                        byte* src = (byte*)map.DataPointer + row * (long)map.RowPitch;
                        byte* dst = (byte*)bitmapData.Scan0 + row * bitmapData.Stride;
                        // The screen has no transparency, but Windows leaves its alpha channel undefined: some apps
                        // put zero there for pure black. Pasted elsewhere, those pixels showed as grey dots.
                        uint* from = (uint*)src, to = (uint*)dst;
                        for (int x = 0; x < destination.Width; x++)
                            to[x] = from[x] | 0xFF000000;
                    }
                }
            }
            finally
            {
                bitmap.UnlockBits(bitmapData);
            }
        }
        finally
        {
            context.Unmap(texture, 0);
        }
    }

    internal static bool IsRegionFullyCoveredByOutputs(Rectangle region, IEnumerable<Rectangle> outputBounds)
    {
        if (region.Width <= 0 || region.Height <= 0)
            return false;

        var remaining = new List<Rectangle> { region };
        foreach (var output in outputBounds)
        {
            if (output.Width <= 0 || output.Height <= 0)
                continue;

            for (int index = remaining.Count - 1; index >= 0; index--)
            {
                var uncovered = remaining[index];
                var overlap = Rectangle.Intersect(uncovered, output);
                if (overlap.Width <= 0 || overlap.Height <= 0)
                    continue;

                remaining.RemoveAt(index);
                AddRemainderPieces(remaining, uncovered, overlap);
            }

            if (remaining.Count == 0)
                return true;
        }

        return remaining.Count == 0;
    }

    private static void AddRemainderPieces(List<Rectangle> remaining, Rectangle source, Rectangle covered)
    {
        if (covered.Top > source.Top)
            remaining.Add(new Rectangle(source.Left, source.Top, source.Width, covered.Top - source.Top));

        if (covered.Bottom < source.Bottom)
            remaining.Add(new Rectangle(source.Left, covered.Bottom, source.Width, source.Bottom - covered.Bottom));

        if (covered.Left > source.Left)
            remaining.Add(new Rectangle(source.Left, covered.Top, covered.Left - source.Left, covered.Height));

        if (covered.Right < source.Right)
            remaining.Add(new Rectangle(covered.Right, covered.Top, source.Right - covered.Right, covered.Height));
    }

    private sealed class DeviceBundle : IDisposable
    {
        public ID3D11Device Device { get; }
        public ID3D11DeviceContext Context { get; }
        public IDXGIAdapter Adapter { get; }
        public object CaptureSyncRoot { get; } = new();
        private readonly Dictionary<Size, ID3D11Texture2D> _stagingTextures = new();
        private readonly IDXGIFactory1 _factory;
        private List<OutputBundle>? _outputs;
        private HdrToneMapper? _toneMapper;

        public DeviceBundle(ID3D11Device device, ID3D11DeviceContext context, IDXGIAdapter adapter)
        {
            Device = device;
            Context = context;
            Adapter = adapter;
            _factory = adapter.GetParent<IDXGIFactory1>();
        }

        public bool IsCurrent => _factory.IsCurrent;

        public HdrToneMapper ToneMapper => _toneMapper ??= new HdrToneMapper(Device, Context);

        public IReadOnlyList<OutputBundle> GetOutputs()
        {
            if (_outputs is not null)
                return _outputs;

            _outputs = EnumerateOutputs(Adapter);
            return _outputs;
        }

        public ID3D11Texture2D GetOrCreateStagingTexture(int width, int height)
        {
            var key = new Size(width, height);
            if (_stagingTextures.TryGetValue(key, out var cached))
                return cached;

            var reusable = _stagingTextures
                .Where(entry => entry.Key.Width >= width && entry.Key.Height >= height)
                .OrderBy(entry => entry.Key.Width * entry.Key.Height)
                .FirstOrDefault();
            if (reusable.Value is not null)
                return reusable.Value;

            var created = CreateStagingTexture(Device, width, height);
            foreach (var entry in _stagingTextures.Where(entry => entry.Key.Width <= width && entry.Key.Height <= height).ToArray())
            {
                entry.Value.Dispose();
                _stagingTextures.Remove(entry.Key);
            }

            _stagingTextures[key] = created;
            return created;
        }

        public void Dispose()
        {
            if (_outputs is not null)
            {
                foreach (var output in _outputs)
                    output.Dispose();
                _outputs = null;
            }
            foreach (var texture in _stagingTextures.Values)
                texture.Dispose();
            _stagingTextures.Clear();
            _toneMapper?.Dispose();
            _factory.Dispose();
            Adapter.Dispose();
            Release(Device, Context);
        }
    }

    private sealed class OutputBundle : IDisposable
    {
        private IDXGIOutputDuplication? _duplication;

        public IDXGIOutput1 Output { get; }
        public OutputDescription Description { get; }

        /// <summary>In real pixels. What DXGI says depends on the DPI setting it was asked with.</summary>
        public Rectangle Bounds { get; }

        public OutputBundle(IDXGIOutput1 output, OutputDescription description)
        {
            Output = output;
            Description = description;
            Bounds = MonitorAreas.PixelBoundsOf(description.Monitor) ?? description.DesktopCoordinates;
        }

        public IDXGIOutputDuplication GetOrCreateDuplication(ID3D11Device device)
        {
            if (_duplication is not null)
                return _duplication;

            _duplication = Output.DuplicateOutput(device);
            return _duplication;
        }

        public void ReleaseDuplication()
        {
            _duplication?.Dispose();
            _duplication = null;
        }

        public void Dispose()
        {
            ReleaseDuplication();
            Output.Dispose();
        }
    }

    /// <summary>The duplication had no new desktop image (only a pointer update).</summary>
    internal sealed class StaleFrameException() : InvalidOperationException("The desktop duplication frame has no new image.");

    private sealed record FrameBundle(IDXGIOutputDuplication Duplication, IDXGIResource Resource, long LastPresentTime) : IDisposable
    {
        public void Dispose()
        {
            Resource.Dispose();
            Duplication.ReleaseFrame();
        }
    }
}
