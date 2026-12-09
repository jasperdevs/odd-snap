using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using OddSnap.Services;
using Vortice.Direct3D11;

namespace OddSnap.Capture;

/// <summary>
/// Gives a screenshot of a window the shape the window has. Windows 11 rounds the corners of windows, and a
/// rectangle cut from the screen has a bit of whatever was behind the window in each of them. Windows knows the
/// real shape: it can hand over a window alone, see-through where the window is not.
/// </summary>
internal static class WindowShape
{
    private static readonly TimeSpan FirstPictureTimeout = TimeSpan.FromMilliseconds(400);

    /// <summary>The rounding of a window is never larger than this, at any display scale.</summary>
    private const int LargestCorner = 28;

    /// <summary>Only Windows 11 rounds windows, and only there a window can be read without a yellow border around it.</summary>
    public static bool IsAvailable => MonitorFrameStream.CanHideBorder;

    /// <summary>
    /// Makes the corners of <paramref name="picture"/>, a screenshot of exactly this window, see-through where the
    /// window is rounded. Leaves it alone when the shape can't be told.
    /// </summary>
    /// <returns>Whether anything changed.</returns>
    public static bool RoundCorners(Bitmap picture, IntPtr window)
    {
        if (!IsAvailable || window == IntPtr.Zero || picture.Width < LargestCorner * 2 || picture.Height < LargestCorner * 2)
            return false;

        try
        {
            using var alone = Read(window);
            return alone is not null && ApplyCorners(picture, alone);
        }
        catch (Exception ex)
        {
            // A window of an elevated program, one that closed meanwhile, a graphics driver that refuses.
            AppDiagnostics.LogWarning("capture.window-shape", ex.Message, ex);
            return false;
        }
    }

    /// <summary>
    /// Copies how see-through the corners are. Only the corners: inside a window some programs leave that value
    /// undefined, which would punch holes into the picture.
    /// </summary>
    /// <param name="alone">The window alone, with colors already multiplied by how solid they are.</param>
    internal static unsafe bool ApplyCorners(Bitmap picture, Bitmap alone)
    {
        // Windows hands over some windows with an empty edge around them.
        var shape = SolidBounds(alone);
        if (shape.Width != picture.Width || shape.Height != picture.Height)
            return false;

        var area = new Rectangle(0, 0, picture.Width, picture.Height);
        var to = picture.LockBits(area, ImageLockMode.ReadWrite, PixelFormat.Format32bppArgb);
        var from = alone.LockBits(shape, ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
        bool changed = false;
        try
        {
            int Solid(int x, int y) => ((byte*)from.Scan0 + y * from.Stride)[x * 4 + 3];

            foreach (var corner in Corners(area))
            {
                // The very corner is outside the window: what is there is a trace of its shadow, which is
                // everywhere below the window too. The line around a window is half see-through along its
                // straight edges as well, where it has to stay. Both are taken out of the measure.
                int outerX = corner.Left == 0 ? corner.Left : corner.Right - 1, innerX = corner.Left == 0 ? corner.Right - 1 : corner.Left;
                int outerY = corner.Top == 0 ? corner.Top : corner.Bottom - 1, innerY = corner.Top == 0 ? corner.Bottom - 1 : corner.Top;
                int shadow = Solid(outerX, outerY), lineAlongRow = Solid(innerX, outerY), lineAlongColumn = Solid(outerX, innerY);

                for (int y = corner.Top; y < corner.Bottom; y++)
                {
                    byte* source = (byte*)from.Scan0 + y * from.Stride, target = (byte*)to.Scan0 + y * to.Stride;
                    for (int x = corner.Left; x < corner.Right; x++)
                    {
                        byte* s = source + x * 4, t = target + x * 4;
                        int full = y == outerY ? lineAlongRow : x == outerX ? lineAlongColumn : 255;
                        if (full <= shadow)
                            continue; // no rounding to be seen here, like on a maximized window
                        int solid = Math.Clamp((s[3] - shadow) * 255 / (full - shadow), 0, 255);
                        if (solid == 255)
                            continue;

                        changed = true;
                        // Less than this is the shadow being a little uneven, not the window.
                        if (solid < 12 || s[3] == 0)
                        {
                            t[0] = t[1] = t[2] = t[3] = 0;
                            continue;
                        }

                        // On the edge the screen shows the window mixed with what was behind it. The window's own color is known.
                        t[0] = (byte)Math.Min(255, s[0] * 255 / s[3]);
                        t[1] = (byte)Math.Min(255, s[1] * 255 / s[3]);
                        t[2] = (byte)Math.Min(255, s[2] * 255 / s[3]);
                        t[3] = (byte)solid;
                    }
                }
            }
        }
        finally
        {
            alone.UnlockBits(from);
            picture.UnlockBits(to);
        }

        return changed;
    }

    private static Rectangle[] Corners(Rectangle area)
    {
        int size = LargestCorner;
        return
        [
            new(area.Left, area.Top, size, size),
            new(area.Right - size, area.Top, size, size),
            new(area.Left, area.Bottom - size, size, size),
            new(area.Right - size, area.Bottom - size, size, size),
        ];
    }

    /// <summary>The picture without rows and columns at its edges that are see-through all the way.</summary>
    private static unsafe Rectangle SolidBounds(Bitmap picture)
    {
        var data = picture.LockBits(new Rectangle(0, 0, picture.Width, picture.Height), ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
        try
        {
            bool RowHasPixels(int y)
            {
                byte* row = (byte*)data.Scan0 + y * data.Stride;
                for (int x = 0; x < data.Width; x++)
                    if (row[x * 4 + 3] != 0)
                        return true;
                return false;
            }

            bool ColumnHasPixels(int x)
            {
                for (int y = 0; y < data.Height; y++)
                    if (((byte*)data.Scan0 + y * data.Stride)[x * 4 + 3] != 0)
                        return true;
                return false;
            }

            int top = 0, bottom = data.Height, left = 0, right = data.Width;
            while (top < bottom && !RowHasPixels(top)) top++;
            while (bottom > top && !RowHasPixels(bottom - 1)) bottom--;
            while (left < right && !ColumnHasPixels(left)) left++;
            while (right > left && !ColumnHasPixels(right - 1)) right--;
            return Rectangle.FromLTRB(left, top, right, bottom);
        }
        finally
        {
            picture.UnlockBits(data);
        }
    }

    /// <summary>The window as Windows draws it, alone. Null when no picture came in time.</summary>
    private static unsafe Bitmap? Read(IntPtr window)
    {
        var (device, context) = DxgiScreenCapture.CreateDevice();
        try
        {
            using var stream = MonitorFrameStream.OfWindow(device, window);
            if (!stream.WaitForFrame(FirstPictureTimeout))
                return null;

            Bitmap? result = null;
            stream.TryUseNewest(frame =>
            {
                int width = (int)frame.Description.Width, height = (int)frame.Description.Height;
                using var readable = DxgiScreenCapture.CreateStagingTexture(device, width, height);
                context.CopyResource(readable, frame);
                var map = context.Map(readable, 0, MapMode.Read, Vortice.Direct3D11.MapFlags.None);
                try
                {
                    result = new Bitmap(width, height, PixelFormat.Format32bppArgb);
                    var data = result.LockBits(new Rectangle(0, 0, width, height), ImageLockMode.WriteOnly, PixelFormat.Format32bppArgb);
                    try
                    {
                        for (int y = 0; y < height; y++)
                            Buffer.MemoryCopy((byte*)map.DataPointer + y * (long)map.RowPitch, (byte*)data.Scan0 + y * data.Stride, width * 4, width * 4);
                    }
                    finally { result.UnlockBits(data); }
                }
                finally { context.Unmap(readable, 0); }
            });
            return result;
        }
        finally
        {
            context.Dispose();
            device.Dispose();
        }
    }
}
