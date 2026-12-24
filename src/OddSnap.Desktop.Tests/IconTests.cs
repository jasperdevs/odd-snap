using System.Globalization;
using System.Runtime.CompilerServices;
using System.Text.RegularExpressions;
using SkiaSharp;
using Xunit;

namespace OddSnap.Desktop.Tests;

/// <summary>The icon fonts of Windows are not on other systems, so every icon has to be in ours.</summary>
public partial class IconTests
{
    [GeneratedRegex(@"\\u([EF][0-9A-Fa-f]{3})|&#x([EF][0-9A-Fa-f]{3});", RegexOptions.IgnoreCase)]
    private static partial Regex Icon();

    [Fact]
    public void EveryIconOfTheAppIsInTheFont()
    {
        using var font = SKTypeface.FromStream(typeof(System.Windows.SystemLook).Assembly.GetManifestResourceStream("Icons.ttf"));
        var missing = from folder in new[] { "OddSnap", "OddSnap.Desktop" }
                      from file in Directory.EnumerateFiles(Path.Combine(Source(), folder), "*", SearchOption.AllDirectories)
                      where Path.GetExtension(file) is ".cs" or ".xaml" && !file.Contains($"{Path.DirectorySeparatorChar}obj{Path.DirectorySeparatorChar}", StringComparison.Ordinal)
                          && !file.Contains($"{Path.DirectorySeparatorChar}Platform{Path.DirectorySeparatorChar}", StringComparison.Ordinal) // keys of a Mac
                      from Match match in Icon().Matches(File.ReadAllText(file))
                      let code = int.Parse(match.Groups[1].Value + match.Groups[2].Value, NumberStyles.HexNumber, CultureInfo.InvariantCulture)
                      where code is >= 0xE700 and < 0xF8FF && !font.ContainsGlyph(code)
                      select $"{code:X} in {Path.GetFileName(file)}";
        Assert.Empty(missing.Distinct());
    }

    private static string Source([CallerFilePath] string here = "") => Path.GetDirectoryName(Path.GetDirectoryName(here))!;
}
