namespace OddSnap.UI;

/// <summary>Decides whether a setting matches what was typed, and how well.</summary>
internal static class SettingsSearchMatcher
{
    // Words people type for things the settings call something else.
    private static readonly string[][] Synonyms =
    [
        ["shortcut", "hotkey", "keybind", "keyboard"],
        ["folder", "directory", "path", "location"],
        ["startup", "autostart", "boot"],
        ["camera", "webcam", "facecam"],
        ["microphone", "mic"],
        ["cursor", "pointer", "mouse"],
        ["preview", "toast", "notification", "popup"],
        ["toolbar", "dock"],
        ["monitor", "screen", "display", "overlay"],
        ["text", "ocr", "index"],
        ["recording", "record", "video"],
        ["sound", "audio", "mute", "volume"],
        ["back up", "backup", "export", "import"],
        ["capture", "screenshot"],
        ["sticker", "background removal", "cutout"],
        ["scale", "size", "zoom"],
        ["delay", "timer", "countdown"],
        ["format", "png", "jpg", "jpeg", "filetype"],
        ["tutorial", "how it works"],
        ["log", "debug"],
        ["animation", "motion", "transition"],
    ];

    /// <summary>
    /// Returns 0 for no match. Every typed word has to appear somewhere, in any order; matches in the
    /// title rank above the description, and whole phrases above separate words.
    /// </summary>
    /// <param name="titles">The title in each language it can be found by.</param>
    /// <param name="details">Description, section and page.</param>
    public static int Score(string query, IReadOnlyCollection<string> titles, IReadOnlyCollection<string> details)
    {
        query = query.Trim();
        if (query.Length == 0)
            return 0;

        if (titles.Any(title => title.Equals(query, StringComparison.OrdinalIgnoreCase)))
            return 100;
        if (titles.Any(title => title.StartsWith(query, StringComparison.OrdinalIgnoreCase)))
            return 90;
        if (titles.Any(title => ContainsWordStart(title, query)))
            return 80;

        int score = 70;
        foreach (var word in query.Split(' ', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries))
        {
            int wordScore =
                titles.Any(title => Contains(title, word)) ? 70 :
                titles.Any(title => ContainsSynonym(title, word)) ? 60 :
                details.Any(detail => Contains(detail, word)) ? 40 :
                details.Any(detail => ContainsSynonym(detail, word)) ? 20 : 0;
            if (wordScore == 0)
                return 0;
            score = Math.Min(score, wordScore);
        }

        return score;
    }

    private static bool Contains(string text, string word) => text.Contains(word, StringComparison.OrdinalIgnoreCase);

    private static bool ContainsWordStart(string text, string query)
    {
        int index = text.IndexOf(query, StringComparison.OrdinalIgnoreCase);
        return index > 0 && !char.IsLetterOrDigit(text[index - 1]);
    }

    private static bool ContainsSynonym(string text, string word)
    {
        // Wait for enough letters, so "re" does not pull in everything about recording.
        if (word.Length < 3)
            return false;

        return Synonyms
            .Where(group => group.Any(entry => entry.StartsWith(word, StringComparison.OrdinalIgnoreCase)))
            .SelectMany(group => group)
            .Any(entry => ContainsWordStart(" " + text, entry));
    }
}
