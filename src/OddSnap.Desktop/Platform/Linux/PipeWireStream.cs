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
    private readonly Process _process;
    private readonly Action _close;
    private readonly Rectangle _part;
    private readonly object _gate = new();
    private readonly ManualResetEventSlim _first = new();
    private byte[] _latest, _next;
    private volatile bool _ended;

    private static string PermissionFile => Path.Combine(AppStoragePaths.DataDirectory, "screencast-permission");

    public bool HasPointer { get; }

    private static string? Program => Programs.Find("gst-launch-1.0");
    public static bool IsInstalled => Program is not null;

    /// <summary>Asks the user which monitors may be recorded, unless that is known already.</summary>
    public static Portal.Screencast Ask(Portal portal, bool pointer)
    {
        if (Program is null)
            throw new InvalidOperationException("Recording on Wayland needs GStreamer. Install the packages gstreamer1.0-tools and gstreamer1.0-pipewire with the software manager of your system and try again.");
        string? permission = File.Exists(PermissionFile) ? File.ReadAllText(PermissionFile) : null;
        if (portal.OpenScreencast(pointer, permission) is not { } opened)
            throw new InvalidOperationException("The desktop did not let OddSnap record the screen.");
        if (opened.Permission is { } next)
        {
            Directory.CreateDirectory(Path.GetDirectoryName(PermissionFile)!);
            File.WriteAllText(PermissionFile, next);
        }

        return opened.Cast;
    }

    /// <param name="patience">How long the first frame may take.</param>
    public static PipeWireStream Open(Portal.Screencast cast, Rectangle area, IReadOnlyList<Monitor> monitors, TimeSpan patience)
    {
        try
        {
            return new PipeWireStream(Program!, cast, area, monitors, patience);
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

    private PipeWireStream(string program, Portal.Screencast cast, Rectangle area, IReadOnlyList<Monitor> monitors, TimeSpan patience)
    {
        _close = cast.Close;
        HasPointer = cast.HasPointer;
        var (node, monitor, visible) = cast.Monitors.Select(shared => (shared.Node, MonitorOf(shared.Position, shared.Size, monitors).Bounds))
            .Select(shared => (shared.Node, shared.Bounds, Rectangle.Intersect(area, shared.Bounds))).MaxBy(shared => (long)shared.Item3.Width * shared.Item3.Height);
        if (visible is not { Width: > 0, Height: > 0 })
        {
            File.Delete(PermissionFile); // so that it asks again
            throw new InvalidOperationException("The desktop shares another monitor than the one you selected. Try again, and choose this one too when it asks.");
        }

        _part = visible with { X = visible.X - area.X, Y = visible.Y - area.Y };
        _latest = new byte[visible.Width * visible.Height * 4];
        _next = new byte[_latest.Length];

        // The program gets the connection to PipeWire as an open file. Copies made by dup stay open in it.
        int file = dup((int)cast.Remote.DangerousGetHandle());
        cast.Remote.Dispose();
        var start = new ProcessStartInfo(program) { RedirectStandardOutput = true, RedirectStandardError = true, UseShellExecute = false };
        string[] steps =
        [
            "-q", "pipewiresrc", $"fd={file}", $"path={node}", "do-timestamp=true", "keepalive-time=100", "always-copy=true", "!", "videoconvert", "!", "videoscale", "!",
            $"video/x-raw,width={monitor.Width},height={monitor.Height}", "!",
            "videocrop", $"left={visible.X - monitor.X}", $"top={visible.Y - monitor.Y}", $"right={monitor.Right - visible.Right}", $"bottom={monitor.Bottom - visible.Bottom}", "!",
            "videoconvert", "!", $"video/x-raw,format=BGRA,width={visible.Width},height={visible.Height}", "!", "queue", "leaky=downstream", "max-size-buffers=2", "!", "fdsink", "fd=1", "sync=false"
        ];
        foreach (var step in steps)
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

    private void Read()
    {
        try
        {
            var output = _process.StandardOutput.BaseStream;
            while (true)
            {
                output.ReadExactly(_next);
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
