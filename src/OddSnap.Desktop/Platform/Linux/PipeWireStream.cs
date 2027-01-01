using System.Diagnostics;
using System.Drawing.Imaging;
using System.IO;
using System.Runtime.InteropServices;
using OddSnap.Services;
using OddSnap.Toolkit;
using Monitor = OddSnap.Toolkit.Monitor;

namespace OddSnap.Platform.Linux;

/// <summary>
/// The screen of a Wayland desktop. GStreamer, which GNOME and KDE record the screen with themselves, reads it from
/// PipeWire and passes on the frames as plain pixels.
/// </summary>
internal sealed class PipeWireStream : IScreenStream
{
    /// <summary>There is no saved permission to share the screen with. A picture goes on without a cursor then.</summary>
    internal sealed class NoSavedPermissionException(string message) : InvalidOperationException(message);

    /// <summary>The desktop shares other monitors than the picture needs.</summary>
    internal sealed class MonitorMismatchException(string message) : InvalidOperationException(message);

    private readonly Process _process;
    private readonly Action _close;
    private readonly Rectangle _part;
    private readonly object _gate = new();
    private readonly ManualResetEventSlim _first = new();
    private byte[] _latest, _next;
    private volatile bool _ended;

    /// <summary>Where the picture of each monitor starts, when there are several.</summary>
    private readonly int[] _corners;

    private static string PermissionFile => Path.Combine(AppStoragePaths.DataDirectory, "screencast-permission");

    public bool HasPointer { get; }

    /// <summary>True when the picture can have see-through gaps between monitors, which a single picture must fill black itself.</summary>
    public bool HasTransparency => _corners.Length > 0;

    /// <summary>The part of the target picture the stream fills, in target pixels.</summary>
    public Rectangle FilledArea => _part;

    private static string? Program => Programs.Find("gst-launch-1.0");
    public static bool IsInstalled => Program is not null;

    private static readonly object AskGate = new();

    /// <summary>Asks the user which monitors may be recorded, unless that is known already.</summary>
    /// <param name="picture">True for one picture: only an already saved answer is used, without a dialog.</param>
    public static Portal.Screencast Ask(Portal portal, bool pointer, bool picture = false)
    {
        // Reading, spending and replacing the saved answer is one step, for pictures and recordings alike.
        lock (AskGate)
        {
            if (Program is null)
                throw new InvalidOperationException("Recording on Wayland needs GStreamer. Install the packages gstreamer1.0-tools and gstreamer1.0-pipewire with the software manager of your system and try again.");
            string? permission = null;
            try { permission = File.Exists(PermissionFile) ? File.ReadAllText(PermissionFile) : null; }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException) { permission = null; } // removed between the check and the read
            if (string.IsNullOrWhiteSpace(permission))
                permission = null;
            if (picture && permission is null)
                throw new NoSavedPermissionException("No saved permission to share the screen for a picture with a cursor.");
            if (portal.OpenScreencast(pointer, permission) is not { } opened)
                throw new InvalidOperationException("The desktop did not let OddSnap record the screen.");
            if (opened.Permission is null && permission is not null)
            {
                // The saved answer was spent and the portal sent no new one. Sending the spent one again would only prompt.
                try { File.Delete(PermissionFile); } catch (Exception ex) when (ex is IOException or UnauthorizedAccessException) { }
            }
            else if (opened.Permission is { } next && next != permission)
            {
                string temporary = PermissionFile + "." + Guid.NewGuid().ToString("N") + ".tmp";
                try
                {
                    // Atomically, so a crash cannot leave half a token in the permission file.
                    Directory.CreateDirectory(Path.GetDirectoryName(PermissionFile)!);
                    var options = new FileStreamOptions { Mode = FileMode.CreateNew, Access = FileAccess.Write };
                    if (OperatingSystem.IsLinux())
                        options.UnixCreateMode = UnixFileMode.UserRead | UnixFileMode.UserWrite;
                    using (var stream = new FileStream(temporary, options))
                    using (var writer = new StreamWriter(stream))
                        writer.Write(next);
                    File.Move(temporary, PermissionFile, true);
                }
                catch
                {
                    try { File.Delete(temporary); } catch (Exception) { }
                    // The saved answer was spent by the session that just opened. Keeping it would only prompt next time.
                    if (permission is not null)
                    {
                        try { File.Delete(PermissionFile); } catch (Exception ex) when (ex is IOException or UnauthorizedAccessException) { }
                    }
                    opened.Cast.Remote.Dispose();
                    opened.Cast.Close();
                    throw;
                }
            }

            return opened.Cast;
        }
    }

    /// <param name="patience">How long the first frame may take.</param>
    /// <param name="protectPermission">True for a single picture: a mismatch must not forget the answer for recordings.</param>
    public static PipeWireStream Open(Portal.Screencast cast, Rectangle area, IReadOnlyList<Monitor> monitors, TimeSpan patience, bool protectPermission = false)
    {
        try
        {
            return new PipeWireStream(Program!, cast, area, monitors, patience, protectPermission);
        }
        catch
        {
            cast.Remote.Dispose();
            cast.Close();
            throw;
        }
    }

    /// <summary>Which of our monitors a stream shows. The desktop counts them in its own units.</summary>
    internal static Monitor MonitorOf(Point position, Size size, IReadOnlyList<Monitor> monitors) => monitors.MinBy(monitor =>
    {
        double factor = size.Width > 0 ? monitor.Bounds.Width / (double)size.Width : 1;
        return Math.Abs(position.X * factor - monitor.Bounds.X) + Math.Abs(position.Y * factor - monitor.Bounds.Y) + Math.Abs(size.Height * factor - monitor.Bounds.Height);
    })!;

    /// <param name="Visible">What of the monitor is in the recording.</param>
    internal sealed record Part(uint Node, Rectangle Monitor, Rectangle Visible);

    /// <summary>What GStreamer has to do. The pictures of several monitors are put together to one.</summary>
    internal static IEnumerable<string> Steps(int file, IReadOnlyList<Part> parts, Rectangle visible)
    {
        string[] end = ["queue", "leaky=downstream", "max-size-buffers=2", "!", "fdsink", "fd=1", "sync=false"];
        if (parts.Count == 1)
            return ["-q", .. Read(parts[0]), "!", .. end];

        var places = parts.SelectMany((part, index) => new[] { $"sink_{index}::xpos={part.Visible.X - visible.X}", $"sink_{index}::ypos={part.Visible.Y - visible.Y}" });
        return ["-q", "compositor", "name=all", "background=transparent", .. places, "!", $"video/x-raw,format=BGRA,width={visible.Width},height={visible.Height},framerate=60/1", "!", .. end,
            .. parts.SelectMany((part, index) => (string[])[.. Read(part), "!", "queue", "leaky=downstream", "max-size-buffers=2", "!", $"all.sink_{index}"])];

        string[] Read(Part part) =>
        [
            "pipewiresrc", $"fd={file}", $"path={part.Node}", "do-timestamp=true", "keepalive-time=100", "always-copy=true", "!", "videoconvert", "!",
            "videoflip", "method=automatic", "!", // some desktops give the picture as the monitor is, and say how it is turned
            "videoscale", "!",
            $"video/x-raw,width={part.Monitor.Width},height={part.Monitor.Height}", "!",
            "videocrop", $"left={part.Visible.X - part.Monitor.X}", $"top={part.Visible.Y - part.Monitor.Y}", $"right={part.Monitor.Right - part.Visible.Right}", $"bottom={part.Monitor.Bottom - part.Visible.Bottom}", "!",
            "videoconvert", "!", $"video/x-raw,format=BGRA,width={part.Visible.Width},height={part.Visible.Height}"
        ];
    }

    private PipeWireStream(string program, Portal.Screencast cast, Rectangle area, IReadOnlyList<Monitor> monitors, TimeSpan patience, bool protectPermission = false)
    {
        _close = cast.Close;
        HasPointer = cast.HasPointer;
        var parts = cast.Monitors.Select(shared => (shared.Node, Monitor: MonitorOf(shared.Position, shared.Size, monitors).Bounds))
            .DistinctBy(shared => shared.Monitor)
            .Select(shared => new Part(shared.Node, shared.Monitor, Rectangle.Intersect(area, shared.Monitor)))
            .Where(part => part.Visible is { Width: > 0, Height: > 0 }).ToArray();
        // Every monitor that the area is on has to be shared, or a part of the recording would be black.
        if (parts.Length == 0 || monitors.Any(monitor => Rectangle.Intersect(area, monitor.Bounds) is { Width: > 0, Height: > 0 } && !parts.Any(part => part.Monitor == monitor.Bounds)))
        {
            if (!protectPermission)
            {
                lock (AskGate)
                {
                    try { File.Delete(PermissionFile); } catch (Exception ex) when (ex is IOException or UnauthorizedAccessException) { } // so that it asks again
                }
            }
            throw new MonitorMismatchException("The desktop shares another monitor than the one you selected. Try again, and choose this one too when it asks.");
        }

        var visible = parts.Select(part => part.Visible).Aggregate(Rectangle.Union);
        _part = visible with { X = visible.X - area.X, Y = visible.Y - area.Y };
        _corners = parts.Length == 1 ? [] : [.. parts.Select(part => ((part.Visible.Y - visible.Y) * visible.Width + part.Visible.X - visible.X) * 4)];
        _latest = new byte[visible.Width * visible.Height * 4];
        _next = new byte[_latest.Length];

        // The program gets the connection to PipeWire as an open file. Copies made by dup stay open in it.
        int file = dup((int)cast.Remote.DangerousGetHandle());
        cast.Remote.Dispose();
        var start = new ProcessStartInfo(program) { RedirectStandardOutput = true, RedirectStandardError = true, UseShellExecute = false };
        foreach (var step in Steps(file, parts, visible))
            start.ArgumentList.Add(step);
        try
        {
            _process = Process.Start(start)!;
        }
        finally
        {
            close(file);
        }

        var problems = new System.Text.StringBuilder();
        _process.ErrorDataReceived += (_, e) => { lock (problems) problems.AppendLine(e.Data); };
        _process.BeginErrorReadLine();
        new Thread(Read) { IsBackground = true, Name = "PipeWire frames" }.Start();
        if (_first.Wait(patience) && !_ended)
            return;
        Dispose();
        lock (problems)
            throw new InvalidOperationException("The screen could not be recorded. " + problems.ToString().Trim());
    }

    /// <summary>One monitor can be there a moment before another. Until then its place is see-through.</summary>
    internal static bool HasAllMonitors(byte[] picture, int[] corners) => Array.TrueForAll(corners, corner => picture[corner + 3] != 0);

    private void Read()
    {
        try
        {
            var output = _process.StandardOutput.BaseStream;
            while (true)
            {
                output.ReadExactly(_next);
                if (!HasAllMonitors(_next, _corners))
                    continue;
                lock (_gate)
                    (_latest, _next) = (_next, _latest);
                _first.Set();
            }
        }
        catch (Exception ex) when (ex is IOException or ObjectDisposedException or InvalidOperationException)
        {
            _ended = true;
            _first.Set();
        }
    }

    public void CopyTo(Bitmap target)
    {
        if (_ended)
            throw new OperationCanceledException("The desktop stopped sharing the screen."); // the recording ends and is kept
        var data = target.LockBits(_part, ImageLockMode.WriteOnly, PixelFormat.Format32bppArgb);
        lock (_gate)
            for (int y = 0; y < _part.Height; y++)
                Marshal.Copy(_latest, y * _part.Width * 4, data.Scan0 + y * data.Stride, _part.Width * 4);
        target.UnlockBits(data);
    }

    public void Dispose()
    {
        try
        {
            if (!_process.HasExited)
                _process.Kill();
        }
        catch (InvalidOperationException)
        {
            // it has just ended
        }

        _process.Dispose();
        _close();
    }

    [DllImport("libc")] private static extern int dup(int file);
    [DllImport("libc")] private static extern int close(int file);
}
