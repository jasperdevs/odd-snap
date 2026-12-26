using System.Collections;
using System.Reflection;
using System.Windows.Forms;
using OddSnap.Services;
using static OddSnap.Platform.Linux.X11;

namespace OddSnap.Platform.Linux;

/// <summary>
/// COSMIC keeps the cursor theme and size in files, not in the environment, and its programs do not
/// take them from there either. An X program like this one would fall back to libXcursor's own size
/// (30 instead of the setting) and to whatever theme was current when its first cursor was loaded,
/// because libXcursor, Avalonia and our own cursors all keep that first picture. So the values go
/// into the environment before the first cursor exists, and changes are pushed through afterwards.
/// Adaptive themes like iPadOS Cursor rewrite the default theme whenever the brightness under the
/// pointer changes, and COSMIC apps follow that at once; here the same files are watched.
/// </summary>
internal static class CosmicCursor
{
    private static string ConfigDir => Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData, Environment.SpecialFolderOption.DoNotVerify),
        "cosmic", "com.system76.CosmicComp", "v1");
    private static string IconsDir => Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData, Environment.SpecialFolderOption.DoNotVerify), "icons", "default");

    private static (string? Theme, int? Size) _current;

    // The watchers and the timer have to stay reachable, or the garbage collector takes them away
    // and nothing is watched any more.
    private static readonly List<FileSystemWatcher> _watchers = [];
    private static readonly System.Threading.Timer _soon = new(_ => Changed(), null, Timeout.Infinite, Timeout.Infinite);

    /// <summary>The theme and size COSMIC would use now: the <c>Inherits</c> of the default theme, and its cursor size.</summary>
    internal static (string? Theme, int? Size) Read(string sizeFile, string themeFile)
    {
        string? Text(string path)
        {
            try { return File.ReadAllText(path); }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException) { return null; }
        }

        int? size = Text(sizeFile)?.Trim() is { } value && value.StartsWith("Some(") && value.EndsWith(')')
            && int.TryParse(value[5..^1], out var parsed) && parsed is > 0 and <= 512 ? parsed : null;
        string? theme = Text(themeFile)?.Split('\n').Select(line => line.TrimStart())
            .FirstOrDefault(line => line.StartsWith("Inherits="))?["Inherits=".Length..].Split(',')[0].Trim();
        return (theme is { Length: > 0 } ? theme : null, size);
    }

    private static (string? Theme, int? Size) Read() => Read(
        Path.Combine(ConfigDir, "cursor_size"), Path.Combine(IconsDir, "index.theme"));

    /// <summary>Nothing pinned by the session, so the files may speak. Sets the environment and watches both files.</summary>
    internal static void Watch()
    {
        if (!CosmicShortcuts.IsHere
            || Environment.GetEnvironmentVariable("XCURSOR_THEME") is not null
            || Environment.GetEnvironmentVariable("XCURSOR_SIZE") is not null)
            return;

        _current = Read();
        Publish(_current);

        void OnChanged(object sender, FileSystemEventArgs e) => _soon.Change(150, Timeout.Infinite);
        try
        {
            foreach (var (dir, file) in new[] { (ConfigDir, "cursor_size"), (IconsDir, "index.theme") })
            {
                if (!Directory.Exists(dir))
                    continue;
                var watcher = new FileSystemWatcher(dir, file);
                watcher.Changed += OnChanged;
                watcher.Created += OnChanged;
                // The adaptive themes write a temporary file next to the target and rename it over it. That is a Renamed here, not a Created.
                watcher.Renamed += OnChanged;
                watcher.EnableRaisingEvents = true;
                _watchers.Add(watcher);
            }
        }
        catch (Exception ex)
        {
            // Watching is a nicety on top of the values set above. It must never keep the program from starting.
            AppDiagnostics.LogWarning("linux.cursor", ex.Message, ex);
        }
    }

    private static void Changed()
    {
        var next = Read();
        if (next == _current)
            return;
        _current = next;
        if (Avalonia.Application.Current is null)
            Publish(next);
        else
            Avalonia.Threading.Dispatcher.UIThread.Post(() => { Publish(next); Reload(next); });
    }

    private static void Publish((string? Theme, int? Size) values)
    {
        if (values.Theme is not null)
            Environment.SetEnvironmentVariable("XCURSOR_THEME", values.Theme);
        if (values.Size is { } size)
            Environment.SetEnvironmentVariable("XCURSOR_SIZE", size.ToString());
    }

    /// <summary>On Avalonia's display, by the UI thread: tell libXcursor, forget the old cursor pictures, show the current one again.</summary>
    private static void Reload((string? Theme, int? Size) values)
    {
        try
        {
            if (CursorFactory() is { } factory)
            {
                var type = factory.GetType();
                const BindingFlags flags = BindingFlags.Instance | BindingFlags.NonPublic;
                if (type.GetField("_display", flags)?.GetValue(factory) is nint display)
                {
                    if (values.Theme is not null)
                        XcursorSetTheme(display, values.Theme);
                    if (values.Size is { } size)
                        XcursorSetDefaultSize(display, size);
                }

                // Only forget the handles here. Freeing them would break libXcursor, which keeps its own
                // cache of the same cursors, so they stay with the server instead (Avalonia does the same).
                if (type.GetField("_cursors", flags)?.GetValue(factory) is IDictionary cursors)
                    cursors.Clear();
            }

            System.Windows.Input.Cursors.ForgetAll();
            System.Windows.Forms.Cursors.ForgetAll();
            System.Windows.Input.Mouse.RefreshCursor();
            foreach (var form in Form.OpenForms)
                form.RefreshCursor();
        }
        catch (Exception ex)
        {
            // A cursor that stays as it is, never a program that goes away over it.
            AppDiagnostics.LogWarning("linux.cursor", ex.Message, ex);
        }
    }

    /// <summary>Avalonia's cursor factory. The locator that holds it is not in its public surface, so it is asked by reflection.</summary>
    private static object? CursorFactory()
    {
        var locator = typeof(Avalonia.Input.Cursor).Assembly.GetType("Avalonia.AvaloniaLocator");
        var current = locator?.GetProperty("Current", BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Static)?.GetValue(null);
        return current?.GetType().GetMethod("GetService", [typeof(Type)])?.Invoke(current, [typeof(Avalonia.Platform.ICursorFactory)]);
    }
}
