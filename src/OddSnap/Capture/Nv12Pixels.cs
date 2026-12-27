using System.Drawing;
using System.Runtime.CompilerServices;
using System.Runtime.Intrinsics;

namespace OddSnap.Capture;

/// <summary>
/// What <see cref="Nv12Converter"/> does, without the graphics card: for the few pixels under the mouse pointer, and
/// for whole pictures when the graphics card can't.
/// </summary>
internal static unsafe class Nv12Pixels
{
    // The same sums as in the shader, in whole numbers. Colors are eight pixels added up.
    private const int LightBits = 20, ColorBits = 21;
    private const double Red = 0.2126, Green = 0.7152, Blue = 0.0722;
    private const double Light = 219 / 255d * (1 << LightBits), BlueColor = 224 / 255d / 1.8556 * (1 << (ColorBits - 3)), RedColor = 224 / 255d / 1.5748 * (1 << (ColorBits - 3));
    private const int LightRed = (int)(Light * Red + 0.5), LightGreen = (int)(Light * Green + 0.5), LightBlue = (int)(Light * Blue + 0.5);
    private const int BlueRed = (int)(BlueColor * Red + 0.5), BlueGreen = (int)(BlueColor * Green + 0.5), RedGreen = (int)(RedColor * Green + 0.5), RedBlue = (int)(RedColor * Blue + 0.5);
    private const int LightStart = (16 << LightBits) + (1 << (LightBits - 1)), ColorStart = (128 << ColorBits) + (1 << (ColorBits - 1));

    public static int GetLength(Size size) => size.Width * size.Height * 3 / 2;

    /// <param name="bgra">The first pixel of <paramref name="source"/>.</param>
    /// <param name="source">The part of the picture that is given.</param>
    /// <param name="area">The part of it to convert, with even edges. It takes in the pixels right next to it.</param>
    /// <param name="nv12">The whole picture.</param>
    public static void Convert(IntPtr bgra, int stride, Rectangle source, Rectangle area, byte[] nv12, Size size)
    {
        if (((area.X | area.Y | area.Width | area.Height) & 1) != 0 || !source.Contains(area) || !new Rectangle(Point.Empty, size).Contains(area) || nv12.Length < GetLength(size))
            throw new ArgumentException("This part can't be converted.", nameof(area));

        fixed (byte* picture = nv12)
        {
            for (int y = area.Y; y < area.Bottom; y += 2)
            {
                uint* upper = (uint*)((byte*)bgra + (y - source.Y) * (long)stride) + (area.X - source.X), lower = (uint*)((byte*)upper + stride);
                byte* light = picture + y * (long)size.Width + area.X;
                ConvertLight(upper, light, area.Width);
                ConvertLight(lower, light + size.Width, area.Width);
                ConvertColors(upper, lower, picture + (size.Height + y / 2) * (long)size.Width + area.X, area.Width, area.X > source.X);
            }
        }
    }

    private static void ConvertLight(uint* from, byte* to, int width)
    {
        int x = 0;
        var mask = Vector256.Create(255);
        for (; x <= width - 8; x += 8)
        {
            var pixels = Vector256.Load((int*)from + x);
            var light = ((pixels & mask) * LightBlue + ((pixels >>> 8) & mask) * LightGreen + ((pixels >>> 16) & mask) * LightRed + Vector256.Create(LightStart)) >>> LightBits;
            *(ulong*)(to + x) = Pack(light);
        }

        for (; x < width; x++)
            to[x] = (byte)(((byte)from[x] * LightBlue + (byte)(from[x] >> 8) * LightGreen + (byte)(from[x] >> 16) * LightRed + LightStart) >> LightBits);
    }

    private static void ConvertColors(uint* upper, uint* lower, byte* to, int width, bool hasLeft)
    {
        // The pixel left of the first one, or that one again at the edge of the picture.
        int first = hasLeft ? -1 : 0;
        ConvertColor(upper, lower, to, 0, first);
        int x = 2;
        var mask = Vector256.Create(255);
        var even = Vector256.Create(0, 2, 4, 6, 0, 2, 4, 6);
        // The last pixel this loads is the one right of the eighth.
        for (; x <= width - 9; x += 8)
        {
            Vector256<int> blue = default, green = default, red = default;
            Add(upper + x);
            Add(lower + x);
            var u = (blue * (BlueRed + BlueGreen) - red * BlueRed - green * BlueGreen + Vector256.Create(ColorStart)) >>> ColorBits;
            var v = (red * (RedGreen + RedBlue) - green * RedGreen - blue * RedBlue + Vector256.Create(ColorStart)) >>> ColorBits;
            var pairs = Vector256.Shuffle(u | (v << 8), even).AsUInt32();
            *(ulong*)(to + x) = Vector256.Narrow(pairs, pairs).AsUInt64()[0];

            [MethodImpl(MethodImplOptions.AggressiveInlining)]
            void Add(uint* row)
            {
                var left = Vector256.Load((int*)row - 1);
                var middle = Vector256.Load((int*)row);
                var right = Vector256.Load((int*)row + 1);
                blue += (left & mask) + ((middle & mask) << 1) + (right & mask);
                green += ((left >>> 8) & mask) + (((middle >>> 8) & mask) << 1) + ((right >>> 8) & mask);
                red += ((left >>> 16) & mask) + (((middle >>> 16) & mask) << 1) + ((right >>> 16) & mask);
            }
        }

        for (; x < width; x += 2)
            ConvertColor(upper, lower, to, x, x - 1);
    }

    private static void ConvertColor(uint* upper, uint* lower, byte* to, int x, int left)
    {
        int blue = Sum(0), green = Sum(8), red = Sum(16);
        to[x] = (byte)((blue * (BlueRed + BlueGreen) - red * BlueRed - green * BlueGreen + ColorStart) >> ColorBits);
        to[x + 1] = (byte)((red * (RedGreen + RedBlue) - green * RedGreen - blue * RedBlue + ColorStart) >> ColorBits);

        int Sum(int shift) => (byte)(upper[left] >> shift) + 2 * (byte)(upper[x] >> shift) + (byte)(upper[x + 1] >> shift) +
            (byte)(lower[left] >> shift) + 2 * (byte)(lower[x] >> shift) + (byte)(lower[x + 1] >> shift);
    }

    private static ulong Pack(Vector256<int> values)
    {
        var shorts = Vector256.Narrow(values.AsUInt32(), values.AsUInt32());
        return Vector256.Narrow(shorts, shorts).AsUInt64()[0];
    }
}
