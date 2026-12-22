using System.Drawing;
using System.Drawing.Imaging;
using OddSnap.Native;
using OddSnap.Services;
using Vortice.Direct3D11;
using Vortice.DXGI;

namespace OddSnap.Capture;

internal static partial class DxgiScreenCapture
{
    private const int FirstPictureBudgetMs = 180;

    private static readonly TimeSpan HdrServiceTimeout = TimeSpan.FromMilliseconds(500);

    // Keep the original GDI pixels for SDR monitors and outputs that cannot supply an HDR frame.
    public static void CopyHdrOutputs(Bitmap bitmap, Rectangle bounds)
    {
        var monitors = DesktopMonitors.HdrIntersecting(bounds);
        if (monitors.Count == 0)
            return;

        lock (CacheLock)
        {
            foreach (var monitor in monitors)
            {
                try
                {
                    CopyHdrMonitor(GetOrCreateDeviceBundle(), monitor, bitmap, bounds);
                }
                catch (Exception ex)
                {
                    AppDiagnostics.LogWarning("capture.hdr-output", ex.Message, ex);
                }
            }
        }
    }

    private static void CopyHdrMonitor(DeviceBundle bundle, DesktopMonitor monitor, Bitmap bitmap, Rectangle bounds)
    {
        var part = Rectangle.Intersect(bounds, monitor.Bounds);
        float white = monitor.ReadWhite();
        bool copied = false;

        void Copy(ID3D11Texture2D picture, ModeRotation rotation)
        {
            var data = bitmap.LockBits(new Rectangle(part.X - bounds.X, part.Y - bounds.Y, part.Width, part.Height),
                ImageLockMode.WriteOnly, PixelFormat.Format32bppArgb);
            try { bundle.ToneMapper.Render(picture, rotation, monitor.Bounds, part, white, data.Scan0, data.Stride); }
            finally { bitmap.UnlockBits(data); }
            copied = true;
        }

        // Monitors on another graphics card are not in this list; only the capture service can read those.
        if (bundle.GetOutputs().FirstOrDefault(output => output.Description.Monitor == monitor.Handle) is { } output)
        {
            try
            {
                UseDuplicatedFrame(bundle, output, Copy);
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogWarning("capture.hdr-duplication", ex.Message, ex);
            }
        }

        // Without this the screenshot keeps the GDI pixels, where everything brighter than white is cut off.
        if (!copied && MonitorFrameStream.IsSupported)
        {
            using var stream = new MonitorFrameStream(bundle.Device, monitor.Handle, hdr: true);
            if (stream.WaitForFrame(HdrServiceTimeout))
                stream.TryUseNewest(picture => Copy(picture, ModeRotation.Identity));
        }

        if (!copied)
            AppDiagnostics.LogWarning("capture.hdr-output", "No HDR image was available, so bright areas may be cut off.");
    }

    private static void UseDuplicatedFrame(DeviceBundle bundle, OutputBundle output, Action<ID3D11Texture2D, ModeRotation> use)
    {
        using var output5 = output.Output.QueryInterface<IDXGIOutput5>();
        // A fresh duplication supplies an initial image even when the desktop has been idle.
        output.ReleaseDuplication();
        using var duplication = DuplicateHdrOutput(output5, bundle.Device);

        UseFirstPicture(duplication, (picture, rotation) =>
        {
            if (picture.Description.Format == Format.R16G16B16A16_Float)
                use(picture, rotation);
        });
    }

    private static void UseFirstPicture(IDXGIOutputDuplication duplication, Action<ID3D11Texture2D, ModeRotation> use)
    {
        // The first frame can be a mere pointer update, without an image. That is common while a video
        // draws straight to the screen: Windows first has to go back to composing the desktop.
        var waited = System.Diagnostics.Stopwatch.StartNew();
        while (waited.ElapsedMilliseconds < FirstPictureBudgetMs)
        {
            if (duplication.AcquireNextFrame(CaptureFrameTimeoutMs, out var info, out IDXGIResource resource).Failure)
                continue;

            using var frame = new FrameBundle(duplication, resource, info.LastPresentTime);
            if (frame.LastPresentTime == 0)
                continue;

            using var picture = frame.Resource.QueryInterface<ID3D11Texture2D>();
            use(picture, duplication.Description.Rotation);
            return;
        }
    }

    private static IDXGIOutputDuplication DuplicateHdrOutput(IDXGIOutput5 output, ID3D11Device device)
    {
        // Fails with "unsupported" on every PC unless the thread is per-monitor DPI aware.
        using var dpi = new PerMonitorDpiScope();
        return output.DuplicateOutput1(device, [Format.R16G16B16A16_Float]);
    }
}
