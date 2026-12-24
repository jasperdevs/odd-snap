using System.Collections.Concurrent;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using AnimatedGif;
using OddSnap.Helpers;
using OddSnap.Services;

namespace OddSnap.Capture;

public sealed partial class GifRecorder
{
    private static void EncodeAnimatedGif(string outputPath, string[] frameFiles, double fps)
    {
        using var gif = AnimatedGif.AnimatedGif.Create(outputPath, (int)Math.Round(1000 / fps));
        for (int i = 0; i < frameFiles.Length; i++)
        {
            using var img = Image.FromFile(frameFiles[i]);
            gif.AddFrame(img, delay: GetFrameDelayMs(i, fps), quality: GifQuality.Bit8);
        }
    }
}
