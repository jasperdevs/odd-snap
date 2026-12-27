using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.IO;

namespace OddSnap.Services;

public static class LocalStickerEngineService
{
    private sealed record ModelDef(string Label, string Description, string SourceUrl, string FileName, string ModelId);

    private static readonly IReadOnlyDictionary<LocalStickerEngine, ModelDef> Models = new Dictionary<LocalStickerEngine, ModelDef>
    {
        [LocalStickerEngine.BriaRmbg] = new(
            "BRIA RMBG (Recommended, Best quality)",
            "Recommended default. Best quality overall, with a bit more processing cost.",
            "https://huggingface.co/briaai/RMBG-2.0",
            "bria-rmbg-2.0.onnx",
            "bria-rmbg"),
        [LocalStickerEngine.U2Netp] = new(
            "U2Netp (Fastest, Lowest quality)",
            "Fastest option. Lightest model, but the roughest edges.",
            "https://github.com/xuebinqin/U-2-Net",
            "u2netp.onnx",
            "u2netp"),
        [LocalStickerEngine.U2Net] = new(
            "U2Net (Older, Middle quality)",
            "Older general-use model. Middle-of-the-road quality and speed.",
            "https://github.com/xuebinqin/U-2-Net",
            "u2net.onnx",
            "u2net"),
        [LocalStickerEngine.BiRefNetLite] = new(
            "BiRefNet Lite (High quality)",
            "High-quality model. Heavier than BRIA RMBG, often strong on detailed subjects.",
            "https://github.com/ZhengPeng7/BiRefNet",
            "BiRefNet-general-bb_swin_v1_tiny-epoch_232.onnx",
            "birefnet-general-lite"),
        [LocalStickerEngine.IsNetGeneralUse] = new(
            "ISNet General Use (Balanced)",
            "Balanced quality and speed. Solid middle option for mixed content.",
            "https://github.com/xuebinqin/DIS",
            "isnet-general-use.onnx",
            "isnet-general-use")
    };

    public static string GetEngineLabel(LocalStickerEngine engine) => Models[engine].Label;
    public static string GetProjectUrl(LocalStickerEngine engine) => Models[engine].SourceUrl;

    public static bool IsModelDownloaded(LocalStickerEngine engine) => RembgRuntimeService.IsModelCached(engine);

    public static string GetModelPath(LocalStickerEngine engine) => RembgRuntimeService.GetModelPath(engine);

    public static bool RemoveDownloadedModel(LocalStickerEngine engine) => RembgRuntimeService.RemoveCachedModel(engine);

    public static async Task<RuntimeModelInstallResult> DownloadModelAsync(LocalStickerEngine engine, StickerExecutionProvider provider, IProgress<string>? progress = null, CancellationToken cancellationToken = default)
    {
        try
        {
            await RembgRuntimeService.EnsureModelReadyAsync(engine, provider, progress, cancellationToken).ConfigureAwait(false);
            var modelPath = GetModelPath(engine);
            return new RuntimeModelInstallResult(true, $"Prepared {GetEngineLabel(engine)}.", modelPath, GetProjectUrl(engine));
        }
        catch (Exception ex) when (ex is not OperationCanceledException)
        {
            return new RuntimeModelInstallResult(false, ex.Message, null, GetProjectUrl(engine));
        }
    }

    public static Bitmap Process(Bitmap input, LocalStickerEngine engine, StickerExecutionProvider executionProvider)
    {
        return RembgRuntimeService.RemoveBackgroundAsync(input, engine, executionProvider).GetAwaiter().GetResult();
    }

    public static Bitmap ApplyPresentationEffects(Bitmap source, bool addStroke, bool addShadow)
    {
        if (!addStroke && !addShadow)
            return new Bitmap(source);

        int padding = (addShadow ? 18 : 0) + (addStroke ? 4 : 0);
        var canvas = new Bitmap(source.Width + padding * 2, source.Height + padding * 2, PixelFormat.Format32bppArgb);
        var masks = new List<Mask>();
        if (addShadow)
        {
            masks.Add(new Mask(7, 8, MaskColors(Color.Black, 0.12f)));
            masks.Add(new Mask(5, 6, MaskColors(Color.Black, 0.09f)));
            masks.Add(new Mask(3, 4, MaskColors(Color.Black, 0.06f)));
        }

        if (addStroke)
        {
            var white = MaskColors(Color.White, 0.95f);
            foreach (var (dx, dy) in GetStrokeOffsets(3))
                masks.Add(new Mask(dx, dy, white));
        }

        DrawMasks(source, canvas, padding, masks);
        using var g = Graphics.FromImage(canvas);
        g.InterpolationMode = InterpolationMode.HighQualityBicubic;
        g.SmoothingMode = SmoothingMode.HighQuality;
        g.PixelOffsetMode = PixelOffsetMode.HighQuality;
        g.DrawImage(source, padding, padding, source.Width, source.Height);
        return canvas;
    }

    /// <summary>The picture in one color, moved by this much. What each alpha of the picture becomes is in <paramref name="Colors"/>.</summary>
    private readonly record struct Mask(int X, int Y, uint[] Colors);

    /// <summary>Draws one pixel of every alpha, for the exact colors that drawing the mask of a whole picture would give. Multiplied by their alpha.</summary>
    private static unsafe uint[] MaskColors(Color tint, float opacity)
    {
        using var alphas = new Bitmap(256, 1, PixelFormat.Format32bppArgb);
        for (int alpha = 0; alpha < 256; alpha++)
            alphas.SetPixel(alpha, 0, Color.FromArgb(alpha, Color.Black));
        using var mask = CreateAlphaTintBitmap(alphas, tint);
        using var drawn = new Bitmap(256, 1, PixelFormat.Format32bppPArgb);
        using (var g = Graphics.FromImage(drawn))
            DrawMask(g, mask, 0, 0, opacity);

        var data = drawn.LockBits(new Rectangle(0, 0, 256, 1), ImageLockMode.ReadOnly, PixelFormat.Format32bppPArgb);
        var colors = new Span<uint>((void*)data.Scan0, 256).ToArray();
        drawn.UnlockBits(data);
        return colors;
    }

    /// <summary>
    /// The same as drawing the masks over each other, which takes seconds for a large picture: they only show near the
    /// edges of the subject. Far from those there is nothing, or the subject covers them.
    /// </summary>
    private static unsafe void DrawMasks(Bitmap source, Bitmap canvas, int padding, List<Mask> masks)
    {
        const int Cell = 16;
        int width = source.Width, height = source.Height, canvasWidth = canvas.Width, canvasHeight = canvas.Height;
        // The farthest that any mask is moved to each side.
        int left = Math.Min(0, masks.Min(mask => mask.X)), top = Math.Min(0, masks.Min(mask => mask.Y)), right = masks.Max(mask => mask.X), bottom = masks.Max(mask => mask.Y);
        var from = source.LockBits(new Rectangle(0, 0, width, height), ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
        var to = canvas.LockBits(new Rectangle(0, 0, canvasWidth, canvasHeight), ImageLockMode.ReadWrite, PixelFormat.Format32bppArgb);
        try
        {
            Parallel.For(0, (canvasHeight + Cell - 1) / Cell, row =>
            {
                for (int x = 0; x < canvasWidth; x += Cell)
                {
                    var cell = Rectangle.FromLTRB(x, row * Cell, Math.Min(x + Cell, canvasWidth), Math.Min((row + 1) * Cell, canvasHeight));
                    if (HasEdge(Rectangle.FromLTRB(cell.Left - padding - right, cell.Top - padding - bottom, cell.Right - padding - left, cell.Bottom - padding - top)))
                        Draw(cell);
                }
            });
        }
        finally
        {
            source.UnlockBits(from);
            canvas.UnlockBits(to);
        }

        byte* AlphaRow(int y) => (byte*)from.Scan0 + (long)y * from.Stride + 3;

        bool HasEdge(Rectangle area)
        {
            var inside = Rectangle.Intersect(area, new Rectangle(0, 0, width, height));
            if (inside.Width <= 0 || inside.Height <= 0)
                return false;
            // Outside the picture there is nothing.
            int alpha = inside == area ? AlphaRow(inside.Y)[inside.X * 4] : 0;
            if (alpha is not (0 or 255))
                return true;
            for (int y = inside.Top; y < inside.Bottom; y++)
            {
                var alphas = AlphaRow(y);
                for (int x = inside.Left; x < inside.Right; x++)
                {
                    if (alphas[x * 4] != alpha)
                        return true;
                }
            }

            return false;
        }

        void Draw(Rectangle cell)
        {
            foreach (var (moveX, moveY, colors) in masks)
            {
                var area = Rectangle.Intersect(cell, new Rectangle(padding + moveX, padding + moveY, width, height));
                for (int y = area.Top; y < area.Bottom; y++)
                {
                    var alphas = AlphaRow(y - padding - moveY) - (padding + moveX) * 4;
                    var pixels = (uint*)((byte*)to.Scan0 + (long)y * to.Stride);
                    for (int x = area.Left; x < area.Right; x++)
                    {
                        uint over = colors[alphas[x * 4]], under = pixels[x], rest = 255 - (over >> 24);
                        if ((over | under) == 0)
                            continue;

                        // Black, white or a gray in between. GDI+ rounds down each time, which shows in the end, and Skia does not.
                        uint gray = (over & 255) + Part(Part(under & 255, under >> 24), rest), alpha = (over >> 24) + Part(under >> 24, rest);
#if WINDOWS
                        gray = gray * (0xFF0000 / alpha) >> 16;
#else
                        gray = (gray * 255 + alpha / 2) / alpha;
#endif
                        pixels[x] = alpha << 24 | Math.Min(255, gray) * 0x010101;
                    }
                }
            }
        }

        static uint Part(uint value, uint of) => (value * of + 127) / 255;
    }

    private static Bitmap CreateAlphaTintBitmap(Bitmap source, Color tint)
    {
        var result = new Bitmap(source.Width, source.Height, PixelFormat.Format32bppArgb);
        using var g = Graphics.FromImage(result);
        g.Clear(Color.Transparent);

        using var attributes = new ImageAttributes();
        var colorMatrix = new ColorMatrix(new[]
        {
            new[] { 0f, 0f, 0f, 0f, 0f },
            new[] { 0f, 0f, 0f, 0f, 0f },
            new[] { 0f, 0f, 0f, 0f, 0f },
            new[] { 0f, 0f, 0f, 1f, 0f },
            new[] { tint.R / 255f, tint.G / 255f, tint.B / 255f, 0f, 1f }
        });
        attributes.SetColorMatrix(colorMatrix, ColorMatrixFlag.Default, ColorAdjustType.Bitmap);
        g.DrawImage(source, new Rectangle(0, 0, source.Width, source.Height), 0, 0, source.Width, source.Height, GraphicsUnit.Pixel, attributes);
        return result;
    }

    private static void DrawMask(Graphics g, Bitmap mask, int x, int y, float opacity)
    {
        var cm = new ColorMatrix
        {
            Matrix00 = 1f,
            Matrix11 = 1f,
            Matrix22 = 1f,
            Matrix33 = opacity
        };
        using var attributes = new ImageAttributes();
        attributes.SetColorMatrix(cm, ColorMatrixFlag.Default, ColorAdjustType.Bitmap);
        g.DrawImage(mask, new Rectangle(x, y, mask.Width, mask.Height), 0, 0, mask.Width, mask.Height, GraphicsUnit.Pixel, attributes);
    }

    private static IEnumerable<(int dx, int dy)> GetStrokeOffsets(int radius)
    {
        for (int y = -radius; y <= radius; y++)
        {
            for (int x = -radius; x <= radius; x++)
            {
                if (x == 0 && y == 0) continue;
                if (x * x + y * y <= radius * radius)
                    yield return (x, y);
            }
        }
    }
}
