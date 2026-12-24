using System.Text.Json;
using System.Text.RegularExpressions;
using OddSnap.Services;
using Xunit;

namespace OddSnap.Desktop.Tests;

/// <summary>The texts are written for Windows, and nobody should see that on another system.</summary>
public class SystemWordsTests
{
    private static Dictionary<string, T> Read<T>(Stream file)
    {
        using (file)
            return JsonSerializer.Deserialize<Dictionary<string, T>>(file)!;
    }

    private static Dictionary<string, string> Language(string code) =>
        Read<string>(File.OpenRead(Path.Combine(AppContext.BaseDirectory, "Localization", code + ".json")));

    [Theory]
    [InlineData("mac")]
    [InlineData("linux")]
    public void EveryLanguageHasTheSameWords(string system)
    {
        var words = Read<Dictionary<string, string>>(typeof(LocalizationService).Assembly.GetManifestResourceStream($"Localization/{system}.json")!);
        var languages = Directory.GetFiles(Path.Combine(AppContext.BaseDirectory, "Localization"), "*.json").Select(file => Path.GetFileNameWithoutExtension(file)!).Order();
        Assert.Equal(languages, words.Keys.Order());
        var keys = words["en"].Keys.Order().ToList();
        Assert.Empty(keys.Except(Language("en").Keys));
        Assert.All(words, language =>
        {
            Assert.Equal(keys, language.Value.Keys.Order());
            Assert.All(language.Value, text => Assert.Equal(Placeholders(text.Key), Placeholders(text.Value)));
        });
    }

    private static IEnumerable<string> Placeholders(string text) => Regex.Matches(text, @"\{\d[^}]*\}").Select(match => match.Value).Order();

    [Theory]
    [InlineData(true)]
    [InlineData(false)]
    public void NoTextNamesWindows(bool mac) => AppThread.Run(() =>
    {
        AppThread.UseLook(mac, dark: true);
        var named = from language in LocalizationService.Languages
                    from key in Language("en").Keys
                    where key is not ("Windows only" or "Windows-only detection" or "Windows window")
                    let text = LocalizationService.Translate(language.Code, key)
                    where Regex.IsMatch(text, mac ? @"\bWindows\b|\bExplorer\b|Recycle Bin|Ctrl|Strg" : @"\bWindows\b|\bExplorer\b|Recycle Bin")
                    select $"{language.Code}: {text}";
        Assert.Empty(named);
    });

    [Theory]
    [InlineData("Ctrl+Z", "\u2318Z", "Ctrl+Z")]
    [InlineData("Ctrl+Y", "\u21E7\u2318Z", "Ctrl+Shift+Z")]
    [InlineData("Ctrl++", "\u2318+", "Ctrl++")]
    [InlineData("Alt+Up", "\u2325\u2191", "Alt+Up")]
    [InlineData("Del", "Del", "Del")]
    public void ShortcutsAreWrittenAsTheSystemDoes(string written, string mac, string linux) => AppThread.Run(() =>
    {
        AppThread.UseLook(mac: true, dark: true);
        Assert.Equal(mac, Helpers.HotkeyFormatter.Shown(written));
        AppThread.UseLook(mac: false, dark: true);
        if (!OperatingSystem.IsWindows())
            Assert.Equal(linux, Helpers.HotkeyFormatter.Shown(written));
    });

    [Fact]
    public void AnotherLanguageAndBackGivesTheSameText() => AppThread.Run(() =>
    {
        AppThread.UseLook(mac: true, dark: true);
        const string key = "Start OddSnap automatically when Windows starts.";
        var english = LocalizationService.Translate("en", key);
        Assert.Equal("Open OddSnap automatically when you log in.", english);
        var german = LocalizationService.Translate("de", LocalizationService.ToSourceKey(english));
        Assert.NotEqual(english, german);
        Assert.Equal(english, LocalizationService.Translate("en", LocalizationService.ToSourceKey(german)));
    });
}
