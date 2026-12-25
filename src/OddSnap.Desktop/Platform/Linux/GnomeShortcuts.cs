using System.Text.RegularExpressions;
using OddSnap.Services;

namespace OddSnap.Platform.Linux;

/// <summary>
/// GNOME before version 48 has no shortcuts for programs, like the one in Ubuntu 24.04. There they go to the list of
/// custom shortcuts in its keyboard settings. One of them tells the running OddSnap, or starts it when it isn't running.
/// </summary>
internal static class GnomeShortcuts
{
    private const string Keys = "org.gnome.settings-daemon.plugins.media-keys", Folder = "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/", Ours = Folder + "oddsnap-";

    public static bool IsHere => (Environment.GetEnvironmentVariable("XDG_CURRENT_DESKTOP") ?? "").Contains("GNOME", StringComparison.OrdinalIgnoreCase);

    /// <summary>These and no others of ours. Those of the user stay as they are.</summary>
    public static bool Set(IReadOnlyList<(string Id, string Description, string Trigger)> shortcuts)
    {
        if (LinuxDesktop.Read("gsettings", "get", Keys, "custom-keybindings") is not { } text)
            return false;
        var listed = Regex.Matches(text, "'([^']+)'").Select(match => match.Groups[1].Value).ToList();
        var wanted = shortcuts.Select(shortcut => Ours + shortcut.Id + "/").ToList();
        foreach (var (id, description, trigger) in shortcuts)
        {
            string place = $"{Keys}.custom-keybinding:{Ours}{id}/";
            LinuxDesktop.Read("gsettings", "set", place, "name", Quote("OddSnap: " + description));
            LinuxDesktop.Read("gsettings", "set", place, "command", Quote(Command(UninstallService.Program, id)));
            LinuxDesktop.Read("gsettings", "set", place, "binding", Quote(ToBinding(trigger)));
        }

        foreach (string old in listed.Where(place => place.StartsWith(Ours, StringComparison.Ordinal) && !wanted.Contains(place)))
            LinuxDesktop.Read("gsettings", "reset-recursively", $"{Keys}.custom-keybinding:{old}");
        var all = listed.Where(place => !place.StartsWith(Ours, StringComparison.Ordinal)).Concat(wanted).ToList();
        return all.SequenceEqual(listed) || LinuxDesktop.Read("gsettings", "set", Keys, "custom-keybindings", $"[{string.Join(", ", all.Select(Quote))}]") is not null;
    }

    private static string Quote(string text) => "'" + text.Replace("\\", "\\\\").Replace("'", "\\'") + "'";

    /// <summary>From how portals write it, like CTRL+SHIFT+s, to how GNOME does.</summary>
    internal static string ToBinding(string trigger) => trigger.Replace("CTRL+", "<Control>").Replace("ALT+", "<Alt>").Replace("SHIFT+", "<Shift>").Replace("LOGO+", "<Super>");

    internal static string Command(string program, string id)
    {
        // Starting it takes longer than telling it, and what should be in the picture could be gone by then.
        string word = id switch
        {
            "ocr" => "text",
            "picker" => "color",
            "gif" => "record",
            "record-gif" => "gif",
            "active-window" => "window",
            "scroll-capture" => "scroll",
            "last-region" => "last",
            "pin-last" => "pin",
            "copy-only" => "copy",
            "fullscreen" or "scan" or "sticker" or "toolbar" or "recent" => id,
            _ => "capture"
        };
        const string tell = $"gdbus call --session --dest {Portal.Name} --object-path {Portal.Place} --method {Portal.Name}.Press \"$2\" >/dev/null 2>&1 || exec \"$1\" \"$3\"";
        return $"sh -c '{tell}' oddsnap '{program.Replace("'", "'\\''")}' {id} {word}";
    }
}
