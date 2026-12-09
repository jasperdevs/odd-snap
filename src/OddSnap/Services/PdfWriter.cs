using System.Drawing;
using System.Drawing.Imaging;
using System.Globalization;
using System.IO;
using System.IO.Compression;
using System.Runtime.InteropServices;
using System.Text;

namespace OddSnap.Services;

/// <summary>
/// Saves a picture as a PDF without losing anything: each page shows the picture at the size it has on the screen.
/// A long scrolling capture becomes several pages, because PDF pages can be at most 200 inches long.
/// </summary>
internal static class PdfWriter
{
    /// <summary>The largest page that PDF readers have to support, in points.</summary>
    private const double MaxPagePoints = 14_400;

    /// <summary>A pixel on a 100% screen is three quarters of a point.</summary>
    private const double PointsPerPixel = 0.75;

    public static void Save(Bitmap picture, string path)
    {
        var temporary = path + ".tmp";
        using (var file = new FileStream(temporary, FileMode.Create, FileAccess.Write))
            Write(picture, file);
        File.Move(temporary, path, overwrite: true);
    }

    internal static void Write(Bitmap picture, Stream output)
    {
        double scale = Math.Min(PointsPerPixel, MaxPagePoints / picture.Width);
        int rowsPerPage = Math.Max(1, (int)(MaxPagePoints / scale));
        var pages = new List<(int Top, int Height)>();
        for (int top = 0; top < picture.Height; top += rowsPerPage)
            pages.Add((top, Math.Min(rowsPerPage, picture.Height - top)));

        var pdf = new Objects(output);
        // 1 is the catalog, 2 the page list, then three objects for each page: page, drawing, picture.
        pdf.Add(1, "<< /Type /Catalog /Pages 2 0 R >>");
        var kids = string.Join(" ", pages.Select((_, index) => $"{3 + index * 3} 0 R"));
        pdf.Add(2, $"<< /Type /Pages /Kids [{kids}] /Count {pages.Count} >>");

        for (int index = 0; index < pages.Count; index++)
        {
            var (top, height) = pages[index];
            int page = 3 + index * 3, drawing = page + 1, image = page + 2;
            string width = Number(picture.Width * scale), tall = Number(height * scale);
            pdf.Add(page, $"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} {tall}] /Resources << /XObject << /Im0 {image} 0 R >> >> /Contents {drawing} 0 R >>");
            pdf.AddStream(drawing, "", Encoding.ASCII.GetBytes($"q {width} 0 0 {tall} 0 0 cm /Im0 Do Q"));
            pdf.AddStream(image, $"/Type /XObject /Subtype /Image /Width {picture.Width} /Height {height} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode ",
                Compress(Rows(picture, top, height)));
        }

        pdf.Finish(catalog: 1);
    }

    /// <summary>The pixels as RGB, with anything see-through on white, as on paper.</summary>
    private static byte[] Rows(Bitmap picture, int top, int height)
    {
        var data = picture.LockBits(new Rectangle(0, top, picture.Width, height), ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
        try
        {
            var bgra = new byte[picture.Width * 4];
            var rgb = new byte[picture.Width * 3 * height];
            for (int y = 0, at = 0; y < height; y++)
            {
                Marshal.Copy(data.Scan0 + y * data.Stride, bgra, 0, bgra.Length);
                for (int x = 0; x < bgra.Length; x += 4)
                {
                    int alpha = bgra[x + 3], white = 255 - alpha;
                    rgb[at++] = (byte)((bgra[x + 2] * alpha + 255 * white) / 255);
                    rgb[at++] = (byte)((bgra[x + 1] * alpha + 255 * white) / 255);
                    rgb[at++] = (byte)((bgra[x] * alpha + 255 * white) / 255);
                }
            }

            return rgb;
        }
        finally
        {
            picture.UnlockBits(data);
        }
    }

    private static byte[] Compress(byte[] bytes)
    {
        using var result = new MemoryStream();
        using (var zlib = new ZLibStream(result, CompressionLevel.Optimal, leaveOpen: true))
            zlib.Write(bytes);
        return result.ToArray();
    }

    private static string Number(double value) => value.ToString("0.###", CultureInfo.InvariantCulture);

    /// <summary>Writes numbered objects and remembers where each starts, for the table at the end.</summary>
    private sealed class Objects
    {
        private readonly Stream _output;
        private readonly long _start;
        private readonly SortedDictionary<int, long> _offsets = [];

        public Objects(Stream output)
        {
            _output = output;
            _start = output.Position;
            // The second line tells programs that the file holds more than text.
            Text("%PDF-1.4\n%âãÏÓ\n");
        }

        public void Add(int number, string content)
        {
            Begin(number);
            Text($"{content}\nendobj\n");
        }

        public void AddStream(int number, string dictionary, byte[] content)
        {
            Begin(number);
            Text($"<< {dictionary}/Length {content.Length} >>\nstream\n");
            _output.Write(content);
            Text("\nendstream\nendobj\n");
        }

        public void Finish(int catalog)
        {
            long table = _output.Position - _start;
            var lines = new StringBuilder($"xref\n0 {_offsets.Count + 1}\n0000000000 65535 f \n");
            foreach (var offset in _offsets.Values)
                lines.Append(CultureInfo.InvariantCulture, $"{offset:D10} 00000 n \n");
            lines.Append(CultureInfo.InvariantCulture, $"trailer\n<< /Size {_offsets.Count + 1} /Root {catalog} 0 R >>\nstartxref\n{table}\n%%EOF\n");
            Text(lines.ToString());
        }

        private void Begin(int number)
        {
            _offsets[number] = _output.Position - _start;
            Text($"{number} 0 obj\n");
        }

        private void Text(string text) => _output.Write(Encoding.Latin1.GetBytes(text));
    }
}
