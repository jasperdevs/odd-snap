using System.Diagnostics;
using System.IO;
using System.Reflection;
using System.Security;

namespace OddSnap.Services;

public static partial class UninstallService
{
    private const string Id = "com.jasperdevs.oddsnap";

    /// <summary>What starts OddSnap. An AppImage unpacks itself somewhere else every time, so that is the image itself.</summary>
    internal static string Program => Environment.GetEnvironmentVariable("APPIMAGE") is { Length: > 0 } image ? image : Environment.ProcessPath ?? "";

    private static string Home => Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
    private static string DataHome => FromEnvironment("XDG_DATA_HOME", ".local/share");
    private static string ConfigHome => FromEnvironment("XDG_CONFIG_HOME", ".config");
    private static string FromEnvironment(string name, string usual) => Environment.GetEnvironmentVariable(name) is { Length: > 0 } folder ? folder : Path.Combine(Home, usual);

    private static string MenuEntry => Path.Combine(DataHome, "applications", Id + ".desktop");
    private static string MenuIcon => Path.Combine(DataHome, "icons", "hicolor", "512x512", "apps", Id + ".png");
    private static string StartupEntry => OperatingSystem.IsMacOS()
        ? Path.Combine(Home, "Library", "LaunchAgents", Id + ".plist")
        : Path.Combine(ConfigHome, "autostart", Id + ".desktop");

    // A copy from a build folder must not take over what belongs to the installed one.
    internal static bool IsDevelopmentCopy => InstallService.LooksLikeBuildOutputPath(Program);

    public static void SetStartMenuShortcut(bool enabled)
    {
        // Every program in the Applications folder of a Mac is in Launchpad.
        if (!OperatingSystem.IsLinux() || IsDevelopmentCopy)
            return;
        if (enabled)
            EnsureStartMenuShortcut();
        else
            RemoveStartMenuShortcut();
    }

    public static void EnsureStartMenuShortcut()
    {
        Directory.CreateDirectory(Path.GetDirectoryName(MenuIcon)!);
        using (var picture = Assembly.GetExecutingAssembly().GetManifestResourceStream("Assets/menu-icon.png"))
            if (picture is not null)
                using (var file = File.Create(MenuIcon))
                    picture.CopyTo(file);
        WriteIfChanged(MenuEntry, DesktopEntry(Program, startup: false));
    }

    public static void RemoveStartMenuShortcut()
    {
        if (!OperatingSystem.IsLinux())
            return;
        File.Delete(MenuEntry);
        File.Delete(MenuIcon);
    }

    /// <summary>The list of programs of the system is made from the entry in the menu.</summary>
    public static void RegisterInstalledAppEntry() { }
    public static void RemoveInstalledAppEntry() { }

    public static void SetStartupEntry(bool enabled)
    {
        if (IsDevelopmentCopy)
            return;
        if (!enabled)
            RemoveStartupEntry();
        else if (Program.Length == 0)
            throw new InvalidOperationException("OddSnap could not resolve its executable path for startup.");
        else
            WriteIfChanged(StartupEntry, OperatingSystem.IsMacOS() ? LaunchAgent(Program) : DesktopEntry(Program, startup: true));
    }

    public static void RemoveStartupEntry() => File.Delete(StartupEntry);

    internal static string DesktopEntry(string program, bool startup)
    {
        // As the desktop entry specification wants it: in quotes, and those characters escaped for the text and once more.
        string quoted = "\"" + program.Replace("\\", "\\\\\\\\").Replace("\"", "\\\\\"").Replace("`", "\\\\`").Replace("$", "\\\\$").Replace("%", "%%") + "\"";
        return $"""
            [Desktop Entry]
            Type=Application
            Name=OddSnap
            Comment=Screenshots, recordings and text from the screen
            Exec={quoted}
            Icon={Id}
            Terminal=false
            Categories=Utility;Graphics;
            StartupWMClass=OddSnap
            {(startup ? "X-GNOME-Autostart-enabled=true" : "Keywords=screenshot;capture;record;gif;ocr;")}

            """.ReplaceLineEndings("\n");
    }

    internal static string LaunchAgent(string program) => $"""
        <?xml version="1.0" encoding="UTF-8"?>
        <!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
        <plist version="1.0">
        <dict>
            <key>Label</key>
            <string>{Id}</string>
            <key>ProgramArguments</key>
            <array>
                <string>{SecurityElement.Escape(program)}</string>
            </array>
            <key>RunAtLoad</key>
            <true/>
            <key>ProcessType</key>
            <string>Interactive</string>
        </dict>
        </plist>

        """.ReplaceLineEndings("\n");

    private static void WriteIfChanged(string path, string text)
    {
        if (File.Exists(path) && File.ReadAllText(path) == text)
            return;
        Directory.CreateDirectory(Path.GetDirectoryName(path)!);
        File.WriteAllText(path, text);
    }

    /// <summary>The program itself, once it has closed. Only what is clearly OddSnap and nothing else.</summary>
    public static void ScheduleInstallFolderRemoval()
    {
        if (OperatingSystem.IsLinux() && Platform.Linux.GnomeShortcuts.IsHere && !IsDevelopmentCopy)
            Platform.Linux.GnomeShortcuts.Set([]);
        string? target = null;
        if (OperatingSystem.IsMacOS() && Program.IndexOf(".app/Contents/MacOS/", StringComparison.Ordinal) is > 0 and var end && Program[..(end + 4)] is var bundle && Path.GetFileName(bundle) == "OddSnap.app")
            target = bundle;
        else if (OperatingSystem.IsLinux() && Environment.GetEnvironmentVariable("APPIMAGE") is { Length: > 0 } image && File.Exists(image))
            target = image;
        if (target is null || IsDevelopmentCopy)
            return;
        // Into the trash, so nothing is lost for good.
        Toolkit.Desktop.Current.MoveToTrash(target);
    }
}
