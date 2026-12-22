using System.Globalization;
using System.Text.Json;
using System.Text.RegularExpressions;
using System.Xml.Linq;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Tests;

public class LocalizationServiceTests
{
    [Theory]
    [InlineData(null, "auto")]
    [InlineData("", "auto")]
    [InlineData("  ", "auto")]
    [InlineData("auto", "auto")]
    [InlineData("AUTO", "auto")]
    public void NormalizeLanguageSetting_AutoAndBlank_ReturnAuto(string? input, string expected)
    {
        Assert.Equal(expected, LocalizationService.NormalizeLanguageSetting(input));
    }

    [Theory]
    [InlineData("zh-TW", "zh-Hant")]
    [InlineData("zh-HK", "zh-Hant")]
    [InlineData("zh-MO", "zh-Hant")]
    [InlineData("zh-Hant", "zh-Hant")]
    [InlineData("zh-CN", "zh-Hans")]
    [InlineData("zh-SG", "zh-Hans")]
    [InlineData("zh", "zh-Hans")]
    [InlineData("pt", "pt-BR")]
    [InlineData("pt-br", "pt-BR")]
    [InlineData("pt-PT", "pt-PT")]
    [InlineData("no", "nb")]
    public void NormalizeLanguageSetting_Aliases_AreMapped(string input, string expected)
    {
        Assert.Equal(expected, LocalizationService.NormalizeLanguageSetting(input));
    }

    [Theory]
    [InlineData("en_US", "en")]   // underscore treated as dash, falls back to neutral
    [InlineData("de-DE", "de")]
    [InlineData("fr", "fr")]
    [InlineData("JA", "ja")]
    public void NormalizeLanguageSetting_RegionalVariants_FallBackToNeutral(string input, string expected)
    {
        Assert.Equal(expected, LocalizationService.NormalizeLanguageSetting(input));
    }

    [Fact]
    public void NormalizeLanguageSetting_UnknownLanguage_ReturnsAuto()
    {
        Assert.Equal("auto", LocalizationService.NormalizeLanguageSetting("xx-YY"));
    }

    [Fact]
    public void ResolveLanguageCode_ExplicitLanguage_IsReturned()
    {
        Assert.Equal("de", LocalizationService.ResolveLanguageCode("de"));
        Assert.Equal("zh-Hant", LocalizationService.ResolveLanguageCode("zh-TW"));
    }

    [Fact]
    public void ResolveLanguageCode_AutoWithSupportedCulture_ResolvesNeutral()
    {
        var result = LocalizationService.ResolveLanguageCode("auto", CultureInfo.GetCultureInfo("fr-FR"));
        Assert.Equal("fr", result);
    }

    [Fact]
    public void ResolveLanguageCode_AutoWithExactRegionalMatch_ReturnsExactCode()
    {
        var result = LocalizationService.ResolveLanguageCode("auto", CultureInfo.GetCultureInfo("pt-BR"));
        Assert.Equal("pt-BR", result);
    }

    [Fact]
    public void ResolveLanguageCode_AutoWithUnsupportedCulture_FallsBackToEnglish()
    {
        var result = LocalizationService.ResolveLanguageCode("auto", CultureInfo.GetCultureInfo("sw-KE"));
        Assert.Equal("en", result);
    }

    [Fact]
    public void ResolveLanguageCode_UnknownSettingWithUnsupportedCulture_FallsBackToEnglish()
    {
        var result = LocalizationService.ResolveLanguageCode("xx", CultureInfo.GetCultureInfo("sw-KE"));
        Assert.Equal("en", result);
    }

    [Fact]
    public void Languages_HaveUniqueCodesAndNonEmptyMetadata()
    {
        var languages = LocalizationService.Languages;
        Assert.NotEmpty(languages);
        Assert.Equal(languages.Count, languages.Select(l => l.Code.ToLowerInvariant()).Distinct().Count());
        Assert.All(languages, l =>
        {
            Assert.False(string.IsNullOrWhiteSpace(l.Code));
            Assert.False(string.IsNullOrWhiteSpace(l.EnglishName));
            Assert.False(string.IsNullOrWhiteSpace(l.NativeName));
        });
    }

    [Fact]
    public void Languages_EnglishIsFirst()
    {
        Assert.Equal("en", LocalizationService.Languages[0].Code);
    }

    [Fact]
    public void Languages_ContainsCoreBuiltIns()
    {
        var codes = LocalizationService.Languages.Select(l => l.Code).ToHashSet(StringComparer.OrdinalIgnoreCase);
        foreach (var expected in new[] { "en", "de", "ja", "zh-Hans", "zh-Hant", "pt-BR", "pt-PT", "nb", "ar", "he" })
            Assert.Contains(expected, codes);
    }

    [Theory]
    [InlineData("ar", true)]
    [InlineData("he", true)]
    [InlineData("en", false)]
    [InlineData("ja", false)]
    [InlineData("de", false)]
    public void GetLanguage_RightToLeftDetection(string code, bool expectedRtl)
    {
        Assert.Equal(expectedRtl, LocalizationService.GetLanguage(code).IsRightToLeft);
    }

    [Fact]
    public void LocalizationJsonFiles_AreCopiedToTestOutput()
    {
        // The app csproj marks Localization\*.json as Content; the ProjectReference must flow them.
        var dir = Path.Combine(AppContext.BaseDirectory, "Localization");
        Assert.True(Directory.Exists(dir), $"Expected localization directory at {dir}");
        Assert.True(File.Exists(Path.Combine(dir, "de.json")), "Expected de.json in test output");
    }

    [Fact]
    public void LocalizationCatalogs_HaveTheSameCompleteNonEmptyKeySet()
    {
        var directory = Path.Combine(AppContext.BaseDirectory, "Localization");
        var englishPath = Path.Combine(directory, "en.json");
        var english = ReadCatalog(englishPath);
        var expectedKeys = english.Keys.ToHashSet(StringComparer.Ordinal);
        var catalogPaths = Directory.GetFiles(directory, "*.json");

        Assert.Equal(LocalizationService.Languages.Count, catalogPaths.Length);
        foreach (var catalogPath in catalogPaths)
        {
            var catalog = ReadCatalog(catalogPath);
            Assert.True(
                expectedKeys.SetEquals(catalog.Keys),
                $"{Path.GetFileName(catalogPath)} does not have the same key set as en.json.");
            Assert.All(catalog, pair =>
                Assert.False(
                    string.IsNullOrWhiteSpace(pair.Value),
                    $"{Path.GetFileName(catalogPath)} has an empty translation for '{pair.Key}'."));
        }
    }

    [Fact]
    public void LocalizationCatalogs_PreserveCompositeFormatArguments()
    {
        var directory = Path.Combine(AppContext.BaseDirectory, "Localization");
        foreach (var catalogPath in Directory.GetFiles(directory, "*.json"))
        {
            foreach (var pair in ReadCatalog(catalogPath))
            {
                if (!System.Text.RegularExpressions.Regex.IsMatch(pair.Key, @"\{\d+[,:}]"))
                    continue;

                var source = System.Text.CompositeFormat.Parse(pair.Key);
                var translation = System.Text.CompositeFormat.Parse(pair.Value);
                Assert.True(source.MinimumArgumentCount == translation.MinimumArgumentCount,
                    $"{Path.GetFileName(catalogPath)} changes the arguments of '{pair.Key}'.");
            }
        }
    }

    // Names, formats and samples that read the same in every language.
    private static readonly HashSet<string> UntranslatedXamlText = new(StringComparer.Ordinal)
    {
        "OddSnap", "Argos Translate", "ChatGPT", "GitHub", "GPL-3.0", "Ko-fi", "PayPal", "Remove.bg",
        "BMP", "JPG", "PNG", "WebP", "MKV", "MP4", "WebM", "FPS",
        "FTP", "OneDrive", "SFTP", "WebDAV",
        "Catbox", "file.io", "Gofile", "Gyazo", "ImgBB", "imgpile", "Litterbox", "tmpfiles.org", "Uguu",
        // Values and examples inside text boxes.
        "auto", "file", "url",
        "Jane Doe, *@gmail.com, 555-0134",
        "e.g. https://s3.us-east-1.amazonaws.com or https://your-id.r2.cloudflarestorage.com",
    };

    [Fact]
    public void VisibleXamlText_HasATranslationKey()
    {
        var root = new DirectoryInfo(AppContext.BaseDirectory);
        while (root is not null && !File.Exists(Path.Combine(root.FullName, "OddSnap.sln")))
            root = root.Parent;
        Assert.NotNull(root);

        var english = ReadCatalog(Path.Combine(AppContext.BaseDirectory, "Localization", "en.json"));
        var files = Directory.GetFiles(Path.Combine(root.FullName, "src", "OddSnap", "UI"), "*.xaml", SearchOption.AllDirectories);
        Assert.NotEmpty(files);

        var missing = files
            .SelectMany(file => VisibleText(XDocument.Load(file)).Select(text => (File: Path.GetFileName(file), Text: text.Trim())))
            .Where(item => item.Text.Any(char.IsLetter) &&
                           !item.Text.StartsWith('{') &&
                           // Links, and sizes such as "1080p", "25 MB" and "60 FPS".
                           !Regex.IsMatch(item.Text, @"^(https?://\S+|\d+(p| MB| FPS))$") &&
                           !UntranslatedXamlText.Contains(item.Text) &&
                           !english.ContainsKey(item.Text))
            .Select(item => $"{item.File}: {item.Text}")
            .Distinct()
            .ToList();

        Assert.True(missing.Count == 0,
            $"Add these to every file in src/OddSnap/Localization:{Environment.NewLine}{string.Join(Environment.NewLine, missing)}");
    }

    private static IEnumerable<string> VisibleText(XDocument xaml)
    {
        string[] visible = ["Text", "Content", "Header", "ToolTip", "PlaceholderText", "Title", "AutomationProperties.Name", "AutomationProperties.HelpText"];
        var attributes = xaml.Descendants().Attributes()
            .Where(attribute => visible.Contains(attribute.Name.LocalName))
            .Select(attribute => attribute.Value);
        var setters = xaml.Descendants()
            .Where(element => element.Name.LocalName == "Setter" && visible.Contains(element.Attribute("Property")?.Value))
            .Select(element => element.Attribute("Value")?.Value ?? "");
        var written = xaml.DescendantNodes().OfType<XText>()
            .Where(text => text.Parent?.Name.LocalName is "TextBlock" or "Run" or "Hyperlink" or "Button")
            .Select(text => text.Value);
        return attributes.Concat(setters).Concat(written);
    }

    [Fact]
    public void TextTranslatedInCode_HasATranslationKey()
    {
        var root = new DirectoryInfo(AppContext.BaseDirectory);
        while (root is not null && !File.Exists(Path.Combine(root.FullName, "OddSnap.sln")))
            root = root.Parent;
        Assert.NotNull(root);

        var source = Path.Combine(root.FullName, "src", "OddSnap");
        var english = ReadCatalog(Path.Combine(source, "Localization", "en.json"));
        var call = new Regex("""LocalizationService\.(?:Translate|Format)\((?:count == 1 \? )?("(?:[^"\\]|\\.)*")(?: : ("(?:[^"\\]|\\.)*"))?""");
        var details = new Regex("""\$"([^"{}\\]+)\\n\{ex\.Message\}""");

        var missing = new SortedSet<string>();
        foreach (var file in Directory.EnumerateFiles(source, "*.cs", SearchOption.AllDirectories)
                     .Where(path => !Path.GetRelativePath(source, path).StartsWith("obj", StringComparison.Ordinal) &&
                                    !Path.GetRelativePath(source, path).StartsWith("bin", StringComparison.Ordinal)))
        {
            var code = File.ReadAllText(file);
            var texts = call.Matches(code)
                .SelectMany(match => new[] { match.Groups[1].Value, match.Groups[2].Value })
                .Where(literal => literal.Length > 0)
                .Select(literal => JsonSerializer.Deserialize<string>(literal)!)
                .Concat(details.Matches(code).Select(match => match.Groups[1].Value));
            foreach (var text in texts.Where(text => text.Any(char.IsLetter) && !english.ContainsKey(text)))
                missing.Add($"{Path.GetFileName(file)}: {text}");
        }

        Assert.Empty(missing);
    }

    [Fact]
    public void Translate_ExplanationWithDetails_TranslatesOnlyTheExplanation()
    {
        const string explanation = "OddSnap could not open this image.";
        var translated = LocalizationService.Translate("de", explanation);

        Assert.NotEqual(explanation, translated);
        Assert.Equal(translated + "\nAccess denied (0x5)", LocalizationService.Translate("de", explanation + "\nAccess denied (0x5)"));
        // Words in somebody's own text stay as they are, even when a button is called the same.
        Assert.Equal("Save\nDelete", LocalizationService.Translate("de", "Save\nDelete"));
    }

    [Fact]
    public void Translate_EnglishTarget_ReturnsSourceText()
    {
        Assert.Equal("History", LocalizationService.Translate("en", "History"));
    }

    [Fact]
    public void Translate_KnownGermanKey_ReturnsTranslation()
    {
        Assert.Equal("Verlauf", LocalizationService.Translate("de", "History"));
    }

    [Fact]
    public void Translate_MissingKey_ReturnsSourceText()
    {
        const string missing = "this-key-does-not-exist-in-any-catalog-12345";
        Assert.Equal(missing, LocalizationService.Translate("de", missing));
    }

    [Fact]
    public void Translate_EmptyText_ReturnsEmpty()
    {
        Assert.Equal("", LocalizationService.Translate("de", ""));
    }

    [Fact]
    public void Translate_DefaultLanguageIsEnglish_ReturnsSourceText()
    {
        // CurrentLanguageCode defaults to "en" in a fresh process
        Assert.Equal("Some untranslated text", LocalizationService.Translate("Some untranslated text"));
    }

    [Fact]
    public void HasInterfaceTranslations_EnglishAlwaysTrue_GermanShipped()
    {
        Assert.True(LocalizationService.HasInterfaceTranslations("en"));
        Assert.True(LocalizationService.HasInterfaceTranslations("de"));
    }

    private static Dictionary<string, string> ReadCatalog(string path) =>
        JsonSerializer.Deserialize<Dictionary<string, string>>(File.ReadAllText(path))
        ?? throw new InvalidDataException($"Could not parse localization catalog {path}.");
}
