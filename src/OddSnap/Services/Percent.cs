namespace OddSnap.Services;

internal static class Percent
{
    /// <summary>A part from 0 to 1 as whole percents. 100 only when it is done. The bit extra is because 0.29 * 100 is 28.999…</summary>
    public static int Of(double done) => (int)(Math.Clamp(done, 0, 1) * 100 + 1e-6);
}
