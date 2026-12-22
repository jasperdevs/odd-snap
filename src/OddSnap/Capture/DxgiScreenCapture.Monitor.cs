using System.Drawing;
using System.Drawing.Imaging;
using OddSnap.Services;
using Vortice.Direct3D11;
using Vortice.DXGI;

namespace OddSnap.Capture;

internal static partial class DxgiScreenCapture
{
    private static readonly TimeSpan MonitorServiceTimeout = TimeSpan.FromMilliseconds(500);

    /// <summary>
    /// A part of a monitor without HDR, straight from the graphics card. That also has fullscreen games that copying
    /// the screen misses. Null when there is no new picture.
    /// </summary>
    public static Bitmap? ReadMonitor(DesktopMonitor monitor, Rectangle part)
    {
        lock (CacheLock)
        {
            try
            {
                var bundle = GetOrCreateDeviceBundle();
                Bitmap? result = null;
                if (bundle.GetOutputs().FirstOrDefault(output => output.Description.Monitor == monitor.Handle) is { } output)
                {
                    try
                    {
                        // A fresh duplication supplies an initial image even when the screen has been idle.
                        output.ReleaseDuplication();
                        using var duplication = output.Output.DuplicateOutput(bundle.Device);
                        UseFirstPicture(duplication, (picture, rotation) =>
                        {
                            if (rotation is ModeRotation.Identity or ModeRotation.Unspecified)
                                result = CopyPart(bundle, picture, monitor, part);
                        });
                    }
                    catch (Exception ex)
                    {
                        AppDiagnostics.LogWarning("capture.monitor-duplication", ex.Message, ex);
                    }
                }

                // Also reads monitors on another graphics card and turned ones.
                if (result is null && MonitorFrameStream.IsSupported)
                {
                    using var stream = new MonitorFrameStream(bundle.Device, monitor.Handle, hdr: false);
                    if (stream.WaitForFrame(MonitorServiceTimeout))
                        stream.TryUseNewest(picture => result = CopyPart(bundle, picture, monitor, part));
                }

                return result;
            }
            catch (Exception ex)
            {
                AppDiagnostics.LogWarning("capture.monitor", ex.Message, ex);
                return null;
            }
        }
    }

    private static Bitmap? CopyPart(DeviceBundle bundle, ID3D11Texture2D picture, DesktopMonitor monitor, Rectangle part)
    {
        if (picture.Description.Width != monitor.Bounds.Width || picture.Description.Height != monitor.Bounds.Height)
            return null;

        int x = part.X - monitor.Bounds.X, y = part.Y - monitor.Bounds.Y;
        var readable = bundle.GetOrCreateStagingTexture(part.Width, part.Height);
        bundle.Context.CopySubresourceRegion(readable, 0, 0, 0, 0, picture, 0,
            new Vortice.Mathematics.Box(x, y, 0, x + part.Width, y + part.Height, 1));
        var bitmap = new Bitmap(part.Width, part.Height, PixelFormat.Format32bppArgb);
        try
        {
            CopyTextureToBitmap(bundle.Context, readable, bitmap, new Rectangle(Point.Empty, part.Size));
            return bitmap;
        }
        catch
        {
            bitmap.Dispose();
            throw;
        }
    }
}
