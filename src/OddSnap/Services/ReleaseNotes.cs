using System.Net;
using System.Net.Http;
using System.Text.Json;
using System.Text.RegularExpressions;

namespace OddSnap.Services;

/// <summary>A heading, or one change: its short label in bold, if it has one, and the text.</summary>
internal sealed record ReleaseNote(string Text, string Label = "", bool IsHeading = false);

/// <summary>
/// What changed in a version, as its release on GitHub says it. The app has no copy, so a correction on GitHub is
/// all it takes.
/// </summary>
internal static partial class ReleaseNotes
{
    private const long MaxBytes = 2L * 1024 * 1024;

    /// <summary>Empty when this version has no release or no notes. Throws when GitHub can't be reached.</summary>
    public static async Task<IReadOnlyList<ReleaseNote>> LoadAsync(string version)
    {
        // Once after an update, so nothing stays around for it.
        using var http = new HttpClient { Timeout = TimeSpan.FromSeconds(15) };
        http.DefaultRequestHeaders.UserAgent.ParseAdd($"OddSnap/{version}");
        using var response = await http.GetAsync($"https://api.github.com/repos/jasperdevs/odd-snap/releases/tags/{version}", HttpCompletionOption.ResponseHeadersRead).ConfigureAwait(false);
        if (response.StatusCode == HttpStatusCode.NotFound)
            return [];

        response.EnsureSuccessStatusCode();
        using var release = JsonDocument.Parse(await HttpContentReader.ReadLimitedBytesAsync(response.Content, MaxBytes).ConfigureAwait(false));
        return Parse(release.RootElement.GetProperty("body").GetString() ?? "");
    }

    /// <summary>The headings and changes under "What's new". The downloads around it are left out.</summary>
    internal static IReadOnlyList<ReleaseNote> Parse(string body)
    {
        var notes = new List<ReleaseNote>();
        bool changes = false;
        foreach (var line in body.Split('\n').Select(line => line.Trim()))
        {
            if (line.StartsWith("## ", StringComparison.Ordinal))
                changes = line == "## What's new";
            else if (changes && line.StartsWith("### ", StringComparison.Ordinal))
                notes.Add(new(Plain(line[4..]), IsHeading: true));
            else if (changes && line.Length > 2 && line[0] is '-' or '*' && line[1] == ' ')
                notes.Add(Label().Match(line[2..]) is { Success: true } label
                    ? new(Plain(label.Groups[2].Value), Plain(label.Groups[1].Value))
                    : new(Plain(line[2..])));
        }

        return notes.Exists(note => !note.IsHeading) ? notes : [];
    }

    /// <summary>Without the marks that GitHub turns into links, code and bold text.</summary>
    private static string Plain(string text) => Link().Replace(text, "$1").Replace("`", "").Replace("**", "").Trim();

    [GeneratedRegex(@"\[([^\]]+)\]\([^)]+\)")]
    private static partial Regex Link();

    [GeneratedRegex(@"^\*\*(.+?)\*\*(.*)$")]
    private static partial Regex Label();
}
