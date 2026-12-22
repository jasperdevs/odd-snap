using System.Drawing;
using System.Drawing.Imaging;

namespace OddSnap.Services;

/// <summary>
/// Paints the colors behind a screenshot. Colors are mixed in OKLab, where halfway between two colors also looks
/// halfway, so orange and violet do not turn gray in between. A little noise hides the steps between shades.
/// </summary>
internal static class BackdropPainter
{
    private const int GridSize = 96;

    /// <summary>Where the colors of a blend sit, as shares of the width and height, and how far each one reaches.</summary>
    private static readonly (float X, float Y, float Reach)[][] Layouts =
    [
        [(0.05f, 0.05f, 0.55f), (0.95f, 0.15f, 0.50f), (0.20f, 0.95f, 0.50f), (0.90f, 0.95f, 0.60f), (0.50f, 0.45f, 0.30f)],
        [(0.00f, 0.30f, 0.50f), (0.60f, 0.00f, 0.45f), (1.00f, 0.55f, 0.50f), (0.35f, 1.00f, 0.60f), (0.55f, 0.60f, 0.28f)],
        [(0.10f, 0.00f, 0.60f), (1.00f, 0.00f, 0.45f), (0.75f, 0.70f, 0.40f), (0.00f, 1.00f, 0.60f), (0.35f, 0.50f, 0.30f)],
    ];

    internal readonly record struct Lab(float L, float A, float B)
    {
        public static Lab operator +(Lab a, Lab b) => new(a.L + b.L, a.A + b.A, a.B + b.B);
        public static Lab operator *(Lab a, float k) => new(a.L * k, a.A * k, a.B * k);
        public float Chroma => MathF.Sqrt(A * A + B * B);
        public float Hue => MathF.Atan2(B, A);
    }

    /// <param name="layout">Picks one of a few arrangements, so looks with similar colors still differ.</param>
    public static void Paint(Bitmap target, Color[] colors, int layout)
    {
        var grid = colors.Length == 1 ? null : Blend(colors.Select(ToLab).ToArray(), Layouts[layout % Layouts.Length], target.Size);
        if (grid is null)
        {
            using var g = Graphics.FromImage(target);
            g.Clear(colors[0]);
            return;
        }

        Fill(target, grid, GridSize, GridSize);
    }

    public static void Paint(Bitmap target, BackdropWaves.Look waves)
    {
        var (grid, width, height) = BackdropWaves.Paint(waves, target.Size);
        Fill(target, grid, width, height);
    }

    /// <summary>Light values on a small grid. The blend is so smooth that everything in between can be interpolated.</summary>
    private static float[] Blend(Lab[] colors, (float X, float Y, float Reach)[] spots, Size size)
    {
        // Spots keep their shape on wide and tall pictures.
        float wide = Math.Max(1, (float)size.Width / size.Height), tall = Math.Max(1, (float)size.Height / size.Width);
        var grid = new float[GridSize * GridSize * 3];
        for (int y = 0; y < GridSize; y++)
        {
            for (int x = 0; x < GridSize; x++)
            {
                float u = x / (GridSize - 1f), v = y / (GridSize - 1f), total = 0;
                var sum = new Lab();
                for (int i = 0; i < spots.Length; i++)
                {
                    float dx = (u - spots[i].X) * wide / MathF.Max(wide, tall), dy = (v - spots[i].Y) * tall / MathF.Max(wide, tall);
                    float weight = MathF.Exp(-(dx * dx + dy * dy) / (2 * spots[i].Reach * spots[i].Reach * 0.32f)) + 1e-4f;
                    sum += colors[i % colors.Length] * weight;
                    total += weight;
                }

                var (r, g, b) = ToEncoded(sum * (1 / total));
                int at = (y * GridSize + x) * 3;
                grid[at] = r;
                grid[at + 1] = g;
                grid[at + 2] = b;
            }
        }

        return grid;
    }

    private static unsafe void Fill(Bitmap target, float[] grid, int columns, int rows)
    {
        int width = target.Width, height = target.Height;
        var data = target.LockBits(new Rectangle(0, 0, width, height), ImageLockMode.WriteOnly, PixelFormat.Format32bppArgb);
        try
        {
            nint origin = data.Scan0;
            int stride = data.Stride;
            Parallel.For(0, height, y =>
            {
                byte* pixel = (byte*)origin + y * (long)stride;
                float v = (y + 0.5f) / height * (rows - 1);
                int row = Math.Min(rows - 2, (int)v);
                float down = v - row;
                uint noise = (uint)y * 2654435761u + 12345u;
                for (int x = 0; x < width; x++, pixel += 4)
                {
                    float u = (x + 0.5f) / width * (columns - 1);
                    int column = Math.Min(columns - 2, (int)u);
                    float right = u - column;
                    int a = (row * columns + column) * 3, b = a + 3, c = a + columns * 3, d = c + 3;
                    noise ^= noise << 13;
                    noise ^= noise >> 17;
                    noise ^= noise << 5;
                    float grain = (noise & 0xFFFF) / 65536f; // spreads the rounding, at most one step
                    for (int channel = 0; channel < 3; channel++)
                    {
                        float top = grid[a + channel] + (grid[b + channel] - grid[a + channel]) * right;
                        float bottom = grid[c + channel] + (grid[d + channel] - grid[c + channel]) * right;
                        pixel[2 - channel] = (byte)Math.Clamp((int)((top + (bottom - top) * down) * 255 + grain), 0, 255);
                    }

                    pixel[3] = 255;
                }
            });
        }
        finally { target.UnlockBits(data); }
    }

    /// <summary>Colors that go with a screenshot: its own strongest color and neighbors of it, lighter or darker than the picture.</summary>
    public static Color[] MatchColors(Bitmap source)
    {
        var (accent, lightness) = FindAccent(source);
        // A white page needs some color behind it to stand out; a dark one looks best on something deep, not glaring.
        bool dark = lightness < 0.5f;
        float hue = accent.Hue, chroma = Math.Clamp(accent.Chroma, 0, dark ? 0.095f : 0.125f);
        if (chroma < 0.025f)
        {
            // A picture without color gets a quiet blue gray instead of a made-up one.
            hue = -1.75f;
            chroma = 0.03f;
        }

        Lab At(float l, float turn, float strength) => new(l, MathF.Cos(hue + turn) * chroma * strength, MathF.Sin(hue + turn) * chroma * strength);
        return (dark
            ? new[] { At(0.60f, 0.30f, 1f), At(0.47f, 0f, 1.1f), At(0.40f, -0.45f, 1f), At(0.28f, -0.7f, 0.9f), At(0.52f, 0.6f, 0.9f) }
            : new[] { At(0.91f, 0.5f, 0.6f), At(0.80f, 0.1f, 1.05f), At(0.74f, -0.35f, 1.1f), At(0.66f, -0.8f, 1.1f), At(0.85f, 0.8f, 0.8f) })
            .Select(FromLab).ToArray();
    }

    private static (Lab Accent, float Lightness) FindAccent(Bitmap source)
    {
        // Colors vote for their direction on the color wheel; vivid ones count more than pale ones.
        const int slices = 24;
        var votes = new (Lab Sum, float Weight)[slices];
        float lightness = 0;
        int count = 0, stepX = Math.Max(1, source.Width / 96), stepY = Math.Max(1, source.Height / 96);
        for (int y = stepY / 2; y < source.Height; y += stepY)
        {
            for (int x = stepX / 2; x < source.Width; x += stepX)
            {
                var color = ToLab(source.GetPixel(x, y));
                lightness += color.L;
                count++;
                float weight = color.Chroma * color.Chroma;
                if (color.Chroma < 0.02f || color.L is < 0.15f or > 0.97f)
                    continue;
                int slice = (int)((color.Hue + MathF.PI) / (2 * MathF.PI) * slices) % slices;
                votes[slice] = (votes[slice].Sum + color * weight, votes[slice].Weight + weight);
            }
        }

        var best = votes.MaxBy(vote => vote.Weight);
        return (best.Weight > 0 ? best.Sum * (1 / best.Weight) : default, count > 0 ? lightness / count : 1);
    }

    /// <summary>Makes the colors of a small picture stronger, and keeps it from getting too dark or too white to set off a screenshot.</summary>
    public static void Enliven(Bitmap tiny)
    {
        for (int y = 0; y < tiny.Height; y++)
        {
            for (int x = 0; x < tiny.Width; x++)
            {
                var color = ToLab(tiny.GetPixel(x, y));
                tiny.SetPixel(x, y, FromLab(new Lab(0.30f + color.L * 0.52f, color.A * 2.6f, color.B * 2.6f)));
            }
        }
    }

    /// <summary>The hills at another time of day: sky and grass each get their own colors, from dark to light.</summary>
    public static unsafe void Recolor(Bitmap hills, Color[] sky, Color[] grass)
    {
        var skyShades = Shades(sky);
        var grassShades = Shades(grass);
        var data = hills.LockBits(new Rectangle(0, 0, hills.Width, hills.Height), ImageLockMode.ReadWrite, PixelFormat.Format32bppArgb);
        try
        {
            for (int y = 0; y < data.Height; y++)
            {
                byte* pixel = (byte*)data.Scan0 + y * (long)data.Stride;
                for (int x = 0; x < data.Width; x++, pixel += 4)
                {
                    int light = (pixel[2] * 299 + pixel[1] * 587 + pixel[0] * 114) / 1000;
                    // Grass has little blue in it. Blending instead of choosing keeps the horizon and the shadows smooth.
                    int isGrass = Math.Clamp((pixel[1] - pixel[0] - 4) * 8, 0, 256);
                    int above = skyShades[light], below = grassShades[light];
                    pixel[0] = Mix(above, below, isGrass, 0);
                    pixel[1] = Mix(above, below, isGrass, 8);
                    pixel[2] = Mix(above, below, isGrass, 16);
                }
            }
        }
        finally { hills.UnlockBits(data); }
    }

    private static byte Mix(int from, int to, int amount, int channel) =>
        (byte)(((from >> channel & 0xFF) * (256 - amount) + (to >> channel & 0xFF) * amount) >> 8);

    private static int[] Shades(Color[] colors)
    {
        var labs = colors.Select(ToLab).ToArray();
        return Enumerable.Range(0, 256).Select(light =>
        {
            float at = light / 255f * (labs.Length - 1);
            int index = Math.Min(labs.Length - 2, (int)at);
            return FromLab(labs[index] * (1 - (at - index)) + labs[index + 1] * (at - index)).ToArgb();
        }).ToArray();
    }

    internal static Lab ToLab(Color color)
    {
        static float Linear(byte value)
        {
            float c = value / 255f;
            return c <= 0.04045f ? c / 12.92f : MathF.Pow((c + 0.055f) / 1.055f, 2.4f);
        }

        float r = Linear(color.R), g = Linear(color.G), b = Linear(color.B);
        float l = MathF.Cbrt(0.4122214708f * r + 0.5363325363f * g + 0.0514459929f * b);
        float m = MathF.Cbrt(0.2119034982f * r + 0.6806995451f * g + 0.1073969566f * b);
        float s = MathF.Cbrt(0.0883024619f * r + 0.2817188376f * g + 0.6299787005f * b);
        return new Lab(
            0.2104542553f * l + 0.7936177850f * m - 0.0040720468f * s,
            1.9779984951f * l - 2.4285922050f * m + 0.4505937099f * s,
            0.0259040371f * l + 0.7827717662f * m - 0.8086757660f * s);
    }

    internal static (float R, float G, float B) ToEncoded(Lab color)
    {
        static float Encode(float c)
        {
            c = Math.Clamp(c, 0, 1);
            return c <= 0.0031308f ? c * 12.92f : 1.055f * MathF.Pow(c, 1 / 2.4f) - 0.055f;
        }

        float l = color.L + 0.3963377774f * color.A + 0.2158037573f * color.B;
        float m = color.L - 0.1055613458f * color.A - 0.0638541728f * color.B;
        float s = color.L - 0.0894841775f * color.A - 1.2914855480f * color.B;
        (l, m, s) = (l * l * l, m * m * m, s * s * s);
        return (Encode(4.0767416621f * l - 3.3077115913f * m + 0.2309699292f * s),
            Encode(-1.2684380046f * l + 2.6097574011f * m - 0.3413193965f * s),
            Encode(-0.0041960863f * l - 0.7034186147f * m + 1.7076147010f * s));
    }

    /// <summary>A color stronger than a screen can show gets paler, instead of shifting to another hue.</summary>
    private static Lab FitScreen(Lab color)
    {
        for (int i = 0; i < 12 && !Fits(color); i++)
            color = new Lab(color.L, color.A * 0.92f, color.B * 0.92f);
        return color;

        static bool Fits(Lab c)
        {
            float l = c.L + 0.3963377774f * c.A + 0.2158037573f * c.B, m = c.L - 0.1055613458f * c.A - 0.0638541728f * c.B, s = c.L - 0.0894841775f * c.A - 1.2914855480f * c.B;
            (l, m, s) = (l * l * l, m * m * m, s * s * s);
            float r = 4.0767416621f * l - 3.3077115913f * m + 0.2309699292f * s, g = -1.2684380046f * l + 2.6097574011f * m - 0.3413193965f * s, b = -0.0041960863f * l - 0.7034186147f * m + 1.7076147010f * s;
            return Math.Min(r, Math.Min(g, b)) >= -0.001f && Math.Max(r, Math.Max(g, b)) <= 1.001f;
        }
    }

    internal static Color FromLab(Lab color)
    {
        var (r, g, b) = ToEncoded(FitScreen(color));
        return Color.FromArgb(255, (int)MathF.Round(r * 255), (int)MathF.Round(g * 255), (int)MathF.Round(b * 255));
    }
}
