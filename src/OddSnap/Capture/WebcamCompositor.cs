using System.Drawing;
using System.Runtime.InteropServices;
using OddSnap.Models;

namespace OddSnap.Capture;

/// <summary>Draws a camera frame into a corner of a BGRA video frame, with rounded corners.</summary>
internal static class WebcamCompositor
{
    public static Rectangle GetBox(int frameWidth, int frameHeight, int cameraWidth, int cameraHeight, WebcamOptions options)
    {
        if (frameWidth <= 0 || frameHeight <= 0 || cameraWidth <= 0 || cameraHeight <= 0)
            return Rectangle.Empty;

        int margin = Math.Max(8, (int)Math.Round(Math.Min(frameWidth, frameHeight) * 0.03));
        int height = (int)Math.Round(frameHeight * options.HeightFraction);
        int width = (int)Math.Round(height * (cameraWidth / (double)cameraHeight));

        // Keep the box inside the frame on small or narrow recordings.
        int maxWidth = Math.Max(1, frameWidth / 2 - margin);
        if (width > maxWidth)
        {
            width = maxWidth;
            height = (int)Math.Round(width * (cameraHeight / (double)cameraWidth));
        }
        width = Math.Max(1, width);
        height = Math.Max(1, Math.Min(height, frameHeight - margin * 2));

        bool right = options.Position is WebcamPosition.BottomRight or WebcamPosition.TopRight;
        bool bottom = options.Position is WebcamPosition.BottomRight or WebcamPosition.BottomLeft;
        int x = right ? frameWidth - margin - width : margin;
        int y = bottom ? frameHeight - margin - height : margin;
        return new Rectangle(Math.Max(0, x), Math.Max(0, y), width, height);
    }

    public static void Draw(byte[] frame, int frameWidth, int frameHeight,
        byte[] camera, int cameraWidth, int cameraHeight, WebcamOptions options)
    {
        var box = GetBox(frameWidth, frameHeight, cameraWidth, cameraHeight, options);
        if (box.IsEmpty || frame.Length < frameWidth * frameHeight * 4 || camera.Length < cameraWidth * cameraHeight * 4)
            return;

        float radius = Math.Min(box.Width, box.Height) * 0.08f;
        double scaleX = cameraWidth / (double)box.Width;
        double scaleY = cameraHeight / (double)box.Height;
        int width = Math.Min(box.Width, frameWidth - box.X);
        if (width <= 0)
            return; // a recording smaller than the margin
        var to = MemoryMarshal.Cast<byte, uint>(frame.AsSpan());
        var from = MemoryMarshal.Cast<byte, uint>(camera.AsSpan());

        // This runs for every video frame, so what is the same in every row is worked out once.
        Span<int> columns = width <= 2048 ? stackalloc int[width] : new int[width];
        for (int x = 0; x < width; x++)
        {
            int column = Math.Min(cameraWidth - 1, (int)((x + 0.5) * scaleX));
            columns[x] = options.Mirror ? cameraWidth - 1 - column : column;
        }

        int corner = (int)Math.Ceiling(radius);
        for (int y = 0; y < box.Height; y++)
        {
            int frameY = box.Y + y;
            if (frameY >= frameHeight) break;
            int srcY = Math.Min(cameraHeight - 1, (int)((y + 0.5) * scaleY));
            var source = from.Slice(srcY * cameraWidth, cameraWidth);
            var target = to.Slice(frameY * frameWidth + box.X, width);
            bool rounded = y < corner || y >= box.Height - corner;

            for (int x = 0; x < width; x++)
            {
                uint pixel = source[columns[x]];
                // Only the corners are see-through anywhere.
                if (rounded && (x < corner || x >= box.Width - corner))
                {
                    float coverage = CornerCoverage(x + 0.5f, y + 0.5f, box.Width, box.Height, radius);
                    if (coverage <= 0f)
                        continue;
                    if (coverage < 1f)
                        pixel = Blend(target[x], pixel, coverage);
                }

                target[x] = pixel | 0xFF000000;
            }
        }
    }

    private static uint Blend(uint under, uint over, float amount)
        => Blend((byte)under, (byte)over, amount) |
           (uint)Blend((byte)(under >> 8), (byte)(over >> 8), amount) << 8 |
           (uint)Blend((byte)(under >> 16), (byte)(over >> 16), amount) << 16;

    private static byte Blend(byte under, byte over, float amount)
        => (byte)Math.Round(under + (over - under) * amount);

    /// <summary>How much of a pixel lies inside a rounded rectangle (anti-aliased corners).</summary>
    internal static float CornerCoverage(float px, float py, int width, int height, float radius)
    {
        if (radius <= 0f)
            return 1f;

        float cx = px < radius ? radius : px > width - radius ? width - radius : px;
        float cy = py < radius ? radius : py > height - radius ? height - radius : py;
        float dx = px - cx, dy = py - cy;
        if (dx == 0f && dy == 0f)
            return 1f;

        float distance = MathF.Sqrt(dx * dx + dy * dy);
        return Math.Clamp(radius + 0.5f - distance, 0f, 1f);
    }
}
