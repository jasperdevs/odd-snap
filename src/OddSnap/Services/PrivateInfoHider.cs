using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.RegularExpressions;

namespace OddSnap.Services;

/// <summary>
/// Finds the words someone wants to keep private in a screenshot and paints over them. The pixels are
/// replaced, so nothing can be recovered from the saved image. Text recognition is never perfect, so every
/// choice here prefers covering a little too much over leaving something readable.
/// </summary>
internal static class PrivateInfoHider
{
    // Text that one size misreads or skips is usually right at the other.
    private static readonly float[] ReadingScales = [2f, 2.5f];
    private static readonly float[] SecondLookScales = [2f, 3f, 1.5f];
    private const int MaxSecondLooks = 80;
    private static readonly TimeSpan MatchTimeout = TimeSpan.FromMilliseconds(250);

    internal readonly record struct Word(string Text, RectangleF Bounds);

    /// <summary>Splits "name, *@gmail.com, sk-*" into its parts.</summary>
    internal static IReadOnlyList<string> ParseKeywords(string? text)
        => (text ?? "")
            .Split([',', ';', '\r', '\n'], StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries)
            .Where(keyword => keyword.Any(char.IsLetterOrDigit) || keyword.Contains('@'))
            .Distinct(StringComparer.OrdinalIgnoreCase)
            .ToArray();

    /// <returns>How many places were covered.</returns>
    /// <param name="findByItself">Also cover what <see cref="PrivateInfoFinder"/> recognizes.</param>
    public static async Task<int> HideAsync(Bitmap image, string? keywords, string? ocrLanguageTag, bool findByItself = false)
    {
        var parsed = ParseKeywords(keywords);
        if (parsed.Count == 0 && !findByItself)
            return 0;

        var ink = new InkMap(image);
        var covers = new List<Rectangle>();
        var read = new List<IReadOnlyList<Word>>();
        for (int pass = 0; pass < ReadingScales.Length; pass++)
        {
            var lines = await OcrService.RecognizeWordsAsync(image, ocrLanguageTag, ReadingScales[pass], shiftStrips: pass % 2 == 1).ConfigureAwait(false);
            covers.AddRange(FindCovers(lines, parsed, ink, findByItself));
            read.AddRange(lines);
        }

        // Windows sometimes skips a long word in the middle of a line, but can read it on its own.
        foreach (var area in FindSkippedText(read, ink).Take(MaxSecondLooks))
        {
            using var part = image.Clone(area, PixelFormat.Format32bppArgb);
            foreach (float scale in SecondLookScales)
            {
                var lines = await OcrService.RecognizeWordsAsync(part, ocrLanguageTag, scale).ConfigureAwait(false);
                covers.AddRange(FindCovers(
                    lines.Select(line => line.Select(word => word with { Bounds = new RectangleF(word.Bounds.X + area.X, word.Bounds.Y + area.Y, word.Bounds.Width, word.Bounds.Height) }).ToArray()),
                    parsed,
                    ink,
                    findByItself));
            }
        }

        covers = Merge(covers);
        if (covers.Count == 0)
            return 0;

        using var graphics = Graphics.FromImage(image);
        graphics.CompositingMode = CompositingMode.SourceCopy;
        graphics.SmoothingMode = SmoothingMode.None;
        foreach (var cover in covers)
            graphics.FillRectangle(Brushes.Black, cover);
        return covers.Count;
    }

    /// <summary>One rectangle per match. A match always covers the whole words it touches.</summary>
    internal static List<Rectangle> FindCovers(IEnumerable<IReadOnlyList<Word>> lines, IReadOnlyList<string> keywords, InkMap? ink = null, bool findByItself = false)
    {
        var patterns = keywords.Select(CreatePattern).ToArray();
        // Long enough to recognize even with a wrong letter or two.
        var loosePieces = keywords
            .SelectMany(keyword => keyword.Split('*'))
            .Select(piece => Compact(piece).Text)
            .Where(piece => piece.Length >= 6)
            .Distinct()
            .ToArray();
        var covers = new List<Rectangle>();

        foreach (var line in lines)
        {
            var text = new StringBuilder();
            var starts = new int[line.Count];
            for (int i = 0; i < line.Count; i++)
            {
                if (i > 0)
                    text.Append(' ');
                starts[i] = text.Length;
                text.Append(line[i].Text);
            }

            var hidden = new bool[line.Count];
            void Hide(int from, int to)
            {
                for (int i = 0; i < line.Count; i++)
                    hidden[i] |= starts[i] < to && starts[i] + line[i].Text.Length > from;
            }

            if (findByItself)
            {
                foreach (var (from, to) in PrivateInfoFinder.Find(text.ToString()))
                    Hide(from, to);
            }

            var folded = Fold(text.ToString());
            foreach (var pattern in patterns)
            {
                foreach (Match match in pattern.Matches(folded))
                    Hide(match.Index, match.Index + match.Length);
            }

            var (compact, positions) = Compact(text.ToString());
            foreach (var piece in loosePieces)
            {
                foreach (var (from, to) in FindSimilar(compact, piece, allowed: piece.Length >= 9 ? 2 : 1))
                    Hide(positions[from], positions[to - 1] + 1);
            }

            // Recognition can split one long word. Pieces without a real space between them belong together.
            for (int i = 1; i < line.Count; i++)
                hidden[i] |= hidden[i - 1] && Touches(line[i - 1], line[i], ink);
            for (int i = line.Count - 2; i >= 0; i--)
                hidden[i] |= hidden[i + 1] && Touches(line[i], line[i + 1], ink);

            for (int i = 0; i < line.Count; i++)
            {
                if (!hidden[i])
                    continue;

                var bounds = line[i].Bounds;
                while (i + 1 < line.Count && hidden[i + 1])
                    bounds = RectangleF.Union(bounds, line[++i].Bounds);

                // Letters recognition left out entirely still have ink next to the word.
                if (ink is not null)
                    bounds = ink.ExtendToWholeWord(bounds);
                float margin = Math.Max(2f, bounds.Height * 0.2f);
                covers.Add(Rectangle.Ceiling(RectangleF.Inflate(bounds, margin, margin)));
            }
        }

        return covers;
    }

    /// <summary>Ink on the same height as recognized text that no recognized word covers.</summary>
    private static List<Rectangle> FindSkippedText(List<IReadOnlyList<Word>> lines, InkMap ink)
    {
        var words = lines.SelectMany(line => line).Select(word => word.Bounds).OrderBy(bounds => bounds.Left).ToArray();
        var found = new List<Rectangle>();
        foreach (var line in lines.Where(line => line.Count > 0))
        {
            float top = line.Min(word => word.Bounds.Top), bottom = line.Max(word => word.Bounds.Bottom), height = bottom - top;
            float left = line.Min(word => word.Bounds.Left) - height * 25, right = line.Max(word => word.Bounds.Right) + height * 25;
            var sameRow = words.Where(word => Math.Min(word.Bottom, bottom) - Math.Max(word.Top, top) > Math.Min(word.Height, height) * 0.4f).ToArray();
            foreach (var (from, to) in ink.FindSegments(RectangleF.FromLTRB(left, top, right, bottom), (int)Math.Ceiling(height * 0.6f)))
            {
                // Cut away what was read; a long piece that remains was skipped.
                float start = from;
                foreach (var word in sameRow.Where(word => word.Right > from && word.Left < to).Append(new RectangleF(to, top, 0, height)))
                {
                    if (word.Left - start > height * 2)
                    {
                        var area = Rectangle.Intersect(
                            Rectangle.Ceiling(RectangleF.FromLTRB(start - height * 0.5f, top - height * 0.5f, word.Left + height * 0.5f, bottom + height * 0.5f)),
                            ink.Bounds);
                        if (!area.IsEmpty && !found.Any(other => Rectangle.Intersect(other, area).Width > area.Width * 0.7f && Rectangle.Intersect(other, area).Height > area.Height * 0.6f))
                            found.Add(area);
                    }

                    start = Math.Max(start, word.Right);
                }
            }

            // A whole line can be skipped too: look between this line and the next one below it.
            float nextTop = words
                .Where(word => word.Top > bottom && word.Left < right && word.Right > left)
                .Select(word => word.Top)
                .DefaultIfEmpty(bottom + height * 8)
                .Min();
            float emptyHeight = nextTop - bottom;
            if (emptyHeight < height * 1.2f || emptyHeight > height * 10)
                continue;

            var gap = Rectangle.Intersect(
                Rectangle.Ceiling(RectangleF.FromLTRB(left + height * 20, bottom + height * 0.1f, right, nextTop - height * 0.1f)),
                ink.Bounds);
            if (gap.Width > height * 2 && gap.Height > height * 0.6f && ink.FindSegments(gap, (int)Math.Ceiling(height)).Any(segment => segment.To - segment.From > height * 2) &&
                !found.Any(other => other.Contains(gap)))
            {
                found.Add(gap);
            }
        }

        return found;
    }

    private static bool Touches(Word left, Word right, InkMap? ink)
    {
        float height = Math.Max(left.Bounds.Height, right.Bounds.Height);
        float gap = right.Bounds.Left - left.Bounds.Right;
        if (ink is null)
            return gap < height * 0.3f;

        // Recognized edges are a few pixels off, so look at the image. An underscore or dash that was not
        // recognized fills the gap with ink as well.
        var between = RectangleF.FromLTRB(left.Bounds.Right - 3, Math.Min(left.Bounds.Top, right.Bounds.Top), right.Bounds.Left + 3, Math.Max(left.Bounds.Bottom, right.Bounds.Bottom));
        return gap < height * 2f && ink.LargestEmptyGap(between) < ink.GetWordSpace(height);
    }

    private static List<Rectangle> Merge(List<Rectangle> covers)
    {
        var merged = new List<Rectangle>();
        foreach (var cover in covers.OrderBy(cover => cover.Top).ThenBy(cover => cover.Left))
        {
            int same = merged.FindIndex(other =>
            {
                var shared = Rectangle.Intersect(other, cover);
                return shared.Height > Math.Min(other.Height, cover.Height) / 2 && shared.Width > 0;
            });
            if (same < 0)
                merged.Add(cover);
            else
                merged[same] = Rectangle.Union(merged[same], cover);
        }

        return merged;
    }

    /// <summary>* stands for anything without a space. Spaces around symbols are optional, since recognition adds them.</summary>
    private static Regex CreatePattern(string keyword)
    {
        var pattern = new StringBuilder();
        foreach (char c in Fold(keyword))
        {
            pattern.Append(c switch
            {
                '*' => "\\S*",
                '-' or '_' => "\\s?[-_~=.\u2013\u2014]\\s?",
                '@' => "\\s?(?:[@\u00a9\u00aeqo]|\\(a\\))\\s?",
                _ when char.IsWhiteSpace(c) => "\\s*",
                _ when char.IsLetterOrDigit(c) => Regex.Escape(c.ToString()),
                _ => $"\\s?{Regex.Escape(c.ToString())}\\s?"
            });
        }

        // "an" should not hide "banana".
        bool wholeWord = keyword.Count(char.IsLetterOrDigit) <= 2 && !keyword.Contains('*');
        return new Regex(wholeWord ? $"(?<!\\w){pattern}(?!\\w)" : pattern.ToString(), RegexOptions.CultureInvariant, MatchTimeout);
    }

    /// <summary>Treats characters that look the same as equal, one for one so positions stay valid.</summary>
    private static string Fold(string text) => string.Create(text.Length, text, static (result, source) =>
    {
        for (int i = 0; i < source.Length; i++)
            result[i] = FoldCharacter(source[i]);
    });

    private static char FoldCharacter(char value) => char.ToLowerInvariant(value) switch
    {
        '0' => 'o',
        '1' or 'i' or '|' => 'l',
        '5' => 's',
        '8' => 'b',
        '2' => 'z',
        '9' => 'g',
        var c => c
    };

    /// <summary>Only letters and digits, with "rn" read as "m", and where each came from.</summary>
    private static (string Text, int[] Positions) Compact(string text)
    {
        var result = new StringBuilder(text.Length);
        var positions = new List<int>(text.Length);
        for (int i = 0; i < text.Length; i++)
        {
            char c = FoldCharacter(text[i]);
            if (c == 'r' && i + 1 < text.Length && FoldCharacter(text[i + 1]) == 'n')
            {
                c = 'm';
                i++;
            }

            if (!char.IsLetterOrDigit(c))
                continue;
            result.Append(c);
            positions.Add(i);
        }

        return (result.ToString(), [.. positions]);
    }

    /// <summary>Every place where <paramref name="piece"/> occurs with at most this many wrong, missing or extra letters.</summary>
    private static List<(int From, int To)> FindSimilar(string text, string piece, int allowed)
    {
        var found = new List<(int From, int To, int Cost)>();
        // Edit distance where the match may start anywhere; each cell also remembers where it started.
        var cost = new int[piece.Length + 1];
        var start = new int[piece.Length + 1];
        for (int j = 0; j <= piece.Length; j++)
            cost[j] = j;

        for (int i = 1; i <= text.Length; i++)
        {
            int diagonalCost = cost[0], diagonalStart = start[0];
            cost[0] = 0;
            start[0] = i;
            for (int j = 1; j <= piece.Length; j++)
            {
                int replace = diagonalCost + (text[i - 1] == piece[j - 1] ? 0 : 1);
                int extra = cost[j] + 1, missing = cost[j - 1] + 1;
                diagonalCost = cost[j];
                int nextStart = start[j];
                if (replace <= extra && replace <= missing)
                    (cost[j], start[j]) = (replace, diagonalStart);
                else if (missing < extra)
                    (cost[j], start[j]) = (missing, start[j - 1]);
                else
                    cost[j] = extra;
                diagonalStart = nextStart;
            }

            if (cost[piece.Length] > allowed || start[piece.Length] >= i)
                continue;

            // The same occurrence shows up again with a letter more or less; keep the closest reading.
            var hit = (From: start[piece.Length], To: i, Cost: cost[piece.Length]);
            if (found.Count == 0 || found[^1].To <= hit.From)
                found.Add(hit);
            else if (hit.Cost < found[^1].Cost)
                found[^1] = hit;
        }

        return found.ConvertAll(hit => (hit.From, hit.To));
    }

    /// <summary>Where the image has something drawn, judged against the color around each word.</summary>
    internal sealed class InkMap
    {
        private readonly int[] _pixels;
        private readonly int _width, _height;

        public InkMap(Bitmap image)
        {
            _width = image.Width;
            _height = image.Height;
            _pixels = new int[_width * _height];
            var data = image.LockBits(new Rectangle(0, 0, _width, _height), ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
            try { Marshal.Copy(data.Scan0, _pixels, 0, _pixels.Length); }
            finally { image.UnlockBits(data); }
        }

        public Rectangle Bounds => new(0, 0, _width, _height);

        /// <summary>Stretches with ink, split where at least <paramref name="gap"/> columns are empty.</summary>
        public IEnumerable<(int From, int To)> FindSegments(RectangleF area, int gap)
        {
            var (top, bottom, _) = Prepare(area);
            int first = Math.Max(0, (int)area.Left), last = (int)Math.Min(_width, area.Right);
            int from = -1, lastInk = -1;
            for (int x = first; x < last; x++)
            {
                // A row of a page can cross differently colored areas, so compare with the pixel above.
                if (HasInk(x, top, bottom, _pixels[Math.Max(0, top - 2) * _width + x]))
                {
                    if (from < 0)
                        from = x;
                    lastInk = x;
                }
                else if (from >= 0 && x - lastInk >= gap)
                {
                    yield return (from, lastInk + 1);
                    from = -1;
                }
            }

            if (from >= 0)
                yield return (from, lastInk + 1);
        }

        /// <summary>The narrowest gap that counts as a space. Letters in one word sit closer together.</summary>
        public int GetWordSpace(float height) => Math.Max(3, (int)Math.Ceiling(height * 0.3f));

        /// <summary>Widest run of columns without ink.</summary>
        public int LargestEmptyGap(RectangleF area)
        {
            var (top, bottom, background) = Prepare(area);
            int largest = 0, current = 0;
            for (int x = Math.Max(0, (int)area.Left); x < Math.Min(_width, area.Right); x++)
            {
                current = HasInk(x, top, bottom, background) ? 0 : current + 1;
                largest = Math.Max(largest, current);
            }

            return largest;
        }

        /// <summary>Grows the bounds over ink that continues without a real space, up to a few letters on each side.</summary>
        public RectangleF ExtendToWholeWord(RectangleF bounds)
        {
            var (top, bottom, background) = Prepare(bounds);
            int space = GetWordSpace(bounds.Height), limit = (int)(bounds.Height * 4);
            float Walk(int from, int step)
            {
                int reached = from, empty = 0;
                for (int x = from; x >= 0 && x < _width && Math.Abs(x - from) < limit && empty < space; x += step)
                {
                    if (HasInk(x, top, bottom, background))
                        (reached, empty) = (x, 0);
                    else
                        empty++;
                }

                // Ink without any gap is a picture or a border, not the rest of a word.
                return Math.Abs(reached - from) >= limit - space ? from : reached;
            }

            return RectangleF.FromLTRB(Walk((int)bounds.Left, -1), bounds.Top, Walk((int)bounds.Right, 1) + 1, bounds.Bottom);
        }

        private (int Top, int Bottom, int Background) Prepare(RectangleF area)
        {
            int top = Math.Clamp((int)area.Top, 0, _height - 1), bottom = Math.Clamp((int)Math.Ceiling(area.Bottom + area.Height * 0.15f), top + 1, _height);
            int x = Math.Clamp((int)area.Left - 1, 0, _width - 1);
            // The space just above a word is its background.
            return (top, bottom, _pixels[Math.Max(0, top - 2) * _width + x]);
        }

        private bool HasInk(int x, int top, int bottom, int background)
        {
            for (int y = top; y < bottom; y++)
            {
                int pixel = _pixels[y * _width + x];
                int difference = Math.Abs((pixel >> 16 & 255) - (background >> 16 & 255)) + Math.Abs((pixel >> 8 & 255) - (background >> 8 & 255)) + Math.Abs((pixel & 255) - (background & 255));
                if (difference > 90)
                    return true;
            }

            return false;
        }
    }
}
