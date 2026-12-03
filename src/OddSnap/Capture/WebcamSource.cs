using System.Runtime.InteropServices.WindowsRuntime;
using OddSnap.Models;
using Windows.Devices.Enumeration;
using Windows.Graphics.Imaging;
using Windows.Media.Capture;
using Windows.Media.Capture.Frames;
using Windows.Media.MediaProperties;

namespace OddSnap.Capture;

/// <summary>
/// Reads frames from a camera with Windows' MediaCapture and keeps the latest one as BGRA
/// pixels, so the recorder can draw it into each video frame.
/// </summary>
internal sealed class WebcamSource : IAsyncDisposable
{
    private readonly object _frameLock = new();
    private MediaCapture? _capture;
    private MediaFrameReader? _reader;
    private byte[]? _latest;
    private int _width;
    private int _height;
    private bool _disposed;

    public static async Task<IReadOnlyList<(string Id, string Name)>> GetCamerasAsync()
    {
        var devices = await DeviceInformation.FindAllAsync(DeviceClass.VideoCapture);
        return devices.Where(d => d.IsEnabled).Select(d => (d.Id, d.Name)).ToList();
    }

    public static async Task<WebcamSource> StartAsync(string? deviceId)
    {
        var source = new WebcamSource();
        try
        {
            await source.InitializeAsync(deviceId);
            return source;
        }
        catch
        {
            await source.DisposeAsync();
            throw;
        }
    }

    private async Task InitializeAsync(string? deviceId)
    {
        if (string.IsNullOrWhiteSpace(deviceId))
            deviceId = (await GetCamerasAsync()).Select(c => c.Id).FirstOrDefault();
        if (deviceId is null)
            throw new InvalidOperationException("No camera was found.");

        _capture = new MediaCapture();
        await _capture.InitializeAsync(new MediaCaptureInitializationSettings
        {
            VideoDeviceId = deviceId,
            StreamingCaptureMode = StreamingCaptureMode.Video,
            MemoryPreference = MediaCaptureMemoryPreference.Cpu,
            SharingMode = MediaCaptureSharingMode.SharedReadOnly,
        });

        var colorSource = _capture.FrameSources.Values
            .Where(s => s.Info.SourceKind == MediaFrameSourceKind.Color)
            .OrderBy(s => s.Info.MediaStreamType == Windows.Media.Capture.MediaStreamType.VideoRecord ? 0 : 1)
            .FirstOrDefault()
            ?? throw new InvalidOperationException("The camera has no color video stream.");

        // Ask for BGRA so frames need no further conversion.
        _reader = await _capture.CreateFrameReaderAsync(colorSource, MediaEncodingSubtypes.Bgra8);
        _reader.AcquisitionMode = MediaFrameReaderAcquisitionMode.Realtime;
        _reader.FrameArrived += Reader_FrameArrived;
        var status = await _reader.StartAsync();
        if (status != MediaFrameReaderStartStatus.Success)
            throw new InvalidOperationException($"The camera could not start ({status}).");
    }

    private void Reader_FrameArrived(MediaFrameReader sender, MediaFrameArrivedEventArgs args)
    {
        using var frame = sender.TryAcquireLatestFrame();
        var bitmap = frame?.VideoMediaFrame?.SoftwareBitmap;
        if (bitmap is null)
            return;

        SoftwareBitmap? converted = null;
        try
        {
            var bgra = bitmap;
            if (bitmap.BitmapPixelFormat != BitmapPixelFormat.Bgra8)
                bgra = converted = SoftwareBitmap.Convert(bitmap, BitmapPixelFormat.Bgra8, BitmapAlphaMode.Ignore);

            int size = bgra.PixelWidth * bgra.PixelHeight * 4;
            lock (_frameLock)
            {
                if (_disposed)
                    return;
                if (_latest is null || _latest.Length != size)
                    _latest = new byte[size];
                bgra.CopyToBuffer(_latest.AsBuffer());
                _width = bgra.PixelWidth;
                _height = bgra.PixelHeight;
            }
        }
        finally
        {
            converted?.Dispose();
            bitmap.Dispose();
        }
    }

    /// <summary>Draws the latest camera frame into a BGRA video frame (no-op until the first frame arrives).</summary>
    public void DrawInto(byte[] frame, int frameWidth, int frameHeight, WebcamOptions options)
    {
        lock (_frameLock)
        {
            if (_latest is null || _width <= 0 || _height <= 0)
                return;

            WebcamCompositor.Draw(frame, frameWidth, frameHeight, _latest, _width, _height, options);
        }
    }

    public async ValueTask DisposeAsync()
    {
        lock (_frameLock)
            _disposed = true;

        if (_reader is not null)
        {
            _reader.FrameArrived -= Reader_FrameArrived;
            try { await _reader.StopAsync(); } catch { }
            _reader.Dispose();
            _reader = null;
        }

        _capture?.Dispose();
        _capture = null;
    }
}
