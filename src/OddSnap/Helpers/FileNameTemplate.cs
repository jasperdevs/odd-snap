using System.Globalization;
namespace OddSnap.Helpers;

public static class FileNameTemplate
{
    public const string DefaultTemplate = Models.AppSettings.DefaultFileNameTemplate;
    public const string LegacyDefaultTemplate = "oddsnap_{year}-{month}-{day}_{hour}-{min}-{sec}_{rand}";

    public static string Format(string template, int width = 0, int height = 0, string? processName = null)
    {
        var now = DateTime.Now;
        var randomToken = Guid.NewGuid().ToString("N").Substring(0, 4);
        return Render(template, now, randomToken, width, height, processName);
    }

    /// <summary>Format a preset with fixed example values for display.</summary>
    public static string FormatExample(string template)
        => Render(template, new DateTime(2026, 4, 5, 14, 30, 52, 627), "a3f1", 1920, 1080, "game");

    private static string Render(string template, DateTime now, string randomToken, int width, int height, string? processName)
    {
        bool blankTemplate = string.IsNullOrWhiteSpace(template);
        template = NormalizeLegacyPlaceholders(template);
        if (blankTemplate)
            template = DefaultTemplate;

        var result = template
            .Replace("{datetime}", now.ToString("yyyyMMdd_HHmmss", CultureInfo.InvariantCulture))
            .Replace("{date}", now.ToString("yyyyMMdd", CultureInfo.InvariantCulture))
            .Replace("{time}", now.ToString("HHmmss", CultureInfo.InvariantCulture))
            .Replace("{year}", now.ToString("yyyy", CultureInfo.InvariantCulture))
            .Replace("{month}", now.ToString("MM", CultureInfo.InvariantCulture))
            .Replace("{day}", now.ToString("dd", CultureInfo.InvariantCulture))
            .Replace("{hour}", now.ToString("HH", CultureInfo.InvariantCulture))
            .Replace("{min}", now.ToString("mm", CultureInfo.InvariantCulture))
            .Replace("{sec}", now.ToString("ss", CultureInfo.InvariantCulture))
            .Replace("{ms}", now.ToString("fff", CultureInfo.InvariantCulture))
            .Replace("{process}", string.IsNullOrWhiteSpace(processName) ? "unknown" : processName.Trim())
            .Replace("{w}", width > 0 ? width.ToString() : "")
            .Replace("{h}", height > 0 ? height.ToString() : "")
            .Replace("{aspect}", FormatAspectRatio(width, height))
            .Replace("{rand}", randomToken);

        foreach (var c in System.IO.Path.GetInvalidFileNameChars())
            result = result.Replace(c, '_');

        while (result.Contains("__", StringComparison.Ordinal))
            result = result.Replace("__", "_", StringComparison.Ordinal);

        result = result.Trim('_', '-', '.', ' ');

        if (string.IsNullOrWhiteSpace(result) || result.Equals("oddsnap", StringComparison.OrdinalIgnoreCase))
            result = string.Create(CultureInfo.InvariantCulture, $"oddsnap_{now:yyyy-MM-dd_HH-mm-ss}_{randomToken}");

        return result;
    }

    public static readonly string[] Presets =
    {
        "oddsnap_{year}-{month}-{day}_{hour}-{min}_{rand}",
        "oddsnap_{year}-{month}-{day}_{hour}-{min}-{sec}_{rand}",
        "oddsnap_{year}.{month}.{day}_{hour}.{min}.{sec}_{rand}",
    };

    private static string NormalizeLegacyPlaceholders(string template)
    {
        if (string.IsNullOrWhiteSpace(template))
            return "{datetime}_{rand}";

        return ReplaceLoosePlaceholder(
            ReplaceLoosePlaceholder(template, "rand", "{rand}"),
            "datetime",
            "{datetime}");
    }

    private static string ReplaceLoosePlaceholder(string template, string token, string replacement)
    {
        var escapedToken = System.Text.RegularExpressions.Regex.Escape(token);

        template = System.Text.RegularExpressions.Regex.Replace(
            template,
            $@"(?i)\(\s*{escapedToken}\s*\)",
            replacement);
        template = System.Text.RegularExpressions.Regex.Replace(
            template,
            $@"(?i)\[\s*{escapedToken}\s*\]",
            replacement);
        template = System.Text.RegularExpressions.Regex.Replace(
            template,
            $@"(?i)(?<![A-Za-z0-9{{\[(]){escapedToken}(?![A-Za-z0-9}}\])])",
            replacement);
        return template;
    }

    private static string FormatAspectRatio(int width, int height)
    {
        if (width <= 0 || height <= 0)
            return "";

        var gcd = GreatestCommonDivisor(width, height);
        return $"{width / gcd}x{height / gcd}";
    }

    private static int GreatestCommonDivisor(int a, int b)
    {
        a = Math.Abs(a);
        b = Math.Abs(b);
        while (b != 0)
        {
            var next = a % b;
            a = b;
            b = next;
        }

        return Math.Max(1, a);
    }
}
