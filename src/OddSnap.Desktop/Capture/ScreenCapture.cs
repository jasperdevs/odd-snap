using System.Drawing.Imaging;
using System.Windows.Forms;
using OddSnap.Toolkit;

namespace OddSnap.Capture;

public static class ScreenCapture
{
    /// <summary>Only matters on Windows, where HDR has more than one way to be read.</summary>
    public static bool HdrCaptureCompatibleMode { get; set; }

    /// <summary>On macOS every display has its own spaces, and a window is only in one of them.</summary>
    public static bool CanSpanMonitors => !System.Windows.SystemLook.IsMac;

    public static Rectangle GetVirtualScreenBounds() => SystemInformation.VirtualScreen;

    public static (Bitmap Bitmap, Rectangle Bounds) CaptureAllScreens(bool includeCursor = false)
    {
        var bounds = GetVirtualScreenBounds();
        return (CaptureRegion(bounds, includeCursor), bounds);
    }

    public static (Bitmap Bitmap, Rectangle Bounds) CaptureAllScreensLowLatency(bool includeCursor = false) => CaptureAllScreens(includeCursor);

    public static void WarmLowLatencyCapture() { }

    public static (Bitmap Bitmap, Rectangle Bounds) CaptureCurrentScreen(bool includeCursor = false)
    {
        var bounds = Screen.FromPoint(Cursor.Position).Bounds;
        return (CaptureRegion(bounds, includeCursor), bounds);
    }

    public static (Bitmap Bitmap, Rectangle Bounds) CaptureCurrentScreenLowLatency(bool includeCursor = false) => CaptureCurrentScreen(includeCursor);

    /// <summary>True while a scrolling frame is captured. Only the expensive screencast picture skips its turn then, never the fast ways.</summary>
    [ThreadStatic] internal static bool ScrollingFrame;

    /// <param name="scrolling">True for one frame of a scrolling capture, where a fresh screencast per frame would be far too slow.</param>
    public static Bitmap CaptureRegion(Rectangle region, bool includeCursor = false, bool scrolling = false) => CaptureWindowExclusion.RunWithoutIntersectingWindows(region, () =>
    {
        bool wasScrolling = ScrollingFrame;
        ScrollingFrame = scrolling;
        try
        {
            var capture = Desktop.Current.Capture(region, includeCursor);
            var picture = capture.Picture;
            if (includeCursor && !capture.PointerIncluded)
                using (var graphics = Graphics.FromImage(picture))
                    DrawPointer(graphics, region);
            return picture;
        }
        finally
        {
            ScrollingFrame = wasScrolling;
        }
    });

    private static void DrawPointer(Graphics graphics, Rectangle region)
    {
        using var pointer = Desktop.Current.GetPointer();
        if (pointer is not null)
            graphics.DrawImageUnscaled(pointer.Picture, pointer.Position.X - pointer.HotSpot.X - region.X, pointer.Position.Y - pointer.HotSpot.Y - region.Y);
    }

    /// <summary>Puts what one monitor showed earlier into a picture of all of them.</summary>
    internal static void RestoreFrozenMonitor(Bitmap desktop, Rectangle desktopBounds, Bitmap frozen, Rectangle monitor)
    {
        using var graphics = Graphics.FromImage(desktop);
        graphics.DrawImageUnscaled(frozen, monitor.X - desktopBounds.X, monitor.Y - desktopBounds.Y);
    }

    /// <summary>Extracts a region of a picture. Parts outside of it are left out.</summary>
    public static Bitmap CropRegion(Bitmap source, Rectangle region)
    {
        region.Intersect(new Rectangle(Point.Empty, source.Size));
        if (region.Width <= 0 || region.Height <= 0)
            throw new ArgumentException("The region is outside of the picture.", nameof(region));
        return source.Clone(region, PixelFormat.Format32bppArgb);
    }

    internal static RecordingFrameCapturer CreateRecordingFrameCapturer(Rectangle region, bool includeCursor = false, RecordingInputOverlay? input = null, bool nv12 = false)
    {
        CaptureFlash.End();
        return new(region, includeCursor, input);
    }

    /// <summary>Only on Windows so far. Without it the three members below are never used.</summary>
    internal static bool CanConvertToNv12(Rectangle region) => false;

    internal sealed class RecordingFrameCapturer(Rectangle region, bool includeCursor, RecordingInputOverlay? input) : IDisposable
    {
        private readonly IScreenStream _stream = Desktop.Current.OpenStream(region, includeCursor);

        public unsafe byte[] CaptureToBuffer(byte[] buffer, Action<Bitmap>? preview)
        {
            int stride = checked(region.Width * 4);
            int length = checked(stride * region.Height);
            if (buffer.Length != length)
                buffer = new byte[length];
            fixed (byte* pixels = buffer)
            {
                using var frame = new Bitmap(region.Width, region.Height, stride, PixelFormat.Format32bppArgb, (IntPtr)pixels);
                CaptureCurrentFrame(frame);
                preview?.Invoke(frame);
            }

            return buffer;
        }

        public bool HasRoomForNv12 => false;
        public bool TakeNv12(long frame, bool always, Action<Bitmap>? preview) => throw new NotSupportedException();
        public bool TryReadNv12(ref byte[] buffer, bool wait, out long frame) => throw new NotSupportedException();
        public void TakeLostNv12() => throw new NotSupportedException();

        public Bitmap CaptureBitmap()
        {
            var frame = new Bitmap(region.Width, region.Height, PixelFormat.Format32bppArgb);
            try
            {
                CaptureCurrentFrame(frame);
                return frame;
            }
            catch
            {
                frame.Dispose();
                throw;
            }
        }

        private void CaptureCurrentFrame(Bitmap frame)
        {
            _stream.CopyTo(frame);
            bool drawPointer = includeCursor && !_stream.HasPointer;
            if (input is null && !drawPointer)
                return;
            using var graphics = Graphics.FromImage(frame);
            input?.Draw(graphics, region);
            if (drawPointer)
                DrawPointer(graphics, region);
        }

        public void Dispose() => _stream.Dispose();
    }
}
