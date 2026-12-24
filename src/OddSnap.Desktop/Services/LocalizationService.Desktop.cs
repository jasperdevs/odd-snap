using System.Text.Json;
using System.Text.RegularExpressions;

namespace OddSnap.Services;

/// <summary>
/// The texts of the app are written for Windows. What has another name on macOS or Linux is in Localization/mac.json and
/// linux.json, by language, and everything else that only names the system gets its name here.
/// </summary>
public static partial class LocalizationService
{
    private const bool HasSystemWords = true;

    /// <summary>These mean the windows of apps, not the system.</summary>
    private static readonly HashSet<string> AboutWindowsOfApps = new(StringComparer.Ordinal) { "Windows only", "Windows-only detection", "Windows window" };

    private static readonly Dictionary<bool, Dictionary<string, Dictionary<string, string>>> SystemWords = [];

    /// <summary>The key, with the "+" between it and a letter: Ctrl+V is \u2318V.</summary>
    [GeneratedRegex(@"(?<![A-Za-z])(Ctrl|Strg)(?![A-Za-z])(\s?\+\s?(?=[A-Z](?![A-Za-z])))?")]
    private static partial Regex ControlKey();

    static partial void TellSystem(bool rightToLeft) => Toolkit.Desktop.Current.SetDirection(rightToLeft);

    static partial void UseSystemWords(string languageCode, Dictionary<string, string> translations)
    {
        bool mac = System.Windows.SystemLook.IsMac, english = languageCode == DefaultLanguageCode;
        foreach (var (key, text) in translations.ToList())
        {
            if (AboutWindowsOfApps.Contains(key) || !(text.Contains("Windows", StringComparison.Ordinal) || mac && text.Contains("PC", StringComparison.Ordinal)))
                continue;
            // In English "the system" reads better than the name of the one Linux system or another.
            var changed = english && !mac
                ? Regex.Replace(Regex.Replace(Regex.Replace(text, @"^Windows\b", "The system"), @"\b(the )?Windows (system )?(?=language)", "the system "), @"\bWindows\b", "the system")
                : text.Replace("Windows", mac ? "macOS" : "Linux", StringComparison.Ordinal);
            translations[key] = mac ? Regex.Replace(changed, @"\bPC\b", "Mac") : changed;
        }

        if (mac)
            foreach (var (key, text) in translations.ToList())
                if (ControlKey().IsMatch(text))
                    translations[key] = ControlKey().Replace(text, "\u2318");

        if (LoadSystemWords(mac).TryGetValue(languageCode, out var own))
            foreach (var (key, text) in own)
                translations[key] = text;
    }

    private static Dictionary<string, Dictionary<string, string>> LoadSystemWords(bool mac)
    {
        if (SystemWords.TryGetValue(mac, out var loaded))
            return loaded;
        using var file = typeof(LocalizationService).Assembly.GetManifestResourceStream(mac ? "Localization/mac.json" : "Localization/linux.json")!;
        return SystemWords[mac] = JsonSerializer.Deserialize<Dictionary<string, Dictionary<string, string>>>(file)!;
    }

    /// <summary>For the tests, which show the look of both systems one after the other.</summary>
    internal static void ForgetLanguages()
    {
        lock (Gate)
        {
            TranslationCache.Clear();
            ReverseCache.Clear();
        }
    }
}
