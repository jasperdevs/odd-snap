using System.Text;
using OddSnap.Services;

namespace OddSnap.Platform.Linux;

/// <summary>
/// COSMIC has no shortcuts for programs yet. There they go to the custom shortcuts in its keyboard settings, which are a file
/// that it reads again as soon as it changes. As in <see cref="GnomeShortcuts"/>, one tells the running OddSnap or starts it.
/// </summary>
internal static class CosmicShortcuts
{
    public static bool IsHere => (Environment.GetEnvironmentVariable("XDG_CURRENT_DESKTOP") ?? "").Contains("COSMIC", StringComparison.OrdinalIgnoreCase);

    private static string FilePath => Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData, Environment.SpecialFolderOption.DoNotVerify),
        "cosmic", "com.system76.CosmicSettings.Shortcuts", "v1", "custom");

    /// <summary>These and no others of ours. Those of the user stay as they are.</summary>
    public static bool Set(IReadOnlyList<(string Id, string Description, string Trigger)> shortcuts)
    {
        try
        {
            string path = FilePath;
            string old = File.Exists(path) ? File.ReadAllText(path) : "";
            if (Change(old, [.. shortcuts.Select(shortcut => Entry(shortcut, UninstallService.Program))]) is not { } text)
                return false;
            if (text == old || old.Length == 0 && shortcuts.Count == 0)
                return true;
            Directory.CreateDirectory(Path.GetDirectoryName(path)!);
            string next = path + ".oddsnap";
            File.WriteAllText(next, text);
            File.Move(next, path, true);
            return true;
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            AppDiagnostics.LogWarning("linux.shortcuts", ex.Message);
            return false;
        }
    }

    internal static string Entry((string Id, string Description, string Trigger) shortcut, string program)
    {
        var parts = shortcut.Trigger.Split('+');
        var modifiers = parts[..^1].Select(part => part switch { "CTRL" => "Ctrl", "ALT" => "Alt", "SHIFT" => "Shift", _ => "Super" });
        return $"(modifiers: [{string.Join(", ", modifiers)}], key: {Quote(parts[^1])}, description: Some({Quote("OddSnap: " + shortcut.Description)})): Spawn({Quote(GnomeShortcuts.Command(program, shortcut.Id))})";
    }

    private static string Quote(string text) => "\"" + text.Replace("\\", "\\\\").Replace("\"", "\\\"") + "\"";

    /// <summary>The file with these entries in place of the ones we wrote before. Null when it is not what we know.</summary>
    internal static string? Change(string text, IReadOnlyList<string> ours)
    {
        List<string> others = [];
        if (text.Trim().Length > 0)
        {
            if (Split(text) is not { } entries)
                return null;
            others = entries.Where(entry => !entry.Contains(Portal.Name, StringComparison.Ordinal)).ToList();
            if (others.Count == entries.Count && ours.Count == 0)
                return text;
        }

        // Of two for the same keys COSMIC takes the last, so those of the user come after ours.
        var result = new StringBuilder("{\n");
        foreach (string entry in ours.Concat(others))
            result.Append("    ").Append(entry).Append(",\n");
        return result.Append("}\n").ToString();
    }

    /// <summary>What is between the braces, cut at the commas that are not inside of something.</summary>
    private static List<string>? Split(string text)
    {
        text = text.Trim();
        if (text.Length < 2 || text[0] != '{' || text[^1] != '}')
            return null;
        List<string> entries = [];
        int depth = 0, start = 1;
        for (int i = 1; i < text.Length - 1; i++)
        {
            switch (text[i])
            {
                case '"':
                    for (i++; i < text.Length - 1 && text[i] != '"'; i++)
                        if (text[i] == '\\')
                            i++;
                    if (i >= text.Length - 1)
                        return null;
                    break;
                case '/' when text[i + 1] is '/' or '*':
                case 'r' when text[i + 1] is '"' or '#':
                    return null; // comments and raw strings, which COSMIC doesn't write itself
                case '(' or '[' or '{':
                    depth++;
                    break;
                case ')' or ']' or '}':
                    if (--depth < 0)
                        return null;
                    break;
                case ',' when depth == 0:
                    entries.Add(text[start..i].Trim());
                    start = i + 1;
                    break;
            }
        }

        if (depth != 0)
            return null;
        entries.Add(text[start..^1].Trim());
        entries.RemoveAll(entry => entry.Length == 0);
        return entries;
    }
}
