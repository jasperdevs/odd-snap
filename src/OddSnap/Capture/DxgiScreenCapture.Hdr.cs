using System.Drawing;
using System.Drawing.Imaging;
using OddSnap.Native;
using OddSnap.Services;
using Vortice.Direct3D11;
using Vortice.DXGI;

namespace OddSnap.Capture;

internal static partial class DxgiScreenCapture
{
    private const int HdrFrameBudgetMs = 180;

    // Keep the original GDI pixels for SDR monitors and outputs that cannot supply an HDR frame.
    public static void CopyHdrOutputs(Bitmap bitmap, Rectangle bounds)
    {
        lock (CacheLock)
        {
            try
            {
                var bundle = GetOrCreateDeviceBundle();
                foreach (var output in bundle.GetOutputs())
                {
                    var screen = ToRectangle(output.Description.DesktopCoordinates);
                    var overlap = Rectangle.Intersect(bounds, screen);
                    if (overlap.Width <= 0 || overlap.Height <= 0 || !output.UsesAdvancedColor())
                        continue;

                    try
                    {
                        CopyHdrOutput(bundle, output, bitmap, bounds, screen, overlap);
                    }
                    catch (Exception ex)
                    {
                        AppDiagnostics.LogWarning("capture.hdr-output", ex.Message, ex);
                    }
                }
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogWarning("capture.hdr-outputs", ex.Message, ex);
            }
        }
    }

    private static void CopyHdrOutput(DeviceBundle bundle, OutputBundle output, Bitmap bitmap,
        Rectangle bounds, Rectangle screen, Rectangle overlap)
    {
        float white = DisplayWhiteLevel.GetScale(output.Description.DeviceName);
        bool copied = false;
        try
        {
            copied = TryCopyDuplicatedOutput(bundle, output, bitmap, bounds, screen, overlap, white);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("capture.hdr-duplication", ex.Message, ex);
        }

        // Without this the screenshot keeps the GDI pixels, where everything brighter than white is cut off.
        if (!copied && MonitorFrameGrabber.IsSupported)
        {
            MonitorFrameGrabber.TryGrab(bundle.Device, output.Description.Monitor, frame =>
                copied = CopyHdrTexture(bundle, frame, ModeRotation.Identity, bitmap, bounds, screen, overlap, white));
        }

        if (!copied)
            AppDiagnostics.LogWarning("capture.hdr-output", "No HDR image was available, so bright areas may be cut off.");
    }

    private static bool TryCopyDuplicatedOutput(DeviceBundle bundle, OutputBundle output, Bitmap bitmap,
        Rectangle bounds, Rectangle screen, Rectangle overlap, float white)
    {
        using var output5 = output.Output.QueryInterface<IDXGIOutput5>();
        // A fresh duplication supplies an initial image even when the desktop has been idle.
        output.ReleaseDuplication();
        using var duplication = DuplicateHdrOutput(output5, bundle.Device);

        // The first frame can be a mere pointer update, without an image. That is common while a video
        // draws straight to the screen: Windows first has to go back to composing the desktop.
        var waited = System.Diagnostics.Stopwatch.StartNew();
        while (waited.ElapsedMilliseconds < HdrFrameBudgetMs)
        {
            if (duplication.AcquireNextFrame(CaptureFrameTimeoutMs, out var info, out IDXGIResource resource).Failure)
                continue;

            using var frame = new FrameBundle(duplication, resource, info.LastPresentTime);
            if (frame.LastPresentTime == 0)
                continue;

            using var source = frame.Resource.QueryInterface<ID3D11Texture2D>();
            return CopyHdrTexture(bundle, source, duplication.Description.Rotation, bitmap, bounds, screen, overlap, white);
        }

        return false;
    }

    private static IDXGIOutputDuplication DuplicateHdrOutput(IDXGIOutput5 output, ID3D11Device device)
    {
        // Fails with "unsupported" on every PC unless the thread is per-monitor DPI aware.
        using var dpi = new PerMonitorDpiScope();
        return output.DuplicateOutput1(device, [Format.R16G16B16A16_Float]);
    }

    private static unsafe bool CopyHdrTexture(DeviceBundle bundle, ID3D11Texture2D source, ModeRotation rotation, Bitmap bitmap,
        Rectangle bounds, Rectangle screen, Rectangle overlap, float white)
    {
        var desc = source.Description;
        if (desc.Format != Format.R16G16B16A16_Float)
            return false;

        bool sideways = rotation is ModeRotation.Rotate90 or ModeRotation.Rotate270;
        if (desc.Width != (sideways ? screen.Height : screen.Width) ||
            desc.Height != (sideways ? screen.Width : screen.Height))
            return false;

        using var staging = CreateStagingTexture(bundle.Device, (int)desc.Width, (int)desc.Height, desc.Format);
        bundle.Context.CopyResource(staging, source);
        var map = bundle.Context.Map(staging, 0, MapMode.Read, Vortice.Direct3D11.MapFlags.None);
        try
        {
            var target = new Rectangle(overlap.X - bounds.X, overlap.Y - bounds.Y, overlap.Width, overlap.Height);
            var data = bitmap.LockBits(target, ImageLockMode.WriteOnly, PixelFormat.Format32bppArgb);
            try
            {
                for (int row = 0; row < target.Height; row++)
                {
                    byte* dst = (byte*)data.Scan0 + row * data.Stride;
                    int y = overlap.Top - screen.Top + row;
                    for (int col = 0; col < target.Width; col++, dst += 4)
                    {
                        int x = overlap.Left - screen.Left + col;
                        var (sx, sy) = rotation switch
                        {
                            ModeRotation.Rotate90 => (y, screen.Width - 1 - x),
                            ModeRotation.Rotate180 => (screen.Width - 1 - x, screen.Height - 1 - y),
                            ModeRotation.Rotate270 => (screen.Height - 1 - y, x),
                            _ => (x, y)
                        };
                        Half* pixel = (Half*)((byte*)map.DataPointer + sy * (long)map.RowPitch) + sx * 4;
                        *(uint*)dst = ToSdrPixel((float)pixel[0], (float)pixel[1], (float)pixel[2], white);
                    }
                }
            }
            finally { bitmap.UnlockBits(data); }
        }
        finally { bundle.Context.Unmap(staging, 0); }
        return true;
    }

    // Index by the normalized half-float bits to avoid three power functions per captured pixel.
    private static class Srgb
    {
        internal static readonly byte[] Values = Enumerable.Range(0, BitConverter.HalfToUInt16Bits((Half)1) + 1)
            .Select(bits =>
            {
                float value = (float)BitConverter.UInt16BitsToHalf((ushort)bits);
                float encoded = value <= 0.0031308f ? value * 12.92f : 1.055f * MathF.Pow(value, 1f / 2.4f) - 0.055f;
                return (byte)MathF.Round(encoded * 255);
            }).ToArray();
    }

    internal static uint ToSdrPixel(float red, float green, float blue, float white)
    {
        // Scale highlights together to retain their hue above SDR reference white.
        float scale = 1f / Math.Max(white, Math.Max(red, Math.Max(green, blue)));
        return 0xff000000u | ((uint)EncodeSrgb(red * scale) << 16) |
            ((uint)EncodeSrgb(green * scale) << 8) | EncodeSrgb(blue * scale);
    }

    private static byte EncodeSrgb(float value) =>
        value > 0 ? Srgb.Values[BitConverter.HalfToUInt16Bits((Half)Math.Min(value, 1f))] : (byte)0;
}
