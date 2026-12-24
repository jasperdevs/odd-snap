using System.Drawing.Imaging;
using System.Globalization;
using System.IO;
using System.Text;

namespace OddSnap.Services;

public static partial class OcrService
{
    /// <summary>A new one makes History read every picture again, in the background.</summary>
    public static string EngineId => OperatingSystem.IsMacOS() ? "vision-v1" : "tesseract-v1";

    private static string NoLanguageMessage => OperatingSystem.IsMacOS()
        ? "macOS has no text recognition for this language."
        : "Text recognition needs Tesseract. Install the package tesseract-ocr with the software manager of your system and try again.";

    private static IReadOnlyList<string> FindLanguages() => OperatingSystem.IsMacOS() ? Platform.Mac.MacTextReader.Languages() : TesseractReader.Languages();

    internal static string GetLanguageName(string tag) => CultureInfo.GetCultureInfo(tag).DisplayName;

    private static ITextReader? CreateEngineUncached(string? languageTag)
    {
        var languages = FindLanguages();
        if (languages.Count == 0)
            return null;
        string? Match(string? wanted)
        {
            if (string.IsNullOrWhiteSpace(wanted) || wanted == "auto")
                return null;
            return languages.FirstOrDefault(language => language.Equals(wanted, StringComparison.OrdinalIgnoreCase))
                ?? languages.FirstOrDefault(language => language.Split('-')[0].Equals(wanted.Split('-')[0], StringComparison.OrdinalIgnoreCase));
        }

        string chosen = Match(languageTag) ?? Match(LocalizationService.ResolveContentLanguageCode()) ?? Match("en") ?? languages[0];
        return OperatingSystem.IsMacOS() ? new Platform.Mac.MacTextReader(chosen) : new TesseractReader(chosen);
    }

    /// <summary>Text recognition on Linux: the program that every distribution has.</summary>
    private sealed class TesseractReader(string language) : ITextReader
    {
        private static readonly Dictionary<string, string> Tags = new()
        {
            ["eng"] = "en",
            ["deu"] = "de",
            ["fra"] = "fr",
            ["spa"] = "es",
            ["ita"] = "it",
            ["por"] = "pt",
            ["nld"] = "nl",
            ["pol"] = "pl",
            ["rus"] = "ru",
            ["ukr"] = "uk",
            ["tur"] = "tr",
            ["ara"] = "ar",
            ["heb"] = "he",
            ["fas"] = "fa",
            ["hin"] = "hi",
            ["jpn"] = "ja",
            ["kor"] = "ko",
            ["chi_sim"] = "zh-Hans",
            ["chi_tra"] = "zh-Hant",
            ["ces"] = "cs",
            ["dan"] = "da",
            ["fin"] = "fi",
            ["ell"] = "el",
            ["hun"] = "hu",
            ["nor"] = "nb",
            ["ron"] = "ro",
            ["slk"] = "sk",
            ["slv"] = "sl",
            ["swe"] = "sv",
            ["vie"] = "vi",
            ["tha"] = "th",
            ["ind"] = "id",
            ["bul"] = "bg",
            ["hrv"] = "hr",
            ["srp"] = "sr",
            ["cat"] = "ca",
            ["est"] = "et",
            ["lav"] = "lv",
            ["lit"] = "lt",
        };

        public static IReadOnlyList<string> Languages()
        {
            if (Programs.Find("tesseract") is not { } program)
                return [];
            var result = ProcessRunner.RunAsync(program, ["--list-langs"], CancellationToken.None).GetAwaiter().GetResult();
            return (result.StdOut + "\n" + result.StdErr).Split('\n').Select(line => line.Trim()).Where(Tags.ContainsKey).Select(name => Tags[name]).Distinct().ToList();
        }

        public string LanguageTag => language;
        public bool IsRightToLeft => new CultureInfo(language).TextInfo.IsRightToLeft;
        public int MaxImageDimension => 32_000;

        public Task<ReadText> ReadAsync(Bitmap picture, ref byte[] staging)
        {
            string path = Path.Combine(Path.GetTempPath(), $"oddsnap-text-{Guid.NewGuid():N}.png");
            picture.Save(path, ImageFormat.Png);
            return ReadAsync(path);
        }

        private async Task<ReadText> ReadAsync(string path)
        {
            try
            {
                string name = Tags.First(tag => tag.Value == language).Key;
                var result = await ProcessRunner.RunAsync(Programs.Find("tesseract")!, [path, "stdout", "-l", name, "--psm", "3", "tsv"], CancellationToken.None).ConfigureAwait(false);
                if (result.ExitCode != 0)
                    throw new InvalidOperationException(ProcessRunner.GetFailureMessage(result, "The text could not be read."));
                return Parse(result.StdOut);
            }
            finally
            {
                File.Delete(path);
            }
        }

        /// <summary>level, page, block, paragraph, line, word, left, top, width, height, confidence, text</summary>
        internal static ReadText Parse(string table)
        {
            var lines = new List<(string Key, List<ReadWord> Words)>();
            foreach (var row in table.Split('\n').Skip(1))
            {
                var cells = row.TrimEnd('\r').Split('\t');
                if (cells.Length < 12 || cells[0] != "5" || string.IsNullOrWhiteSpace(cells[11]))
                    continue;
                string key = string.Join(' ', cells[1..5]);
                if (lines.Count == 0 || lines[^1].Key != key)
                    lines.Add((key, []));
                double Number(int index) => double.Parse(cells[index], CultureInfo.InvariantCulture);
                lines[^1].Words.Add(new ReadWord(cells[11], new RectangleD(Number(6), Number(7), Number(8), Number(9))));
            }

            var read = lines.Select(line => new ReadLine(string.Join(' ', line.Words.Select(word => word.Text)), line.Words)).ToList();
            return new ReadText(string.Join('\n', read.Select(line => line.Text)), read);
        }
    }
}
