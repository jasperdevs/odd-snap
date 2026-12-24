using System.Globalization;
using System.IO;
using System.Text.Json;

namespace OddSnap.Services;

public sealed record LocalizationLanguage(string Code, string EnglishName, string NativeName, bool IsRightToLeft);

/// <summary>
/// One piece of a runtime-composed string: a translation key plus the arguments
/// that are formatted into it. Text passed to the UI as a formatted string
/// cannot be re-translated later, so the pieces are kept and re-rendered on a
/// language change.
/// </summary>
public readonly record struct LocalizedTextSegment(string Key, params object?[] Args);

public static partial class LocalizationService
{
    public const string AutoLanguageCode = "auto";
    public const string DefaultLanguageCode = "en";

    private static readonly LocalizationLanguage[] BuiltInLanguages =
    [
        new(DefaultLanguageCode, "English", "English", false),
        new("ar", "Arabic", "العربية", true),
        new("bg", "Bulgarian", "Български", false),
        new("ca", "Catalan", "Català", false),
        new("cs", "Czech", "Čeština", false),
        new("da", "Danish", "Dansk", false),
        new("de", "German", "Deutsch", false),
        new("el", "Greek", "Ελληνικά", false),
        new("es", "Spanish", "Español", false),
        new("et", "Estonian", "Eesti", false),
        new("fi", "Finnish", "Suomi", false),
        new("fr", "French", "Français", false),
        new("he", "Hebrew", "עברית", true),
        new("hi", "Hindi", "हिन्दी", false),
        new("hr", "Croatian", "Hrvatski", false),
        new("hu", "Hungarian", "Magyar", false),
        new("id", "Indonesian", "Indonesia", false),
        new("it", "Italian", "Italiano", false),
        new("ja", "Japanese", "日本語", false),
        new("ko", "Korean", "한국어", false),
        new("lt", "Lithuanian", "Lietuvių", false),
        new("lv", "Latvian", "Latviešu", false),
        new("ms", "Malay", "Melayu", false),
        new("nb", "Norwegian Bokmål", "Norsk bokmål", false),
        new("nl", "Dutch", "Nederlands", false),
        new("pl", "Polish", "Polski", false),
        new("pt-BR", "Portuguese (Brazil)", "Português (Brasil)", false),
        new("pt-PT", "Portuguese (Portugal)", "Português (Portugal)", false),
        new("ro", "Romanian", "Română", false),
        new("ru", "Russian", "Русский", false),
        new("sk", "Slovak", "Slovenčina", false),
        new("sl", "Slovenian", "Slovenščina", false),
        new("sr-Latn", "Serbian (Latin)", "Srpski (latinica)", false),
        new("sv", "Swedish", "Svenska", false),
        new("th", "Thai", "ไทย", false),
        new("tr", "Turkish", "Türkçe", false),
        new("uk", "Ukrainian", "Українська", false),
        new("vi", "Vietnamese", "Tiếng Việt", false),
        new("zh-Hans", "Chinese (Simplified)", "简体中文", false),
        new("zh-Hant", "Chinese (Traditional)", "繁體中文", false),
    ];

    /// <summary>
    /// Formats a composed string from its template and arguments. Each template
    /// key and each string argument is looked up in the active language.
    /// </summary>
    private static string RenderSegments(LocalizedTextSegment[] segments)
    {
        var parts = new string[segments.Length];
        for (var i = 0; i < segments.Length; i++)
        {
            var segment = segments[i];
            var args = new object?[segment.Args.Length];
            for (var a = 0; a < args.Length; a++)
                args[a] = segment.Args[a] is string s ? Translate(s) : segment.Args[a];

            parts[i] = string.Format(Translate(segment.Key), args);
        }

        return string.Join(" ", parts);
    }

    private static readonly object Gate = new();
    private static readonly Dictionary<string, IReadOnlyDictionary<string, string>> TranslationCache =
        new(StringComparer.OrdinalIgnoreCase);

    /// <summary>
    /// Raised after the interface language changes. Controls that build text by
    /// formatting a template (tooltips such as "Open {0} after a capture") cannot
    /// be re-translated by <see cref="ApplyTo"/>, because the formatted result is
    /// not a lookup key. They subscribe here and rebuild instead.
    /// </summary>
    public static event Action? LanguageChanged;

    internal static void RaiseLanguageChanged() => LanguageChanged?.Invoke();

    public static string CurrentLanguageCode { get; private set; } = DefaultLanguageCode;
    public static string CurrentLanguageSetting { get; private set; } = AutoLanguageCode;

    /// <summary>
    /// The <see cref="CultureInfo"/> that matches the active interface
    /// language, for date and number formatting in the UI.
    /// </summary>
    public static CultureInfo CurrentCulture
    {
        get
        {
            try
            {
                return CultureInfo.GetCultureInfo(CurrentLanguageCode);
            }
            catch (CultureNotFoundException)
            {
                return CultureInfo.InvariantCulture;
            }
        }
    }

    // Read once: every text lookup asks for this, and the files only change with an update.
    private static readonly Lazy<IReadOnlyList<LocalizationLanguage>> AvailableLanguages = new(GetAvailableLanguages);

    public static IReadOnlyList<LocalizationLanguage> Languages => AvailableLanguages.Value;

    public static bool HasInterfaceTranslations(string languageCode)
    {
        var normalized = NormalizeLanguageSetting(languageCode);
        if (string.Equals(normalized, DefaultLanguageCode, StringComparison.OrdinalIgnoreCase))
            return true;

        if (string.Equals(normalized, AutoLanguageCode, StringComparison.OrdinalIgnoreCase))
            normalized = ResolveLanguageCode(normalized);

        return File.Exists(Path.Combine(GetLocalizationDirectory(), $"{normalized}.json"));
    }

    public static string NormalizeLanguageSetting(string? languageCode)
    {
        if (string.IsNullOrWhiteSpace(languageCode) ||
            string.Equals(languageCode, AutoLanguageCode, StringComparison.OrdinalIgnoreCase))
        {
            return AutoLanguageCode;
        }

        var normalized = NormalizeLanguageAlias(languageCode.Trim().Replace('_', '-'));
        var languages = Languages;
        var exact = languages.FirstOrDefault(language =>
            string.Equals(language.Code, normalized, StringComparison.OrdinalIgnoreCase));
        if (exact is not null)
            return exact.Code;

        var neutral = NormalizeLanguageAlias(normalized.Split('-', 2)[0]);
        return languages.Any(language => string.Equals(language.Code, neutral, StringComparison.OrdinalIgnoreCase))
            ? neutral
            : AutoLanguageCode;
    }

    private static string NormalizeLanguageAlias(string languageCode)
    {
        if (languageCode.StartsWith("zh", StringComparison.OrdinalIgnoreCase))
        {
            return languageCode.Equals("zh-TW", StringComparison.OrdinalIgnoreCase) ||
                   languageCode.Equals("zh-HK", StringComparison.OrdinalIgnoreCase) ||
                   languageCode.Equals("zh-MO", StringComparison.OrdinalIgnoreCase) ||
                   languageCode.Equals("zh-Hant", StringComparison.OrdinalIgnoreCase)
                ? "zh-Hant"
                : "zh-Hans";
        }

        if (languageCode.Equals("pt", StringComparison.OrdinalIgnoreCase))
            return "pt-BR";

        if (languageCode.Equals("no", StringComparison.OrdinalIgnoreCase))
            return "nb";

        return languageCode;
    }

    public static string ResolveLanguageCode(string? languageSetting, CultureInfo? systemCulture = null)
    {
        var normalized = NormalizeLanguageSetting(languageSetting);
        if (!string.Equals(normalized, AutoLanguageCode, StringComparison.OrdinalIgnoreCase))
            return normalized;

        var culture = systemCulture ?? CultureInfo.CurrentUICulture;
        var languages = Languages;
        var exact = languages.FirstOrDefault(language =>
            string.Equals(language.Code, culture.Name, StringComparison.OrdinalIgnoreCase));
        if (exact is not null)
            return exact.Code;

        var neutral = culture.TwoLetterISOLanguageName;
        return languages.Any(language => string.Equals(language.Code, neutral, StringComparison.OrdinalIgnoreCase))
            ? neutral
            : DefaultLanguageCode;
    }

    public static LocalizationLanguage GetLanguage(string languageCode)
    {
        var resolved = ResolveLanguageCode(languageCode);
        return Languages.First(language => string.Equals(language.Code, resolved, StringComparison.OrdinalIgnoreCase));
    }

    public static void ApplyCurrentCulture(string? languageSetting)
    {
        CurrentLanguageSetting = NormalizeLanguageSetting(languageSetting);
        var previousLanguageCode = CurrentLanguageCode;
        var languageCode = ResolveLanguageCode(CurrentLanguageSetting);
        CurrentLanguageCode = languageCode;

        try
        {
            var culture = CultureInfo.GetCultureInfo(languageCode);
            CultureInfo.CurrentUICulture = culture;
            CultureInfo.CurrentCulture = culture;
            CultureInfo.DefaultThreadCurrentUICulture = culture;
            CultureInfo.DefaultThreadCurrentCulture = culture;
        }
        catch (CultureNotFoundException)
        {
            CurrentLanguageCode = DefaultLanguageCode;
        }

        PublishUiFontResources(CurrentLanguageCode);

        if (!string.Equals(previousLanguageCode, CurrentLanguageCode, StringComparison.OrdinalIgnoreCase))
            RaiseLanguageChanged();
    }

    /// <summary>
    /// Comma-separated WPF font stack for the active interface language. The first family
    /// is the Windows 11 Latin UI face, then the Windows 10 one; the families after it are CJK fallbacks so CJK
    /// glyphs land on a known screen font instead of WPF's language-based auto-fallback.
    /// That fallback resolves zh-Hant to "Microsoft JhengHei UI", which is noticeably
    /// lighter than the YaHei used for zh-Hans and renders as faint, broken-looking
    /// strokes at the 11-13px sizes this app uses. Nothing is bundled; the stack relies
    /// only on fonts that ship with Windows. Keep the App.xaml defaults (UiFontFamily /
    /// UiDisplayFontFamily) in sync with this.
    /// </summary>
    public static string UiFontStack(string? languageCode = null)
        => BuildUiFontStack("Segoe UI Variable Text", languageCode);

    /// <inheritdoc cref="UiFontStack"/>
    public static string UiDisplayFontStack(string? languageCode = null)
        => BuildUiFontStack("Segoe UI Variable Display", languageCode);

    private static string BuildUiFontStack(string latinFamily, string? languageCode)
    {
        var code = ResolveLanguageCode(languageCode ?? CurrentLanguageCode);
        var cjk = code switch
        {
            // YaHei is heavier and crisper than JhengHei at UI sizes; JhengHei stays in the
            // list as a safety net for the rare glyph YaHei does not carry.
            var c when c.StartsWith("zh", StringComparison.OrdinalIgnoreCase)
                => "Microsoft YaHei UI, Microsoft JhengHei UI",
            var c when c.StartsWith("ja", StringComparison.OrdinalIgnoreCase)
                => "Yu Gothic UI, Meiryo UI, Microsoft YaHei UI",
            var c when c.StartsWith("ko", StringComparison.OrdinalIgnoreCase)
                => "Malgun Gothic, Microsoft YaHei UI",
            // Everything else (Latin, Cyrillic, Arabic, Thai, …) is covered by the Latin face
            // plus WPF's own fallback; the CJK families are only a last resort.
            _ => "Microsoft YaHei UI, Microsoft JhengHei UI, Malgun Gothic, Yu Gothic UI",
        };

        return $"{latinFamily}, Segoe UI, {cjk}";
    }

    public static string ResolveContentLanguageCode(string? languageSetting = null, CultureInfo? systemCulture = null)
    {
        var normalized = NormalizeLanguageSetting(languageSetting ?? CurrentLanguageSetting);
        if (!string.Equals(normalized, AutoLanguageCode, StringComparison.OrdinalIgnoreCase))
            return ResolveLanguageCode(normalized);

        var culture = systemCulture ?? CultureInfo.InstalledUICulture;
        return string.IsNullOrWhiteSpace(culture.Name) ? DefaultLanguageCode : culture.Name;
    }

    public static string Translate(string text) => Translate(CurrentLanguageCode, text);

    public static string Translate(string languageCode, string text)
    {
        if (string.IsNullOrEmpty(text))
            return text;

        var resolved = ResolveLanguageCode(languageCode);
        if (string.Equals(resolved, DefaultLanguageCode, StringComparison.OrdinalIgnoreCase))
            return ToSourceKey(text);

        var translations = GetTranslations(resolved);
        if (TryLookupIgnoringPadding(translations, text, out var translated))
            return translated;

        if (text.Contains('\n') && TryTranslateLines(translations, text, out var lines))
            return lines;

        // No entry for an explicit Translate() call: the string will show in
        // English inside a translated UI, so record where it came from.
        NoteMiss("Translate", resolved, text);
        return text;
    }

    /// <summary>Translates <paramref name="template"/>, then fills in its {0}, {1}... in the interface language.</summary>
    public static string Format(string template, params object?[] args) =>
        string.Format(CurrentCulture, Translate(template), args);

    /// <summary>
    /// Error messages are an explanation with the technical details on the next line, and only the
    /// explanation has a translation. Only whole sentences are looked up, so a word in somebody's
    /// recognized text that happens to be a button name stays as it is.
    /// </summary>
    private static bool TryTranslateLines(IReadOnlyDictionary<string, string> translations, string text, out string result)
    {
        var lines = text.Split('\n');
        bool any = false;
        for (int i = 0; i < lines.Length; i++)
        {
            var line = lines[i].Trim();
            if (line.Length == 0 || line[^1] is not ('.' or '?' or '!') || !line.Contains(' '))
                continue;
            if (!TryLookupIgnoringPadding(translations, lines[i], out var translated))
                continue;
            lines[i] = translated;
            any = true;
        }

        result = any ? string.Join('\n', lines) : text;
        return any;
    }

    /// <summary>
    /// Looks <paramref name="text"/> up in a translation table. XAML text often
    /// carries insignificant padding — for example
    /// <c>Text="  100MB max · Free"</c> uses leading spaces as a chip's inner
    /// spacing — so when the padded form is not a key the trimmed form is tried
    /// and the surrounding whitespace is re-applied to the result. Without this
    /// such labels silently stay English in every translated UI.
    /// </summary>
    private static bool TryLookupIgnoringPadding(
        IReadOnlyDictionary<string, string> translations,
        string text,
        out string result)
    {
        if (translations.TryGetValue(text, out var exact) && !string.IsNullOrWhiteSpace(exact))
        {
            result = exact;
            return true;
        }

        var trimmed = text.Trim();
        if (trimmed.Length != 0 &&
            trimmed.Length != text.Length &&
            translations.TryGetValue(trimmed, out var inner) &&
            !string.IsNullOrWhiteSpace(inner))
        {
            var leadingLength = text.Length - text.TrimStart().Length;
            var trailingLength = text.Length - text.TrimEnd().Length;
            result = text[..leadingLength] + inner + text[(text.Length - trailingLength)..];
            return true;
        }

        result = text;
        return false;
    }

    private static readonly HashSet<string> MissLog = new(StringComparer.Ordinal);

    private static void NoteMiss(string origin, string languageCode, string text)
    {
        // English is the source language: an "untranslated" English string is not a gap,
        // and logging thousands of them slowed every Settings open.
        if (string.Equals(languageCode, DefaultLanguageCode, StringComparison.OrdinalIgnoreCase))
            return;

        // A string with no Latin letters is already translated (or is data), so
        // reporting it would bury the real gaps in noise.
        var hasLatinLetter = false;
        foreach (var ch in text)
        {
            if (ch is >= 'A' and <= 'Z' or >= 'a' and <= 'z')
            {
                hasLatinLetter = true;
                break;
            }
        }

        if (!hasLatinLetter)
            return;

        string fingerprint = languageCode + "\u0000" + origin + "\u0000" + text;
        lock (Gate)
        {
            if (!MissLog.Add(fingerprint))
                return;
        }

        AppDiagnostics.LogInfo("localization.miss", $"{origin} [{languageCode}]: {text}");
    }

    /// <summary>
    /// Maps an already-translated string back to its English source key, so a
    /// control that was localized once can be re-localized after a language
    /// switch. Without this an element that holds Chinese would keep the
    /// Chinese text when the user picks English, because the value already on
    /// the control looks like a valid source string.
    /// </summary>
    private static readonly Dictionary<string, IReadOnlyDictionary<string, string>> ReverseCache =
        new(StringComparer.OrdinalIgnoreCase);

    private static IReadOnlyDictionary<string, string> GetReverseIndex(string languageCode)
    {
        lock (Gate)
        {
            if (ReverseCache.TryGetValue(languageCode, out var cached))
                return cached;

            var reverse = new Dictionary<string, string>(StringComparer.Ordinal);
            foreach (var pair in GetTranslations(languageCode))
            {
                // First write wins: if two keys share a translation we keep the
                // earlier one so the mapping stays stable between runs.
                if (!string.IsNullOrWhiteSpace(pair.Value) && !reverse.ContainsKey(pair.Value))
                    reverse[pair.Value] = pair.Key;
            }

            ReverseCache[languageCode] = reverse;
            return reverse;
        }
    }

    /// <summary>
    /// Returns the English source key for <paramref name="value"/> by looking
    /// it up in every translation table used since the app started; text on a
    /// control cannot be in any other language. If the value is already an
    /// English key (or unknown) it is returned unchanged. Controls that show a
    /// title stored in a custom property use this to remember the authored text
    /// while a language is active.
    /// </summary>
    public static string ToSourceKey(string value)
    {
        if (string.IsNullOrEmpty(value))
            return value;

        // Until another language was used, there is nothing it could be a translation in.
        if (!char.IsWhiteSpace(value[0]) && !char.IsWhiteSpace(value[^1]))
        {
            lock (Gate)
            {
                bool onlyEnglish = true;
                foreach (var used in TranslationCache.Keys)
                    onlyEnglish &= string.Equals(used, DefaultLanguageCode, StringComparison.OrdinalIgnoreCase);
                if (onlyEnglish)
                    return value;
            }
        }

        // Fast path: the string is itself a known key.
        if (GetTranslations(DefaultLanguageCode) is { } english && english.ContainsKey(value))
            return value;

        // Padded text (XAML uses leading spaces as inner spacing) maps to the
        // trimmed key, so the stored source stays clean.
        var trimmed = value.Trim();
        if (trimmed.Length != 0 && trimmed.Length != value.Length &&
            GetTranslations(DefaultLanguageCode) is { } englishTrimmed && englishTrimmed.ContainsKey(trimmed))
        {
            return trimmed;
        }

        string[] usedLanguages;
        lock (Gate)
            usedLanguages = [.. TranslationCache.Keys];

        foreach (var languageCode in usedLanguages)
        {
            if (string.Equals(languageCode, DefaultLanguageCode, StringComparison.OrdinalIgnoreCase))
                continue;

            if (GetReverseIndex(languageCode).TryGetValue(value, out var englishKey))
                return englishKey;
        }

        return value;
    }

    private static bool IsPrivateUseGlyph(string? text)
    {
        if (string.IsNullOrWhiteSpace(text))
            return false;

        var trimmed = text.Trim();
        return trimmed.Length <= 2 && trimmed.All(ch => ch is >= '\uE000' and <= '\uF8FF');
    }

    private static IReadOnlyDictionary<string, string> GetTranslations(string languageCode)
    {
        lock (Gate)
        {
            if (TranslationCache.TryGetValue(languageCode, out var cached))
                return cached;

            var loaded = LoadTranslations(languageCode);
            TranslationCache[languageCode] = loaded;
            return loaded;
        }
    }

    private static IReadOnlyDictionary<string, string> LoadTranslations(string languageCode)
    {
        var path = Path.Combine(GetLocalizationDirectory(), $"{languageCode}.json");
        if (!File.Exists(path))
            return new Dictionary<string, string>(StringComparer.Ordinal);

        try
        {
            return JsonSerializer.Deserialize<Dictionary<string, string>>(File.ReadAllBytes(path)) ??
                   new Dictionary<string, string>(StringComparer.Ordinal);
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogError("localization.load", ex, $"Failed to load {path}.");
            return new Dictionary<string, string>(StringComparer.Ordinal);
        }
    }

    private static IReadOnlyList<LocalizationLanguage> GetAvailableLanguages()
    {
        var languages = new Dictionary<string, LocalizationLanguage>(StringComparer.OrdinalIgnoreCase);
        foreach (var language in BuiltInLanguages)
            languages[language.Code] = language;

        var directory = GetLocalizationDirectory();
        if (Directory.Exists(directory))
        {
            foreach (var file in Directory.EnumerateFiles(directory, "*.json"))
            {
                var code = Path.GetFileNameWithoutExtension(file);
                if (!string.IsNullOrWhiteSpace(code) && !languages.ContainsKey(code))
                    languages[code] = CreateLanguageFromCode(code);
            }
        }

        return languages.Values
            .OrderBy(language => string.Equals(language.Code, DefaultLanguageCode, StringComparison.OrdinalIgnoreCase) ? 0 : 1)
            .ThenBy(language => language.EnglishName, StringComparer.OrdinalIgnoreCase)
            .ToArray();
    }

    private static LocalizationLanguage CreateLanguageFromCode(string code)
    {
        try
        {
            var culture = CultureInfo.GetCultureInfo(code);
            return new LocalizationLanguage(code, culture.EnglishName, culture.NativeName, culture.TextInfo.IsRightToLeft);
        }
        catch (CultureNotFoundException)
        {
            return new LocalizationLanguage(code, code, code, false);
        }
    }

    private static string GetLocalizationDirectory() =>
        Path.Combine(AppContext.BaseDirectory, "Localization");
}
