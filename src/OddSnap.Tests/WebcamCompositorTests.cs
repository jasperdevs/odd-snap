using System.Drawing;
using OddSnap.Capture;
using OddSnap.Models;
using Xunit;

namespace OddSnap.Tests;

public sealed class WebcamCompositorTests
{
    [Theory]
    [InlineData(WebcamPosition.BottomRight, true, true)]
    [InlineData(WebcamPosition.BottomLeft, false, true)]
    [InlineData(WebcamPosition.TopRight, true, false)]
    [InlineData(WebcamPosition.TopLeft, false, false)]
    public void BoxSitsInTheChosenCorner(WebcamPosition position, bool right, bool bottom)
    {
        var box = WebcamCompositor.GetBox(1920, 1080, 1280, 720, new WebcamOptions(null, position, WebcamSize.Medium));

        Assert.True(box.Left >= 0 && box.Top >= 0 && box.Right <= 1920 && box.Bottom <= 1080);
        Assert.Equal(right, box.Left > 960);
        Assert.Equal(bottom, box.Top > 540);
        // Keeps the camera's aspect ratio.
        Assert.InRange(box.Width / (double)box.Height, 1.75, 1.80);
    }

    [Fact]
    public void BoxStaysInsideNarrowRecordings()
    {
        var box = WebcamCompositor.GetBox(300, 1000, 1280, 720, new WebcamOptions(null, WebcamPosition.BottomRight, WebcamSize.Large));

        Assert.False(box.IsEmpty);
        Assert.True(box.Right <= 300 && box.Bottom <= 1000);
        Assert.True(box.Width <= 150);
    }

    [Fact]
    public void DrawCopiesMirroredCameraPixelsIntoTheBox()
    {
        const int frameW = 200, frameH = 100, camW = 4, camH = 2;
        var frame = new byte[frameW * frameH * 4];
        var camera = new byte[camW * camH * 4];
        // Left half of the camera red, right half blue (BGRA).
        for (int y = 0; y < camH; y++)
            for (int x = 0; x < camW; x++)
            {
                int i = (y * camW + x) * 4;
                camera[i + (x < camW / 2 ? 2 : 0)] = 255;
                camera[i + 3] = 255;
            }

        var options = new WebcamOptions(null, WebcamPosition.TopLeft, WebcamSize.Large);
        WebcamCompositor.Draw(frame, frameW, frameH, camera, camW, camH, options);

        var box = WebcamCompositor.GetBox(frameW, frameH, camW, camH, options);
        int midY = box.Top + box.Height / 2;
        int leftPixel = (midY * frameW + box.Left + 2) * 4;
        int rightPixel = (midY * frameW + box.Right - 3) * 4;

        // Mirrored like a selfie view: the camera's right half appears on the left.
        Assert.Equal(255, frame[leftPixel]);      // blue
        Assert.Equal(255, frame[rightPixel + 2]); // red
        // Outside the box is untouched.
        Assert.Equal(0, frame[((frameH - 1) * frameW + frameW - 1) * 4 + 3]);
    }

    [Fact]
    public void CornersAreRoundedAndCenterIsSolid()
    {
        Assert.Equal(0f, WebcamCompositor.CornerCoverage(0.5f, 0.5f, 100, 60, 10f));
        Assert.Equal(1f, WebcamCompositor.CornerCoverage(50f, 30f, 100, 60, 10f));
        Assert.Equal(1f, WebcamCompositor.CornerCoverage(50f, 0.5f, 100, 60, 10f));
    }
}
