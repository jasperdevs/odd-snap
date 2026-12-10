using System.Text.RegularExpressions;
using Xunit;

namespace OddSnap.Tests;

/// <summary>
/// Settings builds its pages on first use, so the elements named on them are reached through properties
/// (SettingsWindow.Pages.g.cs) instead of the fields WPF would make. Those must match the layout file.
/// </summary>
public class SettingsPagesTests
{
    [Fact]
    public void EveryNamedElementOnALazyPageHasItsProperty()
    {
        var root = FindRepositoryRoot();
        var xaml = File.ReadAllText(Path.Combine(root, "src", "OddSnap", "UI", "SettingsWindow.xaml"));
        var properties = File.ReadAllText(Path.Combine(root, "src", "OddSnap", "UI", "Settings", "SettingsWindow.Pages.g.cs"));

        var inLayout = new SortedSet<string>(StringComparer.Ordinal);
        foreach (Match page in Regex.Matches(xaml, @"<controls:LazyPage x:Name=""(\w+)""(.*?)</controls:LazyPage>", RegexOptions.Singleline))
        {
            foreach (Match name in Regex.Matches(page.Groups[2].Value, @"x:Name=""(\w+)"""))
                inLayout.Add($"{name.Groups[1].Value} on {page.Groups[1].Value}");
        }

        var inCode = new SortedSet<string>(
            Regex.Matches(properties, @"private [\w.]+ (\w+) => (\w+)\.Find<").Select(m => $"{m.Groups[1].Value} on {m.Groups[2].Value}"),
            StringComparer.Ordinal);

        Assert.NotEmpty(inLayout);
        Assert.Equal(inLayout, inCode);
    }

    private static string FindRepositoryRoot()
    {
        for (var dir = new DirectoryInfo(AppContext.BaseDirectory); dir is not null; dir = dir.Parent)
        {
            if (File.Exists(Path.Combine(dir.FullName, "OddSnap.sln")))
                return dir.FullName;
        }

        throw new DirectoryNotFoundException("The repository was not found above the test output.");
    }
}
