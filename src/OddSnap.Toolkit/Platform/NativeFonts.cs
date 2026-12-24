using System.Diagnostics;
using SkiaSharp;

namespace OddSnap.Toolkit;

/// <summary>
/// The shared code names the fonts of Windows. Everywhere else those names stand for the fonts of the system it runs on,
/// so that text looks like that of the programs around it.
/// </summary>
internal static class NativeFonts
{
    private static readonly Lazy<string> Text = new(() => OperatingSystem.IsMacOS() ? ".AppleSystemUIFont" : ReadLinuxFont("font-name", "font") ?? "sans-serif");
    private static readonly Lazy<string> Fixed = new(() => OperatingSystem.IsMacOS() ? "Menlo" : ReadLinuxFont("monospace-font-name", "fixed") ?? "monospace");

    /// <summary>The system's font for a font of Windows, or null for a name that means itself.</summary>
    public static (string Family, SKFontStyleWeight? Weight)? For(string name)
    {
        if (OperatingSystem.IsWindows())
            return null;
        if (name.StartsWith("Segoe UI", StringComparison.OrdinalIgnoreCase) && !name.Contains("Emoji", StringComparison.OrdinalIgnoreCase) && !name.Contains("Symbol", StringComparison.OrdinalIgnoreCase))
            return (Text.Value, name.EndsWith("Semibold", StringComparison.OrdinalIgnoreCase) ? SKFontStyleWeight.SemiBold : null);
        if (name.Equals("Consolas", StringComparison.OrdinalIgnoreCase) || name.StartsWith("Cascadia", StringComparison.OrdinalIgnoreCase))
            return (Fixed.Value, null);
        return null;
    }

    /// <summary>What the user chose in the settings of GNOME, or those of KDE.</summary>
    private static string? ReadLinuxFont(string gnomeKey, string kdeKey)
    {
        if ((Environment.GetEnvironmentVariable("XDG_CURRENT_DESKTOP") ?? "").Contains("KDE", StringComparison.OrdinalIgnoreCase))
        {
            string config = Environment.GetEnvironmentVariable("XDG_CONFIG_HOME") is { Length: > 0 } home ? home : Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile), ".config");
            string file = Path.Combine(config, "kdeglobals");
            return File.Exists(file) ? ParseKde(File.ReadLines(file), kdeKey) : null;
        }

        try
        {
            using var process = Process.Start(new ProcessStartInfo("gsettings", ["get", "org.gnome.desktop.interface", gnomeKey]) { RedirectStandardOutput = true, RedirectStandardError = true });
            if (process is null)
                return null;
            var answer = process.StandardOutput.ReadToEndAsync();
            if (!process.WaitForExit(1000))
            {
                process.Kill();
                return null;
            }

            return process.ExitCode == 0 ? ParseGnome(answer.Result) : null;
        }
        catch (System.ComponentModel.Win32Exception)
        {
            return null; // not a GNOME-like desktop
        }
    }

    /// <summary>'Adwaita Sans 11': the name, then the size.</summary>
    internal static string? ParseGnome(string value)
    {
        value = value.Trim().Trim('\'');
        int space = value.LastIndexOf(' ');
        if (space > 0 && float.TryParse(value[(space + 1)..], System.Globalization.CultureInfo.InvariantCulture, out _))
            value = value[..space];
        return value.Length > 0 ? value : null;
    }

    /// <summary>font=Noto Sans,10,-1,5,… in the part [General].</summary>
    internal static string? ParseKde(IEnumerable<string> lines, string key)
    {
        bool general = false;
        foreach (var line in lines)
        {
            if (line.StartsWith('['))
                general = line.Trim() == "[General]";
            else if (general && line.StartsWith(key + "=", StringComparison.Ordinal))
                return line[(key.Length + 1)..].Split(',')[0] is { Length: > 0 } name ? name : null;
        }

        return null;
    }
}
