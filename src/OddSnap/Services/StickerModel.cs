using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.IO;
using System.Net.Http;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using Microsoft.ML.OnnxRuntime;
using Microsoft.ML.OnnxRuntime.Tensors;

namespace OddSnap.Services;

/// <summary>
/// Cuts the subject of a picture out of its background with one of the sticker models, inside OddSnap itself.
/// Does what the rembg package does with the same model files, so nothing else has to be installed.
/// </summary>
internal static class StickerModel
{
    /// <param name="Size">The model looks at the picture at this many pixels wide and tall.</param>
    /// <param name="Mean">What is taken off each color before the model sees it, and <paramref name="Spread"/> what it is divided by.</param>
    /// <param name="Squash">The model's answer still has to be brought between 0 and 1.</param>
    private sealed record Recipe(string Url, string? Md5, int Size, float[] Mean, float[] Spread, bool Squash = false);

    private static readonly float[] PhotoMean = [0.485f, 0.456f, 0.406f], PhotoSpread = [0.229f, 0.224f, 0.225f];
    private const string Releases = "https://github.com/danielgatis/rembg/releases/download/v0.0.0/";

    private static readonly IReadOnlyDictionary<LocalStickerEngine, Recipe> Recipes = new Dictionary<LocalStickerEngine, Recipe>
    {
        [LocalStickerEngine.U2Netp] = new(Releases + "u2netp.onnx", "8e83ca70e441ab06c318d82300c84806", 320, PhotoMean, PhotoSpread),
        [LocalStickerEngine.U2Net] = new(Releases + "u2net.onnx", "60024c5c889badc19c04ad937298a77b", 320, PhotoMean, PhotoSpread),
        [LocalStickerEngine.IsNetGeneralUse] = new(Releases + "isnet-general-use.onnx", "fc16ebd8b0c10d971d3513d564d01e29", 1024, [0.5f, 0.5f, 0.5f], [1f, 1f, 1f]),
        [LocalStickerEngine.BiRefNetLite] = new(Releases + "BiRefNet-general-bb_swin_v1_tiny-epoch_232.onnx", "4fab47adc4ff364be1713e97b7e66334", 1024, PhotoMean, PhotoSpread, Squash: true),
        [LocalStickerEngine.BriaRmbg] = new(Releases + "bria-rmbg-2.0.onnx", null, 1024, PhotoMean, PhotoSpread),
    };

    private static readonly HttpClient Http = new() { Timeout = Timeout.InfiniteTimeSpan, DefaultRequestHeaders = { { "User-Agent", "OddSnap/1.0" } } };

    /// <summary>The part that runs models comes for 64-bit Intel, AMD and ARM processors.</summary>
    public static bool IsSupported { get; } = RuntimeInformation.ProcessArchitecture is Architecture.X64 or Architecture.Arm64;

    /// <summary>Gets the model's file, to <paramref name="path"/>. A file that is not what it should be is not kept.</summary>
    public static async Task DownloadAsync(LocalStickerEngine engine, string path, IProgress<string>? progress, CancellationToken cancellationToken)
    {
        var recipe = Recipes[engine];
        Directory.CreateDirectory(Path.GetDirectoryName(path)!);
        string partial = path + ".part";
        try
        {
            using (var response = await Http.GetAsync(recipe.Url, HttpCompletionOption.ResponseHeadersRead, cancellationToken).ConfigureAwait(false))
            {
                response.EnsureSuccessStatusCode();
                long? total = response.Content.Headers.ContentLength;
                await using var source = await response.Content.ReadAsStreamAsync(cancellationToken).ConfigureAwait(false);
                await using var file = new FileStream(partial, FileMode.Create, FileAccess.Write, FileShare.None, 1 << 16);
                var buffer = new byte[1 << 16];
                long done = 0;
                int lastPercent = -1;
                for (int read; (read = await source.ReadAsync(buffer, cancellationToken).ConfigureAwait(false)) > 0;)
                {
                    await file.WriteAsync(buffer.AsMemory(0, read), cancellationToken).ConfigureAwait(false);
                    done += read;
                    int percent = total > 0 ? (int)(done * 100 / total.Value) : -1;
                    if (percent != lastPercent)
                    {
                        lastPercent = percent;
                        progress?.Report($"{LocalStickerEngineService.GetEngineLabel(engine)}: {percent}%");
                    }
                }
            }

            if (recipe.Md5 is { } expected)
            {
                await using var written = File.OpenRead(partial);
                string actual = Convert.ToHexString(await MD5.HashDataAsync(written, cancellationToken).ConfigureAwait(false));
                if (!actual.Equals(expected, StringComparison.OrdinalIgnoreCase))
                    throw new InvalidDataException("The sticker model did not arrive complete. Try downloading it again.");
            }

            File.Move(partial, path, overwrite: true);
        }
        finally
        {
            try { File.Delete(partial); }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException) { /* still in use: the next download replaces it */ }
        }
    }

    /// <summary>The picture with everything but its subject see-through.</summary>
    public static Bitmap RemoveBackground(Bitmap input, LocalStickerEngine engine, string modelPath)
    {
        var recipe = Recipes[engine];
        using var session = new InferenceSession(modelPath);
        string inputName = session.InputMetadata.Keys.First();
        using var results = session.Run([NamedOnnxValue.CreateFromTensor(inputName, Prepare(input, recipe))]);
        var answer = results[0].AsTensor<float>();
        // One picture, its first layer: how much each pixel belongs to the subject.
        int height = answer.Dimensions[^2], width = answer.Dimensions[^1];
        var values = answer.ToArray().AsSpan(0, width * height);
        using var mask = ToMask(values, width, height, recipe.Squash);
        return Cut(input, mask);
    }

    /// <summary>The picture as the model wants it: squeezed to its size, colors apart, in the model's own measure.</summary>
    private static unsafe DenseTensor<float> Prepare(Bitmap input, Recipe recipe)
    {
        int size = recipe.Size;
        using var small = new Bitmap(size, size, PixelFormat.Format24bppRgb);
        using (var g = Graphics.FromImage(small))
        {
            g.InterpolationMode = InterpolationMode.HighQualityBicubic;
            g.PixelOffsetMode = PixelOffsetMode.HighQuality;
            using var edges = new ImageAttributes();
            edges.SetWrapMode(WrapMode.TileFlipXY); // or the edges fade towards black
            g.DrawImage(input, new Rectangle(0, 0, size, size), 0, 0, input.Width, input.Height, GraphicsUnit.Pixel, edges);
        }

        var tensor = new DenseTensor<float>([1, 3, size, size]);
        var data = small.LockBits(new Rectangle(0, 0, size, size), ImageLockMode.ReadOnly, PixelFormat.Format24bppRgb);
        try
        {
            // The brightest value of the picture counts as 1.
            int brightest = 1;
            for (int y = 0; y < size; y++)
            {
                byte* row = (byte*)data.Scan0 + y * data.Stride;
                for (int x = 0; x < size * 3; x++)
                    brightest = Math.Max(brightest, row[x]);
            }

            var values = tensor.Buffer.Span;
            int plane = size * size;
            for (int y = 0; y < size; y++)
            {
                byte* row = (byte*)data.Scan0 + y * data.Stride;
                for (int x = 0; x < size; x++)
                {
                    int at = y * size + x;
                    // Windows keeps blue first, the model wants red first.
                    values[at] = ((float)row[x * 3 + 2] / brightest - recipe.Mean[0]) / recipe.Spread[0];
                    values[plane + at] = ((float)row[x * 3 + 1] / brightest - recipe.Mean[1]) / recipe.Spread[1];
                    values[plane * 2 + at] = ((float)row[x * 3] / brightest - recipe.Mean[2]) / recipe.Spread[2];
                }
            }
        }
        finally
        {
            small.UnlockBits(data);
        }

        return tensor;
    }

    /// <summary>The model's answer as a grey picture: white is the subject. Stretched so the surest pixel is white and the least sure black.</summary>
    internal static unsafe Bitmap ToMask(ReadOnlySpan<float> values, int width, int height, bool squash)
    {
        float lowest = float.MaxValue, highest = float.MinValue;
        var solid = new float[values.Length];
        for (int i = 0; i < values.Length; i++)
        {
            float value = squash ? 1f / (1f + MathF.Exp(-values[i])) : values[i];
            solid[i] = value;
            lowest = Math.Min(lowest, value);
            highest = Math.Max(highest, value);
        }

        float range = highest - lowest;
        var mask = new Bitmap(width, height, PixelFormat.Format32bppArgb);
        var data = mask.LockBits(new Rectangle(0, 0, width, height), ImageLockMode.WriteOnly, PixelFormat.Format32bppArgb);
        try
        {
            for (int y = 0; y < height; y++)
            {
                byte* row = (byte*)data.Scan0 + y * data.Stride;
                for (int x = 0; x < width; x++)
                {
                    byte grey = range <= 0 ? (byte)0 : (byte)Math.Clamp((solid[y * width + x] - lowest) / range * 255f, 0f, 255f);
                    row[x * 4] = row[x * 4 + 1] = row[x * 4 + 2] = grey;
                    row[x * 4 + 3] = 255;
                }
            }
        }
        finally
        {
            mask.UnlockBits(data);
        }

        return mask;
    }

    /// <summary>The picture, as see-through everywhere as the mask is dark there.</summary>
    internal static unsafe Bitmap Cut(Bitmap input, Bitmap mask)
    {
        using var fitted = new Bitmap(input.Width, input.Height, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(fitted))
        {
            g.InterpolationMode = InterpolationMode.HighQualityBicubic;
            g.PixelOffsetMode = PixelOffsetMode.HighQuality;
            using var edges = new ImageAttributes();
            edges.SetWrapMode(WrapMode.TileFlipXY);
            g.DrawImage(mask, new Rectangle(0, 0, input.Width, input.Height), 0, 0, mask.Width, mask.Height, GraphicsUnit.Pixel, edges);
        }

        var result = input.Clone(new Rectangle(0, 0, input.Width, input.Height), PixelFormat.Format32bppArgb);
        var area = new Rectangle(0, 0, result.Width, result.Height);
        var to = result.LockBits(area, ImageLockMode.ReadWrite, PixelFormat.Format32bppArgb);
        var from = fitted.LockBits(area, ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
        try
        {
            for (int y = 0; y < area.Height; y++)
            {
                byte* target = (byte*)to.Scan0 + y * to.Stride, source = (byte*)from.Scan0 + y * from.Stride;
                for (int x = 0; x < area.Width; x++)
                {
                    int solid = source[x * 4] * target[x * 4 + 3] / 255;
                    target[x * 4 + 3] = (byte)solid;
                    // What can't be seen has no color either: a file is smaller that way, and nothing of the background is left in it.
                    if (solid == 0)
                        target[x * 4] = target[x * 4 + 1] = target[x * 4 + 2] = 0;
                }
            }
        }
        finally
        {
            fitted.UnlockBits(from);
            result.UnlockBits(to);
        }

        return result;
    }
}
