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
/// The text in the picture is written on top of it, where it is, without being shown: so it can be searched,
/// selected and copied in any PDF reader.
/// </summary>
internal static class PdfWriter
{
    /// <summary>The largest page that PDF readers have to support, in points.</summary>
    private const double MaxPagePoints = 14_400;

    /// <summary>A pixel on a 100% screen is three quarters of a point.</summary>
    private const double PointsPerPixel = 0.75;

    /// <summary>Every letter of Courier is this wide, for a letter one point tall.</summary>
    private const double LetterWidth = 0.6;

    /// <summary>The letters one font can hold: a byte each, without the ones below a space. The space is the same in all.</summary>
    private const int FirstLetter = 0x21, LettersPerFont = 0x100 - FirstLetter;

    /// <summary>The language the text of a picture is read in. Set once, to what the settings say at that time.</summary>
    public static Func<string?> TextLanguage { get; set; } = () => "auto";

    public static void Save(Bitmap picture, string path)
    {
        var text = ReadText(picture);
        var temporary = path + ".tmp";
        using (var file = new FileStream(temporary, FileMode.Create, FileAccess.Write))
            Write(picture, file, text);
        File.Move(temporary, path, overwrite: true);
    }

    /// <summary>The words of the picture. A PDF without them is better than none.</summary>
    private static IReadOnlyList<IReadOnlyList<PrivateInfoHider.Word>>? ReadText(Bitmap picture)
    {
        try
        {
            string? language = TextLanguage();
            return Task.Run(() => OcrService.RecognizeWordsAsync(picture, language, preferredScale: 2f)).GetAwaiter().GetResult();
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("pdf.text", $"The text of the picture could not be read: {ex.Message}", ex);
            return null;
        }
    }

    internal static void Write(Bitmap picture, Stream output, IReadOnlyList<IReadOnlyList<PrivateInfoHider.Word>>? text = null)
    {
        double scale = Math.Min(PointsPerPixel, MaxPagePoints / picture.Width);
        int rowsPerPage = Math.Max(1, (int)(MaxPagePoints / scale));
        var pages = new List<(int Top, int Height)>();
        for (int top = 0; top < picture.Height; top += rowsPerPage)
            pages.Add((top, Math.Min(rowsPerPage, picture.Height - top)));

        var words = (text ?? []).SelectMany(line => line)
            .Where(word => word.Text.Length > 0 && word.Bounds.Width > 0 && word.Bounds.Height > 0).ToList();
        var letters = Letters.Of(words.Select(word => word.Text));

        var pdf = new Objects(output);
        // 1 is the catalog, 2 the page list, then two objects for each font: the font and what its letters mean.
        // Then three for each page: page, drawing, picture.
        int firstPage = 3 + letters.FontCount * 2;
        pdf.Add(1, "<< /Type /Catalog /Pages 2 0 R >>");
        var kids = string.Join(" ", pages.Select((_, index) => $"{firstPage + index * 3} 0 R"));
        pdf.Add(2, $"<< /Type /Pages /Kids [{kids}] /Count {pages.Count} >>");

        for (int font = 0; font < letters.FontCount; font++)
        {
            int number = 3 + font * 2;
            pdf.Add(number, $"<< /Type /Font /Subtype /Type1 /BaseFont /Courier /Encoding /WinAnsiEncoding /ToUnicode {number + 1} 0 R >>");
            pdf.AddStream(number + 1, "", Encoding.ASCII.GetBytes(letters.Meaning(font)));
        }

        string fonts = letters.FontCount == 0 ? "" :
            $" /Font << {string.Join(" ", Enumerable.Range(0, letters.FontCount).Select(font => $"/F{font} {3 + font * 2} 0 R"))} >>";
        for (int index = 0; index < pages.Count; index++)
        {
            var (top, height) = pages[index];
            int page = firstPage + index * 3, drawing = page + 1, image = page + 2;
            string width = Number(picture.Width * scale), tall = Number(height * scale);
            pdf.Add(page, $"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} {tall}] /Resources << /XObject << /Im0 {image} 0 R >>{fonts} >> /Contents {drawing} 0 R >>");

            var content = new StringBuilder($"q {width} 0 0 {tall} 0 0 cm /Im0 Do Q");
            // A word belongs to the page its middle is on.
            foreach (var word in words.Where(word => word.Bounds.Top + word.Bounds.Height / 2 is var middle && middle >= top && middle < top + height))
                AppendWord(content, word, letters, scale, top, height);
            pdf.AddStream(drawing, "/Filter /FlateDecode ", Compress(stream => stream.Write(Encoding.ASCII.GetBytes(content.ToString()))));

            // Each row says how it differs from the row above or the pixel before, as in a PNG: that packs far smaller.
            pdf.AddStream(image, $"/Type /XObject /Subtype /Image /Width {picture.Width} /Height {height} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode /DecodeParms << /Predictor 15 /Colors 3 /BitsPerComponent 8 /Columns {picture.Width} >> ",
                Compress(stream => WriteRows(picture, top, height, stream)));
        }

        pdf.Finish(catalog: 1);
    }

    /// <summary>
    /// Writes a word where it is in the picture, as wide and tall as it is there, without showing it.
    /// Every letter is equally wide in this font, so the width is right whatever the letters are.
    /// </summary>
    private static void AppendWord(StringBuilder content, PrivateInfoHider.Word word, Letters letters, double scale, int pageTop, int pageHeight)
    {
        var runs = letters.Runs(word.Text);
        int count = runs.Sum(run => run.Codes.Length);
        if (count == 0)
            return;

        double size = Math.Max(1, word.Bounds.Height * scale);
        double stretch = word.Bounds.Width * scale / (count * LetterWidth * size) * 100;
        // Letters hang a little below the line they stand on.
        double y = (pageHeight - (word.Bounds.Bottom - pageTop)) * scale + size * 0.2;
        double x = word.Bounds.Left * scale;
        content.Append("\nBT 3 Tr ").Append(Number(stretch)).Append(" Tz");
        for (int index = 0; index < runs.Count; index++)
        {
            var (font, codes) = runs[index];
            content.Append(CultureInfo.InvariantCulture, $" /F{font} {Number(size)} Tf 1 0 0 1 {Number(x)} {Number(y)} Tm <{Convert.ToHexString(codes)}");
            // So words are apart when they are copied.
            content.Append(index == runs.Count - 1 ? "20> Tj" : "> Tj");
            x += word.Bounds.Width * scale * codes.Length / count;
        }

        content.Append(" ET");
    }

    /// <summary>
    /// The pixels as RGB, with anything see-through on white, as on paper. In front of each row is the way it was
    /// written that leaves the smallest numbers.
    /// </summary>
    private static void WriteRows(Bitmap picture, int top, int height, Stream output)
    {
        int width = picture.Width, bytes = width * 3;
        var data = picture.LockBits(new Rectangle(0, top, width, height), ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
        try
        {
            var bgra = new byte[width * 4];
            byte[] row = new byte[bytes], above = new byte[bytes];
            var tries = new byte[4][];
            for (int kind = 0; kind < tries.Length; kind++)
                tries[kind] = new byte[bytes + 1];

            for (int y = 0; y < height; y++)
            {
                Marshal.Copy(data.Scan0 + y * data.Stride, bgra, 0, bgra.Length);
                for (int x = 0, at = 0; x < bgra.Length; x += 4)
                {
                    int alpha = bgra[x + 3], white = 255 - alpha;
                    row[at++] = (byte)((bgra[x + 2] * alpha + 255 * white) / 255);
                    row[at++] = (byte)((bgra[x + 1] * alpha + 255 * white) / 255);
                    row[at++] = (byte)((bgra[x] * alpha + 255 * white) / 255);
                }

                long best = long.MaxValue;
                byte[] chosen = tries[0];
                // As it is, from the pixel before, from the row above, or from whichever of the three around is closest.
                for (int kind = 0; kind < tries.Length; kind++)
                {
                    var tried = tries[kind];
                    tried[0] = (byte)(kind == 3 ? 4 : kind);
                    long sum = 0;
                    for (int i = 0; i < bytes && sum < best; i++)
                    {
                        int left = i >= 3 ? row[i - 3] : 0, up = above[i], upLeft = i >= 3 ? above[i - 3] : 0;
                        int guess = kind switch { 0 => 0, 1 => left, 2 => up, _ => Closest(left, up, upLeft) };
                        byte value = (byte)(row[i] - guess);
                        tried[i + 1] = value;
                        sum += value < 128 ? value : 256 - value;
                    }

                    if (sum < best)
                        (best, chosen) = (sum, tried);
                }

                output.Write(chosen);
                (row, above) = (above, row);
            }
        }
        finally
        {
            picture.UnlockBits(data);
        }
    }

    /// <summary>The Paeth guess of PNG.</summary>
    private static int Closest(int left, int up, int upLeft)
    {
        int guess = left + up - upLeft;
        int toLeft = Math.Abs(guess - left), toUp = Math.Abs(guess - up), toUpLeft = Math.Abs(guess - upLeft);
        return toLeft <= toUp && toLeft <= toUpLeft ? left : toUp <= toUpLeft ? up : upLeft;
    }

    private static byte[] Compress(Action<Stream> write)
    {
        using var result = new MemoryStream();
        using (var zlib = new ZLibStream(result, CompressionLevel.Optimal, leaveOpen: true))
            write(zlib);
        return result.ToArray();
    }

    private static string Number(double value) => value.ToString("0.###", CultureInfo.InvariantCulture);

    /// <summary>
    /// Which font and byte stands for each letter. A font here has room for 223 letters, so text in several
    /// scripts needs more than one. What is drawn does not matter, since it is not shown: only what it means.
    /// </summary>
    private sealed class Letters
    {
        private readonly Dictionary<Rune, int> _places = [];
        private readonly List<Rune> _letters = [];

        public static Letters Of(IEnumerable<string> texts)
        {
            var letters = new Letters();
            foreach (var rune in texts.SelectMany(text => text.EnumerateRunes()).Where(rune => rune.Value > ' '))
            {
                if (letters._places.TryAdd(rune, letters._letters.Count))
                    letters._letters.Add(rune);
            }

            return letters;
        }

        public int FontCount => (_letters.Count + LettersPerFont - 1) / LettersPerFont;

        /// <summary>The word in pieces that each use one font.</summary>
        public List<(int Font, byte[] Codes)> Runs(string text)
        {
            var runs = new List<(int Font, List<byte> Codes)>();
            foreach (var rune in text.EnumerateRunes())
            {
                if (!_places.TryGetValue(rune, out int place))
                    continue;
                int font = place / LettersPerFont;
                if (runs.Count == 0 || runs[^1].Font != font)
                    runs.Add((font, []));
                runs[^1].Codes.Add((byte)(FirstLetter + place % LettersPerFont));
            }

            return [.. runs.Select(run => (run.Font, run.Codes.ToArray()))];
        }

        /// <summary>The table that tells a reader which letter each byte of a font is.</summary>
        public string Meaning(int font)
        {
            var entries = new List<string> { "<20> <0020>" };
            for (int place = font * LettersPerFont; place < Math.Min(_letters.Count, (font + 1) * LettersPerFont); place++)
            {
                string letter = _letters[place].ToString();
                entries.Add($"<{FirstLetter + place % LettersPerFont:X2}> <{Convert.ToHexString(Encoding.BigEndianUnicode.GetBytes(letter))}>");
            }

            var table = new StringBuilder("/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n1 begincodespacerange\n<00> <FF>\nendcodespacerange\n");
            // A list may have a hundred entries.
            foreach (var part in entries.Chunk(100))
                table.Append(CultureInfo.InvariantCulture, $"{part.Length} beginbfchar\n{string.Join("\n", part)}\nendbfchar\n");
            return table.Append("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend").ToString();
        }
    }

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
