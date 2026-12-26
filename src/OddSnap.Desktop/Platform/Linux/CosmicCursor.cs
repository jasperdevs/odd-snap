using System.Collections;
using System.Reflection;
using Avalonia.Threading;
using OddSnap.Services;
using OddSnap.Toolkit;

namespace OddSnap.Platform.Linux;

/// <summary>
/// COSMIC keeps the size and the theme of the cursor in files and tells X programs nothing about them. Some themes change
/// with what is below the mouse, so the files are followed.
/// </summary>
internal static class CosmicCursor
{
    private static readonly string SizeFile = Path.Combine(Folder(Environment.SpecialFolder.ApplicationData), "cosmic", "com.system76.CosmicComp", "v1", "cursor_size"),
        ThemeFile = Path.Combine(Folder(Environment.SpecialFolder.LocalApplicationData), "icons", "default", "index.theme");

    private static readonly List<FileSystemWatcher> Watchers = [];
    private static (string? Theme, int? Size) _shown;

    private static string Folder(Environment.SpecialFolder folder) => Environment.GetFolderPath(folder, Environment.SpecialFolderOption.DoNotVerify);

    /// <summary>Once Avalonia has its connection to X, and before it has a cursor.</summary>
    public static void Follow()
    {
        if (!CosmicShortcuts.IsHere || Environment.GetEnvironmentVariable("XCURSOR_THEME") is not null || Environment.GetEnvironmentVariable("XCURSOR_SIZE") is not null)
            return;
        Update();
        var soon = new DispatcherTimer { Interval = TimeSpan.FromSeconds(0.15) };
        soon.Tick += (_, _) =>
        {
            soon.Stop();
            Update();
        };
        foreach (var file in new[] { SizeFile, ThemeFile })
        {
            if (!Directory.Exists(Path.GetDirectoryName(file)))
                continue;
            try
            {
                var watcher = new FileSystemWatcher(Path.GetDirectoryName(file)!, Path.GetFileName(file));
                watcher.Changed += Changed;
                watcher.Created += Changed;
                watcher.Renamed += Changed;
                watcher.EnableRaisingEvents = true;
                Watchers.Add(watcher);
            }
            catch (IOException ex)
            {
                AppDiagnostics.LogWarning("linux.cursor", ex.Message, ex); // the system allows only so many of them
            }
        }

        void Changed(object sender, FileSystemEventArgs e) => Dispatcher.UIThread.Post(soon.Start);
    }

    internal static (string? Theme, int? Size) Read(string sizeFile, string themeFile)
    {
        // Some(24), or None.
        int? size = Text(sizeFile).Trim() is ['S', 'o', 'm', 'e', '(', .. var number, ')'] && int.TryParse(number, out int read) && read is > 0 and <= 512 ? read : null;
        var theme = Text(themeFile).Split('\n').Select(line => line.Trim()).FirstOrDefault(line => line.StartsWith("Inherits=", StringComparison.Ordinal))?["Inherits=".Length..].Split(',')[0].Trim();
        return (string.IsNullOrEmpty(theme) ? null : theme, size);

        static string Text(string file)
        {
            try { return File.ReadAllText(file); }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException) { return ""; }
        }
    }

    private static void Update()
    {
        var wanted = Read(SizeFile, ThemeFile);
        if (wanted == _shown)
            return;
        _shown = wanted;
        try
        {
            // The size and the theme belong to a connection, and this one Avalonia keeps to itself, like the cursors it has already.
            const BindingFlags any = BindingFlags.Instance | BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic;
            var services = typeof(Avalonia.Input.Cursor).Assembly.GetType("Avalonia.AvaloniaLocator")!.GetProperty("Current", any)!.GetValue(null)!;
            var factory = services.GetType().GetMethod("GetService", [typeof(Type)])!.Invoke(services, [typeof(Avalonia.Platform.ICursorFactory)])!;
            var display = (nint)factory.GetType().GetField("_display", any)!.GetValue(factory)!;
            if (wanted.Theme is { } theme)
                X11.XcursorSetTheme(display, theme);
            if (wanted.Size is { } size)
                X11.XcursorSetDefaultSize(display, size);
            ((IDictionary)factory.GetType().GetField("_cursors", any)!.GetValue(factory)!).Clear();
            SystemCursors.Reload();
        }
        catch (Exception ex)
        {
            AppDiagnostics.LogWarning("linux.cursor", ex.Message, ex); // another version of Avalonia: the cursor stays as it is
        }
    }
}
