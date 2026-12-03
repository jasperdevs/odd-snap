using System.Drawing;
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

        for (int y = 0; y < box.Height; y++)
        {
            int frameY = box.Y + y;
            if (frameY >= frameHeight) break;
            int srcY = Math.Min(cameraHeight - 1, (int)((y + 0.5) * scaleY));
            int srcRow = srcY * cameraWidth * 4;
            int dstRow = frameY * frameWidth * 4;

            for (int x = 0; x < box.Width; x++)
            {
                int frameX = box.X + x;
                if (frameX >= frameWidth) break;

                float coverage = CornerCoverage(x + 0.5f, y + 0.5f, box.Width, box.Height, radius);
                if (coverage <= 0f)
                    continue;

                int srcX = Math.Min(cameraWidth - 1, (int)((x + 0.5) * scaleX));
                if (options.Mirror)
                    srcX = cameraWidth - 1 - srcX;

                int s = srcRow + srcX * 4;
                int d = dstRow + frameX * 4;
                if (coverage >= 1f)
                {
                    frame[d] = camera[s];
                    frame[d + 1] = camera[s + 1];
                    frame[d + 2] = camera[s + 2];
                }
                else
                {
                    frame[d] = Blend(frame[d], camera[s], coverage);
                    frame[d + 1] = Blend(frame[d + 1], camera[s + 1], coverage);
                    frame[d + 2] = Blend(frame[d + 2], camera[s + 2], coverage);
                }
                frame[d + 3] = 255;
            }
        }
    }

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
