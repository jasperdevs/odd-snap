using System.Drawing;

namespace OddSnap.Services;

/// <summary>
/// Backgrounds like the wallpapers of a new computer: broad folds, each lit along its edge and falling into the
/// shade of the next one.
/// </summary>
internal static class BackdropWaves
{
    /// <summary>Edges are softer than one step, so this is enough for any size.</summary>
    private const int Longest = 640;

    /// <summary>One look: what is behind the folds, and the light and dark side of each fold from back to front.</summary>
    /// <param name="Turn">Which way the folds run, in degrees.</param>
    internal sealed record Look(int Sky, int SkyLow, (int Light, int Dark)[] Folds, float Turn, float Phase, float Height);

    public static readonly IReadOnlyList<(string Name, Look Look)> All =
    [
        ("waves-1", new(0x0B1B5E, 0x3D6BFF, [(0x5B8CFF, 0x1B2FA8), (0x9A7BFF, 0x3A1FA0), (0xFF8FC8, 0x7A2BB8), (0xFFC1A0, 0xD2478F)], -18, 0.4f, 0.30f)),
        ("waves-2", new(0xFFD9A8, 0xFF9A62, [(0xFFB26B, 0xF0603C), (0xFF8A5C, 0xC9304A), (0xF25F7A, 0x7E1F5C), (0x9B3A8C, 0x2B1048)], 14, 2.1f, 0.26f)),
        ("waves-3", new(0xBFF3EA, 0x5ED3E0, [(0x7FE6DC, 0x1FA3B8), (0x3FC4D8, 0x0B6CA0), (0x2A93D5, 0x0A3E86), (0x1E5FB8, 0x071F55)], -10, 3.6f, 0.28f)),
        ("waves-4", new(0x0A0A12, 0x1B1230, [(0x5A1F3C, 0x12070F), (0xE2482D, 0x3B0A12), (0xFF9A3D, 0x7A150F), (0x3A0F24, 0x08040A)], 24, 5.2f, 0.34f)),
        ("waves-5", new(0xF4F1FA, 0xE3DDF2, [(0xFFFFFF, 0xD3CBEA), (0xFBEFF5, 0xE3BFD8), (0xF1F4FF, 0xB9C6EC), (0xFFFFFF, 0xC9C2E6)], -22, 1.3f, 0.28f)),
        ("waves-6", new(0x04060C, 0x0C1420, [(0x23364F, 0x070B14), (0x3E6E8E, 0x0A1520), (0x79B7C9, 0x123040), (0x1A2A3C, 0x04070C)], 12, 4.4f, 0.32f)),
    ];

    /// <summary>The picture as light values, for <see cref="BackdropPainter"/> to scale up smoothly.</summary>
    public static (float[] Grid, int Width, int Height) Paint(Look look, Size size)
    {
        double shrink = Math.Min(1, (double)Longest / Math.Max(size.Width, size.Height));
        int width = Math.Max(2, (int)Math.Round(size.Width * shrink)), height = Math.Max(2, (int)Math.Round(size.Height * shrink));
        var grid = new float[width * height * 3];
        var sky = BackdropPainter.ToLab(Color.FromArgb(look.Sky));
        var skyLow = BackdropPainter.ToLab(Color.FromArgb(look.SkyLow));
        var folds = look.Folds.Select(fold => (Light: BackdropPainter.ToLab(Color.FromArgb(fold.Light)), Dark: BackdropPainter.ToLab(Color.FromArgb(fold.Dark)))).ToArray();
        float turn = look.Turn * MathF.PI / 180, cos = MathF.Cos(turn), sin = MathF.Sin(turn), longest = Math.Max(width, height);
        float depth = sky.L > 0.93f ? 0.15f : 0.34f; // pale ones get murky otherwise
        // Turned folds have to reach the corners too.
        float reach = (MathF.Abs(sin) * width + MathF.Abs(cos) * height) / longest;

        Parallel.For(0, height, y =>
        {
            for (int x = 0; x < width; x++)
            {
                float px = (x - width / 2f) / longest, py = (y - height / 2f) / longest;
                float along = px * cos + py * sin, down = (py * cos - px * sin) / reach + 0.5f;
                var color = Mix(sky, skyLow, Smooth(0, 0.8f, down));
                for (int i = 0; i < folds.Length; i++)
                {
                    float top = 0.16f + i * 0.21f + look.Height * 0.32f * (MathF.Sin(along * (3.1f - i * 0.35f) + look.Phase + i * 1.7f)
                        + 0.35f * MathF.Sin(along * (6.3f + i * 0.6f) + look.Phase * 1.9f + i * 2.6f));
                    float inside = down - top;
                    // The fold in front throws a soft shade on what is behind it.
                    float shade = depth * MathF.Exp(-MathF.Max(0, -inside) / 0.075f);
                    if (inside < 0)
                        color = new BackdropPainter.Lab(color.L * (1 - shade), color.A * (1 - shade * 0.5f), color.B * (1 - shade * 0.5f));

                    float covers = Smooth(-0.003f, 0.003f, inside);
                    if (covers <= 0)
                        continue;
                    float light = MathF.Exp(-MathF.Max(0, inside) / (0.13f + 0.05f * MathF.Sin(along * 2.2f + i)));
                    float rim = 0.05f * MathF.Exp(-MathF.Max(0, inside) / 0.012f);
                    var fold = Mix(folds[i].Dark, folds[i].Light, Math.Clamp(light * (0.75f + 0.3f * MathF.Sin(along * 2.7f + look.Phase + i * 2.2f)), 0, 1));
                    color = Mix(color, new BackdropPainter.Lab(Math.Min(1, fold.L + rim), fold.A, fold.B), covers);
                }

                var (r, g, b) = BackdropPainter.ToEncoded(color);
                int at = (y * width + x) * 3;
                grid[at] = r;
                grid[at + 1] = g;
                grid[at + 2] = b;
            }
        });
        return (grid, width, height);
    }

    private static BackdropPainter.Lab Mix(BackdropPainter.Lab a, BackdropPainter.Lab b, float t) => a * (1 - t) + b * t;

    private static float Smooth(float from, float to, float value)
    {
        float t = Math.Clamp((value - from) / (to - from), 0, 1);
        return t * t * (3 - 2 * t);
    }
}
