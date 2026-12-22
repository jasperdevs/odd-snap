using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using System.Windows.Forms;
using OddSnap.Native;

namespace OddSnap.Capture;

public static class ScreenCapture
{
    private const int DefaultBitBltRasterOperation = User32.SRCCOPY | User32.CAPTUREBLT;
    // Recording chrome is layered and capture-excluded; avoid CAPTUREBLT so it can stay visible without being recorded.
    private const int RecordingBitBltRasterOperation = User32.SRCCOPY;

    public static bool HdrCaptureCompatibleMode { get; set; }

    public static Rectangle GetVirtualScreenBounds()
    {
        using var pixels = new PerMonitorDpiScope();
        int left = User32.GetSystemMetrics(User32.SM_XVIRTUALSCREEN);
        int top = User32.GetSystemMetrics(User32.SM_YVIRTUALSCREEN);
        int width = User32.GetSystemMetrics(User32.SM_CXVIRTUALSCREEN);
        int height = User32.GetSystemMetrics(User32.SM_CYVIRTUALSCREEN);

        return new Rectangle(left, top, width, height);
    }

    public static (Bitmap Bitmap, Rectangle Bounds) CaptureAllScreens(bool includeCursor = false)
    {
        using var pixels = new PerMonitorDpiScope();
        var bounds = GetVirtualScreenBounds();
        return CaptureWindowExclusion.RunWithoutIntersectingWindows(bounds, () => CaptureAllScreensCore(includeCursor, bounds));
    }

    public static (Bitmap Bitmap, Rectangle Bounds) CaptureAllScreensLowLatency(bool includeCursor = false)
    {
        using var pixels = new PerMonitorDpiScope();
        var bounds = GetVirtualScreenBounds();
        return CaptureWindowExclusion.RunWithoutIntersectingWindows(bounds, () => CaptureAllScreensGdi(includeCursor, bounds, keepForPainting: true));
    }

    public static void WarmLowLatencyCapture()
    {
        using var pixels = new PerMonitorDpiScope();
        var bounds = GetVirtualScreenBounds();
        if (bounds.Width <= 0 || bounds.Height <= 0)
            return;

        var warmRegion = new Rectangle(
            bounds.Left,
            bounds.Top,
            Math.Min(32, bounds.Width),
            Math.Min(32, bounds.Height));
        using var _ = CaptureRegionGdi(warmRegion, includeCursor: false, DefaultBitBltRasterOperation, convertHdr: false);
    }

    private static (Bitmap Bitmap, Rectangle Bounds) CaptureAllScreensCore(bool includeCursor, Rectangle bounds)
    {
        var advancedColor = !HdrCaptureCompatibleMode && DxgiScreenCapture.UsesAdvancedColor(bounds);
        if (RequiresGdiCapture(HdrCaptureCompatibleMode, advancedColor))
            return CaptureAllScreensGdi(includeCursor, bounds);

        try
        {
            var capture = DxgiScreenCapture.CaptureAllScreens();
            if (!IsLikelyInvalidCapture(capture.Bitmap))
            {
                if (includeCursor)
                    DrawCursor(capture.Bitmap, capture.Bounds);
                return capture;
            }

            capture.Bitmap.Dispose();
            DxgiScreenCapture.ResetCache();
        }
        catch (DxgiScreenCapture.StaleFrameException)
        {
            // No new desktop image (e.g. a fullscreen game): read the screen directly below.
        }
        catch
        {
            DxgiScreenCapture.ResetCache();
        }

        return CaptureAllScreensGdi(includeCursor, bounds);
    }

    /// <summary>Captures only the monitor that currently contains the cursor.</summary>
    public static (Bitmap Bitmap, Rectangle Bounds) CaptureCurrentScreen(bool includeCursor = false)
    {
        using var pixels = new PerMonitorDpiScope();
        Screen screen;
        try { screen = Screen.FromPoint(System.Windows.Forms.Cursor.Position); }
        catch { screen = Screen.PrimaryScreen ?? Screen.AllScreens[0]; }

        var bounds = screen.Bounds;
        var bmp = CaptureRegion(bounds, includeCursor);
        return (bmp, bounds);
    }

    public static (Bitmap Bitmap, Rectangle Bounds) CaptureCurrentScreenLowLatency(bool includeCursor = false)
    {
        using var pixels = new PerMonitorDpiScope();
        Screen screen;
        try { screen = Screen.FromPoint(System.Windows.Forms.Cursor.Position); }
        catch { screen = Screen.PrimaryScreen ?? Screen.AllScreens[0]; }

        var bounds = screen.Bounds;
        var bmp = CaptureWindowExclusion.RunWithoutIntersectingWindows(bounds, () =>
            CaptureGdi(bounds, includeCursor, DefaultBitBltRasterOperation, convertHdr: !HdrCaptureCompatibleMode, keepForPainting: true));
        return (bmp, bounds);
    }

    public static Bitmap CaptureRegion(Rectangle region, bool includeCursor = false)
    {
        using var pixels = new PerMonitorDpiScope();
        return CaptureWindowExclusion.RunWithoutIntersectingWindows(region, () => CaptureRegionCore(region, includeCursor));
    }

    private static Bitmap CaptureRegionCore(Rectangle region, bool includeCursor)
    {
        var advancedColor = !HdrCaptureCompatibleMode && DxgiScreenCapture.UsesAdvancedColor(region);
        if (RequiresGdiCapture(HdrCaptureCompatibleMode, advancedColor))
            return CaptureRegionGdi(region, includeCursor);

        try
        {
            var capture = DxgiScreenCapture.CaptureRegion(region);
            if (!IsLikelyInvalidCapture(capture))
            {
                if (includeCursor)
                    DrawCursor(capture, region);
                return capture;
            }

            capture.Dispose();
            DxgiScreenCapture.ResetCache();
        }
        catch (DxgiScreenCapture.StaleFrameException)
        {
            // No new desktop image (e.g. a fullscreen game): read the screen directly below.
        }
        catch
        {
            DxgiScreenCapture.ResetCache();
        }

        return CaptureRegionGdi(region, includeCursor);
    }

    internal static bool RequiresGdiCapture(bool compatibilityMode, bool advancedColor) =>
        compatibilityMode || advancedColor;

    /// <summary>For many pictures of the same region in a row, like a recording.</summary>
    internal static RecordingFrameCapturer CreateRecordingFrameCapturer(Rectangle region, bool includeCursor = false, RecordingInputOverlay? input = null)
        => new(region, includeCursor, input);

    private static (Bitmap Bitmap, Rectangle Bounds) CaptureAllScreensGdi(bool includeCursor, Rectangle bounds, bool keepForPainting = false)
        => (CaptureGdi(bounds, includeCursor, DefaultBitBltRasterOperation, convertHdr: !HdrCaptureCompatibleMode, keepForPainting), bounds);

    /// <summary>Captures a specific screen region directly via BitBlt. Used by GIF recorder.</summary>
    private static Bitmap CaptureRegionGdi(Rectangle region, bool includeCursor)
        => CaptureGdi(region, includeCursor, DefaultBitBltRasterOperation, convertHdr: !HdrCaptureCompatibleMode);

    private static Bitmap CaptureRegionGdi(Rectangle region, bool includeCursor, int rasterOperation, bool convertHdr)
        => CaptureGdi(region, includeCursor, rasterOperation, convertHdr);

    /// <param name="keepForPainting">
    /// The selection screen paints the picture with GDI, which needs it in GDI's own memory. The screen is read
    /// into exactly that, so it is kept with the bitmap instead of being copied again on the first paint.
    /// </param>
    private static Bitmap CaptureGdi(Rectangle region, bool includeCursor, int rasterOperation, bool convertHdr, bool keepForPainting = false)
    {
        var bitmap = new Bitmap(region.Width, region.Height, PixelFormat.Format32bppArgb);
        var reader = new GdiScreenReader(region.Size);
        try
        {
            IntPtr screen = User32.GetDC(IntPtr.Zero);
            try { reader.Read(screen, region.Location, rasterOperation); }
            finally { User32.ReleaseDC(IntPtr.Zero, screen); }

            // HDR monitors are painted over afterwards, and the pointer must stay on top of them.
            bool hdr = convertHdr && DxgiScreenCapture.UsesAdvancedColor(region);
            if (includeCursor && !hdr)
                DrawCursor(reader.Dc, region);
            reader.CopyTo(bitmap, keepOpaque: keepForPainting && !hdr);
            bool replaced = hdr;
            if (hdr)
                DxgiScreenCapture.CopyHdrOutputs(bitmap, region);
            if (convertHdr)
                replaced |= ReplaceFullscreenApp(bitmap, region);
            if (replaced)
            {
                if (includeCursor)
                    DrawCursor(bitmap, region);
            }
            else if (keepForPainting)
            {
                GdiScreenReader.KeepWith(bitmap, reader);
                reader = null;
            }

            return bitmap;
        }
        catch
        {
            bitmap.Dispose();
            throw;
        }
        finally
        {
            reader?.Dispose();
        }
    }

    /// <summary>
    /// A game that has the screen to itself can be missing here: black, or the desktop below it. Then the graphics
    /// card is asked for it.
    /// </summary>
    private static bool ReplaceFullscreenApp(Bitmap bitmap, Rectangle region)
    {
        // HDR monitors were already read from the graphics card.
        if (FullscreenApp.FindMonitor(region) is not { IsHdr: false } monitor)
            return false;

        var part = Rectangle.Intersect(monitor.Bounds, region);
        var inBitmap = new Rectangle(part.X - region.X, part.Y - region.Y, part.Width, part.Height);
        if (!FullscreenApp.OwnsTheScreen() && !IsLikelyInvalidCapture(bitmap, inBitmap))
            return false;

        using var picture = DxgiScreenCapture.ReadMonitor(monitor, part);
        if (picture is null || IsLikelyInvalidCapture(picture))
            return false;

        RestoreFrozenMonitor(bitmap, region, picture, part);
        return true;
    }

    internal static void RestoreFrozenMonitor(Bitmap desktop, Rectangle desktopBounds, Bitmap frozen, Rectangle monitor)
    {
        using var graphics = Graphics.FromImage(desktop);
        graphics.DrawImageUnscaled(frozen, monitor.X - desktopBounds.X, monitor.Y - desktopBounds.Y);
    }

    public static Bitmap CropRegion(Bitmap fullScreenshot, Rectangle selection)
    {
        // Clamp to bitmap bounds
        int x = Math.Max(0, selection.X);
        int y = Math.Max(0, selection.Y);
        int w = Math.Min(selection.Width, fullScreenshot.Width - x);
        int h = Math.Min(selection.Height, fullScreenshot.Height - y);

        if (w <= 0 || h <= 0)
            return new Bitmap(1, 1);

        var cropRect = new Rectangle(x, y, w, h);
        return fullScreenshot.Clone(cropRect, fullScreenshot.PixelFormat);
    }

    private static bool IsLikelyInvalidCapture(Bitmap bitmap) =>
        IsLikelyInvalidCapture(bitmap, new Rectangle(Point.Empty, bitmap.Size));

    internal static unsafe bool IsLikelyInvalidCapture(Bitmap bitmap, Rectangle rect)
    {
        if (rect.Width <= 0 || rect.Height <= 0)
            return true;

        int stepX = Math.Max(1, rect.Width / 12);
        int stepY = Math.Max(1, rect.Height / 12);

        var data = bitmap.LockBits(rect, ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
        try
        {
            int stride = data.Stride;
            int samples = 0;
            int darkSamples = 0;

            for (int y = 0; y < data.Height; y += stepY)
            {
                var row = new ReadOnlySpan<byte>((byte*)data.Scan0 + (long)y * stride, data.Width * 4);
                for (int x = 0; x < data.Width; x += stepX)
                {
                    int i = x * 4;
                    byte b = row[i], g = row[i + 1], r = row[i + 2], a = row[i + 3];
                    samples++;
                    if (a <= 4 || (r <= 6 && g <= 6 && b <= 6))
                        darkSamples++;
                }
            }

            return samples > 0 && darkSamples >= (int)(samples * 0.9);
        }
        finally
        {
            bitmap.UnlockBits(data);
        }
    }

    private static void DrawCursor(Bitmap bitmap, Rectangle captureBounds)
    {
        var cursorInfo = new User32.CURSORINFO
        {
            cbSize = Marshal.SizeOf<User32.CURSORINFO>()
        };

        if (!User32.GetCursorInfo(ref cursorInfo))
            return;

        if ((cursorInfo.flags & User32.CURSOR_SHOWING) == 0 || cursorInfo.hCursor == IntPtr.Zero)
            return;

        if (cursorInfo.ptScreenPos.X < captureBounds.Left || cursorInfo.ptScreenPos.X >= captureBounds.Right ||
            cursorInfo.ptScreenPos.Y < captureBounds.Top || cursorInfo.ptScreenPos.Y >= captureBounds.Bottom)
            return;

        if (!User32.GetIconInfo(cursorInfo.hCursor, out var iconInfo))
            return;

        try
        {
            using var cursorIcon = (System.Drawing.Icon)System.Drawing.Icon.FromHandle(cursorInfo.hCursor).Clone();
            using var cursorBmp = cursorIcon.ToBitmap();
            using var g = Graphics.FromImage(bitmap);
            int x = cursorInfo.ptScreenPos.X - captureBounds.X - (int)iconInfo.xHotspot;
            int y = cursorInfo.ptScreenPos.Y - captureBounds.Y - (int)iconInfo.yHotspot;
            g.DrawImageUnscaled(cursorBmp, x, y);
        }
        finally
        {
            if (iconInfo.hbmMask != IntPtr.Zero)
                Gdi32.DeleteObject(iconInfo.hbmMask);
            if (iconInfo.hbmColor != IntPtr.Zero)
                Gdi32.DeleteObject(iconInfo.hbmColor);
        }
    }

    private static void DrawCursor(IntPtr hdc, Rectangle captureBounds)
    {
        var cursorInfo = new User32.CURSORINFO
        {
            cbSize = Marshal.SizeOf<User32.CURSORINFO>()
        };

        if (!User32.GetCursorInfo(ref cursorInfo))
            return;

        if ((cursorInfo.flags & User32.CURSOR_SHOWING) == 0 || cursorInfo.hCursor == IntPtr.Zero)
            return;

        if (cursorInfo.ptScreenPos.X < captureBounds.Left || cursorInfo.ptScreenPos.X >= captureBounds.Right ||
            cursorInfo.ptScreenPos.Y < captureBounds.Top || cursorInfo.ptScreenPos.Y >= captureBounds.Bottom)
            return;

        if (!User32.GetIconInfo(cursorInfo.hCursor, out var iconInfo))
            return;

        try
        {
            int x = cursorInfo.ptScreenPos.X - captureBounds.X - (int)iconInfo.xHotspot;
            int y = cursorInfo.ptScreenPos.Y - captureBounds.Y - (int)iconInfo.yHotspot;
            User32.DrawIconEx(hdc, x, y, cursorInfo.hCursor, 0, 0, 0, IntPtr.Zero, User32.DI_NORMAL);
        }
        finally
        {
            if (iconInfo.hbmMask != IntPtr.Zero)
                Gdi32.DeleteObject(iconInfo.hbmMask);
            if (iconInfo.hbmColor != IntPtr.Zero)
                Gdi32.DeleteObject(iconInfo.hbmColor);
        }
    }

    internal sealed class RecordingFrameCapturer : IDisposable
    {
        private readonly Rectangle _region;
        private readonly bool _includeCursor;
        private readonly IntPtr _hdcScreen;
        private readonly ScreenRegionStream _stream;
        private GdiScreenReader? _reader;
        private readonly RecordingInputOverlay? _input;
        private bool _disposed;

        public RecordingFrameCapturer(Rectangle region, bool includeCursor, RecordingInputOverlay? input)
        {
            _input = input;
            _region = region;
            _includeCursor = includeCursor;
            try
            {
                _hdcScreen = User32.GetDC(IntPtr.Zero);
                if (_hdcScreen == IntPtr.Zero)
                    throw new InvalidOperationException("Screen capture failed (GetDC returned null).");
                _stream = new ScreenRegionStream(region);
            }
            catch
            {
                if (_hdcScreen != IntPtr.Zero)
                    User32.ReleaseDC(IntPtr.Zero, _hdcScreen);
                throw;
            }
        }

        public unsafe byte[] CaptureToBuffer(byte[] buffer, Action<Bitmap>? preview)
        {
            ThrowIfDisposed();
            int stride = checked(_region.Width * 4);
            int length = checked(stride * _region.Height);
            if (buffer.Length != length)
                buffer = new byte[length];

            // Draw directly into the encoder's reusable buffer. Neither the bitmap nor its
            // graphics may outlive the pin. The preview callback makes its own scaled copy.
            fixed (byte* pixels = buffer)
            {
                using var frame = new Bitmap(_region.Width, _region.Height, stride, PixelFormat.Format32bppArgb, (IntPtr)pixels);
                CaptureCurrentFrame(frame);
                preview?.Invoke(frame);
            }
            return buffer;
        }

        private void CaptureCurrentFrame(Bitmap frame)
        {
            if (!_stream.Update())
            {
                _reader ??= new GdiScreenReader(_region.Size);
                _reader.Read(_hdcScreen, _region.Location, RecordingBitBltRasterOperation);
                _reader.CopyTo(frame, keepOpaque: false);
            }

            _stream.CopyTo(frame);
            if (_input is null && !_includeCursor)
                return;

            using var graphics = Graphics.FromImage(frame);
            _input?.Draw(graphics, _region);
            if (_includeCursor)
            {
                IntPtr hdc = graphics.GetHdc();
                try { DrawCursor(hdc, _region); }
                finally { graphics.ReleaseHdc(hdc); }
            }
        }

        public Bitmap CaptureBitmap()
        {
            ThrowIfDisposed();
            var frame = new Bitmap(_region.Width, _region.Height, PixelFormat.Format32bppArgb);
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

        public void Dispose()
        {
            if (_disposed)
                return;

            _disposed = true;
            _stream.Dispose();
            _reader?.Dispose();
            if (_hdcScreen != IntPtr.Zero)
                User32.ReleaseDC(IntPtr.Zero, _hdcScreen);
        }

        private void ThrowIfDisposed()
        {
            if (_disposed)
                throw new ObjectDisposedException(nameof(RecordingFrameCapturer));
        }
    }
}
