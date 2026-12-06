using System.Drawing;
using System.Drawing.Drawing2D;
using System.Text;
using System.Text.RegularExpressions;

namespace OddSnap.Services;

/// <summary>
/// Finds the words someone wants to keep private in a screenshot and paints over them. The pixels are
/// replaced, so nothing can be recovered from the saved image.
/// </summary>
internal static class PrivateInfoHider
{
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
    public static async Task<int> HideAsync(Bitmap image, string? keywords, string? ocrLanguageTag)
    {
        var parsed = ParseKeywords(keywords);
        if (parsed.Count == 0)
            return 0;

        var covers = FindCovers(await OcrService.RecognizeWordsAsync(image, ocrLanguageTag).ConfigureAwait(false), parsed);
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
    internal static List<Rectangle> FindCovers(IEnumerable<IReadOnlyList<Word>> lines, IReadOnlyList<string> keywords)
    {
        var patterns = keywords.Select(CreatePattern).ToArray();
        var typoWords = keywords
            .Where(keyword => keyword.Length >= 6 && !keyword.Contains('*') && !keyword.Contains(' '))
            .Select(Fold)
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
                text.Append(Fold(line[i].Text));
            }

            var folded = text.ToString();
            var hidden = new bool[line.Count];
            foreach (var pattern in patterns)
            {
                foreach (Match match in pattern.Matches(folded))
                {
                    for (int i = 0; i < line.Count; i++)
                        hidden[i] |= match.Length > 0 && starts[i] < match.Index + match.Length && starts[i] + line[i].Text.Length > match.Index;
                }
            }

            // Text recognition gets a letter wrong now and then; covering too much is the safer mistake.
            for (int i = 0; i < line.Count; i++)
            {
                var word = Fold(line[i].Text).Trim('.', ',', ':', ';', '"', '\'', '(', ')', '<', '>');
                hidden[i] |= typoWords.Any(keyword =>
                    Math.Abs(keyword.Length - word.Length) <= 1 && ImageSearchIndexService.TypoDistance(keyword, word, 1) <= 1);
            }

            // Recognition can split one long word. Pieces without a real space between them belong together.
            for (int i = 1; i < line.Count; i++)
                hidden[i] |= hidden[i - 1] && Touches(line[i - 1], line[i]);
            for (int i = line.Count - 2; i >= 0; i--)
                hidden[i] |= hidden[i + 1] && Touches(line[i], line[i + 1]);

            for (int i = 0; i < line.Count; i++)
            {
                if (!hidden[i])
                    continue;

                var bounds = line[i].Bounds;
                while (i + 1 < line.Count && hidden[i + 1])
                    bounds = RectangleF.Union(bounds, line[++i].Bounds);

                float margin = Math.Max(2f, bounds.Height * 0.2f);
                covers.Add(Rectangle.Ceiling(RectangleF.Inflate(bounds, margin, margin)));
            }
        }

        return covers;
    }

    private static bool Touches(Word left, Word right)
        => right.Bounds.Left - left.Bounds.Right < Math.Max(left.Bounds.Height, right.Bounds.Height) * 0.2f;

    /// <summary>* stands for anything without a space. Spaces around symbols are optional, since recognition adds them.</summary>
    private static Regex CreatePattern(string keyword)
    {
        var pattern = new StringBuilder();
        foreach (char c in Fold(keyword))
        {
            pattern.Append(c switch
            {
                '*' => "\\S*",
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
    private static string Fold(string text)
        => string.Create(text.Length, text, static (result, source) =>
        {
            for (int i = 0; i < source.Length; i++)
            {
                result[i] = char.ToLowerInvariant(source[i]) switch
                {
                    '0' => 'o',
                    '1' or 'i' or '|' => 'l',
                    var c => c
                };
            }
        });
}
