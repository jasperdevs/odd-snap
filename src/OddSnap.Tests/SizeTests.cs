using System.Globalization;
using System.IO;
using System.Runtime.CompilerServices;
using System.Text.RegularExpressions;
using OddSnap.Presentation;
using Xunit;

namespace OddSnap.Tests;

/// <summary>
/// Every text, space, corner and control has a size from <see cref="Sizes"/>. This reads the source, so a window with a
/// size of its own fails here and is named with its line.
/// </summary>
public sealed partial class SizeTests
{
    private static readonly double[] TextSizes = [Sizes.TitleBarIcon, Sizes.SmallText, Sizes.Text, Sizes.Icon, Sizes.Subtitle, Sizes.Title];

    /// <summary>The line under a progress bar and beside a selected item, and the buttons of a title bar, as wide as those of Windows.</summary>
    private static readonly double[] WindowsOwn = [3, 46];

    [Fact]
    public void WindowsHaveNoSizesOfTheirOwn()
    {
        var wrong = new List<string>();
        foreach (var (file, line, text) in Lines("*.xaml", "*.cs"))
        {
            // Attributes, setters of styles, and the same in C#.
            foreach (var match in Attribute().Matches(text).Concat(Setter().Matches(text)).Concat(Assignment().Matches(text)))
            {
                string name = match.Groups["name"].Value;
                var values = Numbers(match.Groups["value"].Value);
                bool right = name switch
                {
                    "FontSize" => values.All(value => TextSizes.Contains(value)),
                    "Margin" or "Padding" => values.All(IsSpace),
                    "CornerRadius" => values.All(IsCorner),
                    _ => values.All(value => IsSpace(value) || WindowsOwn.Contains(value)),
                };
                if (!right)
                    wrong.Add($"{file}:{line} {match.Value}");
            }

            foreach (Match match in Struct().Matches(text))
            {
                var values = Numbers(match.Groups["value"].Value);
                if (!values.All(match.Groups["name"].Value == "CornerRadius" ? IsCorner : IsSpace))
                    wrong.Add($"{file}:{line} {match.Value}");
            }
        }

        Assert.True(wrong.Count == 0, "Not a size from Sizes:\n" + string.Join("\n", wrong));
    }

    [Fact]
    public void CaptureToolsHaveNoSizesOfTheirOwn()
    {
        // Whole numbers place things. The ones with a fraction draw icons, handles and the edges of things.
        var wrong = Lines("*.cs")
            .SelectMany(line => Scaled().Matches(line.Text).Select(match => (line.File, line.Line, match)))
            .Where(found => !IsSpace(double.Parse(found.match.Groups["value"].Value, CultureInfo.InvariantCulture)))
            .Select(found => $"{found.File}:{found.Line} {found.match.Value}")
            .Where(found => !DrawingDetails.Any(found.Contains))
            .ToList();

        Assert.True(wrong.Count == 0, "Not a size from Sizes:\n" + string.Join("\n", wrong));
    }

    /// <summary>What is drawn there is a line, a handle or a grip, and not something with a place in a layout.</summary>
    private static readonly string[] DrawingDetails =
        ["WindowsHandleRenderer.cs", "PickerMagnifierForm.cs", "RecordingBorderForm.cs", "RegionOverlayForm.EditorWindow.cs", "RegionOverlayForm.State.cs", "ScaleForScreen(3)", "ScaleInt(46)"];

    private static bool IsSpace(double value) => Math.Abs(value) is 0 or 1 or 2 || value % Sizes.Step == 0;

    /// <summary>Controls, surfaces, and half of something small that is round.</summary>
    private static bool IsCorner(double value) => value is 0 or 1.5 or 2 or 4 or 8 or 12 or 16 or 18;

    private static double[] Numbers(string text) => [.. Number().Matches(text).Select(match => double.Parse(match.Value, CultureInfo.InvariantCulture))];

    /// <summary>Not the Looks of OddSnap.Toolkit: those have the sizes Apple and GNOME publish.</summary>
    private static IEnumerable<(string File, int Line, string Text)> Lines(params string[] kinds)
    {
        string source = Path.GetFullPath(Path.Combine(ThisFolder(), ".."));
        foreach (string project in (string[])["OddSnap", "OddSnap.Desktop"])
        {
            string folder = Path.Combine(source, project);
            var files = kinds.SelectMany(kind => Directory.EnumerateFiles(folder, kind, SearchOption.AllDirectories));
            foreach (string file in files.Where(file => !Path.GetRelativePath(folder, file).StartsWith("obj") && !Path.GetRelativePath(folder, file).StartsWith("bin")))
            {
                int number = 0;
                foreach (string line in File.ReadLines(file))
                    yield return (Path.GetFileName(file), ++number, line);
            }
        }
    }

    private static string ThisFolder([CallerFilePath] string file = "") => Path.GetDirectoryName(file)!;

    private const string Names = "(?<name>Margin|Padding|FontSize|CornerRadius|Width|Height|MinWidth|MinHeight|MaxWidth|MaxHeight)";

    [GeneratedRegex("""(?<![\w.])""" + Names + """="(?<value>-?[\d., -]+)" """, RegexOptions.IgnorePatternWhitespace)]
    private static partial Regex Attribute();

    [GeneratedRegex("Property=\"(?:\\w+\\.)?" + Names + "\"\\ Value=\"(?<value>-?[\\d., -]+)\"")]
    private static partial Regex Setter();

    [GeneratedRegex(@"\b" + Names + @"\ =\ (?<value>-?\d+(?:\.\d+)?)(?=\s*[,;}])")]
    private static partial Regex Assignment();

    [GeneratedRegex(@"new\ (?:System\.Windows\.)?(?<name>Thickness|CornerRadius|GridLength)\((?<value>-?[\d., -]+)\)")]
    private static partial Regex Struct();

    [GeneratedRegex(@"\bScale(?:Int|ForScreen)\((?<value>\d+)\)")]
    private static partial Regex Scaled();

    [GeneratedRegex(@"-?\d+(?:\.\d+)?")]
    private static partial Regex Number();
}
